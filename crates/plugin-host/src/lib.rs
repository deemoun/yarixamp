//! Offline API 1 transport. The player must explicitly select a local package.
#![cfg(any(target_os = "linux", windows))]
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
    sync::mpsc::{self, RecvTimeoutError, SyncSender},
    thread,
    time::{Duration, Instant},
};
use yarixamp_core::plugins::{
    package::Package,
    package_manifest,
    protocol::{self, CommandReader, Replies},
};

mod manager;
pub use manager::Installed;

const SUPPORTS: &[&str] = &["player", "errors"];

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn plain(path: &Path, directory: bool) -> io::Result<()> {
    let meta = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes()
            & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
            != 0
        {
            return Err(invalid("Package links are forbidden"));
        }
    }
    if (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
        return Err(invalid("Invalid package entry"));
    }
    Ok(())
}

fn inspect(bundle: &Path) -> io::Result<(Package, Vec<u8>, std::path::PathBuf)> {
    if !bundle
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("yarixplugin"))
    {
        return Err(invalid("Select a local .yarixplugin directory"));
    }
    #[cfg(windows)]
    if !matches!(std::path::absolute(bundle)?.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
    {
        return Err(invalid("Expected a local drive path"));
    }
    plain(bundle, true)?;
    let manifest = bundle.join("manifest.json");
    plain(&manifest, false)?;
    let mut data = Vec::new();
    File::open(manifest)?
        .take(1_048_577)
        .read_to_end(&mut data)?;
    let info = package_manifest(&data).map_err(|e| invalid(&e))?;
    let p = Package::parse(&info, None).map_err(|e| invalid(&e))?;
    if p.kind != "general" || !p.can_start(true, false) {
        return Err(invalid("Expected a compatible API 1 general plug-in"));
    }
    let g = p.general.as_ref().unwrap();
    if g.requires.iter().any(|s| !SUPPORTS.contains(&s.as_str())) {
        return Err(invalid("Unsupported plug-in capabilities on this platform"));
    }
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        _ => return Err(invalid("Unsupported plug-in architecture")),
    };
    let bin = bundle.join("bin");
    plain(&bin, true)?;
    let dir = bin.join(format!("{}-{arch}", std::env::consts::OS));
    plain(&dir, true)?;
    let mut tool = dir.join(&g.tool);
    if cfg!(windows) && !g.tool.to_ascii_lowercase().ends_with(".exe") {
        tool.as_mut_os_string().push(".exe");
    }
    plain(&tool, false)?;
    Ok((p, data, tool))
}

fn copy_tool(tool: &Path, dest: &Path) -> io::Result<()> {
    let mut source = File::open(tool)?;
    let mut target = File::create_new(dest)?;
    const LIMIT: u64 = 128 * 1024 * 1024;
    let size = source.metadata()?.len();
    let mut magic = [0; 4];
    source.read_exact(&mut magic)?;
    if size > LIMIT
        || (cfg!(windows) && !magic.starts_with(b"MZ"))
        || (cfg!(target_os = "linux") && magic != *b"\x7fELF")
    {
        return Err(invalid(
            "Expected a native plug-in executable up to 128 MiB",
        ));
    }
    target.write_all(&magic)?;
    if io::copy(&mut source.take(size - 3), &mut target)? != size - 4 {
        return Err(invalid("Tool changed while staging"));
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        target.set_permissions(std::fs::Permissions::from_mode(0o500))?;
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
pub struct Permissions {
    pub read: bool,
    pub control: bool,
}

pub struct Session {
    permissions: Permissions,
    input: SyncSender<Vec<u8>>,
    stop: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
}

fn hello(settings: Value) -> Value {
    json!({"event":"hello","api":1,"version":env!("CARGO_PKG_VERSION"),"offline":true,
            "settings":settings, "supports":SUPPORTS})
}

fn encode(value: Value) -> io::Result<Vec<u8>> {
    let mut bytes = value.to_string().into_bytes();
    bytes.push(b'\n');
    if bytes.len() > protocol::LINE {
        return Err(invalid("Oversized plug-in event"));
    }
    Ok(bytes)
}

fn post(input: &SyncSender<Vec<u8>>, value: Value) -> io::Result<()> {
    input
        .try_send(encode(value)?)
        .map_err(|_| invalid("Plug-in input blocked"))
}

impl Session {
    pub fn can_read(&self) -> bool {
        self.permissions.read
    }
    pub fn start(
        bundle: &Path,
        emit: impl Fn(io::Result<Value>) + Send + 'static,
    ) -> io::Result<Self> {
        Self::configured(
            bundle,
            None,
            Permissions {
                read: true,
                control: true,
            },
            emit,
        )
    }

    fn configured(
        bundle: &Path,
        installed: Option<&Installed>,
        permissions: Permissions,
        emit: impl Fn(io::Result<Value>) + Send + 'static,
    ) -> io::Result<Self> {
        let (package, manifest, tool) = inspect(bundle)?;
        let settings = if let Some(entry) = installed {
            if manifest != entry.manifest {
                return Err(invalid("Installed manifest changed. Reopen the player."));
            }
            entry.settings()
        } else {
            package
                .general
                .unwrap()
                .settings(&Default::default(), &Default::default())
        };
        let (input, queue) = mpsc::sync_channel::<Vec<u8>>(32);
        post(&input, hello(settings))?;
        let stage_dir = tempfile::tempdir()?;
        let exe = stage_dir.path().join("plugin.exe");
        copy_tool(&tool, &exe)?;
        let (read, writer) = io::pipe()?;
        let (reader, write) = io::pipe()?;
        let process = platform::spawn(&exe, read, write)?;
        let (stop, shutdown) = mpsc::channel();
        let replies = input.clone();
        let worker = thread::Builder::new().spawn(move || {
            let _stage = stage_dir;
            let _process = process;
            if let Err(e) = pump(reader, writer, queue, shutdown, replies, permissions, &emit) {
                emit(Err(e))
            }
        })?;
        Ok(Self {
            permissions,
            input,
            stop,
            worker: Some(worker),
        })
    }
    pub fn post(&self, value: Value) -> io::Result<()> {
        if !self.permissions.read
            && matches!(value["event"].as_str(), Some("track" | "state" | "volume"))
        {
            return Ok(());
        }
        post(&self.input, value)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn pump(
    mut reader: io::PipeReader,
    mut writer: io::PipeWriter,
    queue: mpsc::Receiver<Vec<u8>>,
    shutdown: mpsc::Receiver<()>,
    replies: SyncSender<Vec<u8>>,
    permissions: Permissions,
    emit: &impl Fn(io::Result<Value>),
) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(4);
    thread::Builder::new().spawn(move || {
        let mut buf = [0; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    })?;
    let (progress, writes) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        for bytes in queue {
            if progress.send(Some(Instant::now())).is_err() {
                break;
            }
            if writer.write_all(&bytes).is_err() || progress.send(None).is_err() {
                break;
            }
        }
    })?;
    let mut writing = None;
    let mut commands = CommandReader::default();
    let mut errors = Replies::default();
    let windows = Default::default();
    while shutdown.try_recv() == Err(mpsc::TryRecvError::Empty) {
        loop {
            match writes.try_recv() {
                Ok(started) => writing = started,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => return Err(invalid("Plug-in stopped reading events")),
            }
        }
        if writing.is_some_and(|started| started.elapsed() > protocol::TIMEOUT) {
            return Err(invalid("Timed out writing a plug-in event"));
        }
        let bytes = match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(bytes) => bytes,
            Err(RecvTimeoutError::Timeout) => {
                commands.check_timeout().map_err(invalid)?;
                continue;
            }
            Err(_) => {
                return Err(invalid(
                    "Plug-in disconnected. Check the tool and platform isolation requirements.",
                ));
            }
        };
        let mut result = Ok(());
        commands
            .push(&bytes, |v| {
                let code = match protocol::validate(&v, "general", &windows, 0) {
                    Ok("get") if !permissions.read => "denied",
                    Ok(
                        "play" | "pause" | "stop" | "next" | "previous" | "seek" | "volume"
                        | "balance",
                    ) if !permissions.control => "denied",
                    Ok(cmd @ ("play" | "pause" | "stop" | "next" | "previous" | "get")) => {
                        return emit(Ok(json!({"cmd":cmd})));
                    }
                    Ok(cmd @ ("volume" | "balance")) => {
                        return emit(Ok(json!({"cmd":cmd,"value":v["value"]})));
                    }
                    Ok("seek") => return emit(Ok(json!({"cmd":"seek","seconds":v["seconds"]}))),
                    Ok("status") => {
                        let text: String = v["text"]
                            .as_str()
                            .unwrap_or_default()
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(100)
                            .collect();
                        return emit(Ok(json!({"cmd":"status","text":text})));
                    }
                    Ok(_) => "unsupported",
                    Err(code) => code,
                };
                if let Some(error) = errors.reject(&v, code) {
                    result = post(&replies, error);
                }
            })
            .map_err(invalid)?;
        result?;
    }
    Ok(())
}
