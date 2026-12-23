use super::*;
use std::{
    io::{ErrorKind, Read, Write},
    os::{
        fd::OwnedFd,
        unix::{net::UnixStream, process::CommandExt},
    },
    process::{Child, Command, Stdio},
    sync::mpsc::{self, TryRecvError},
    thread,
    time::{Duration, Instant},
};

const LINE: usize = 65536;
const TIMEOUT: Duration = Duration::from_secs(2);

enum Input {
    Line(Vec<u8>),
    Playlist(crate::list::Rows, usize, bool, bool, Uuid),
}
pub(super) struct Host {
    pub api: super::protocol::Api,
    pub token: Uuid,
    pub online: bool,
    pub stop_after: bool,
    interrupt: std::sync::Arc<std::sync::OnceLock<UnixStream>>,
    input: Option<mpsc::SyncSender<Input>>,
    worker: Option<thread::JoinHandle<()>>,
}

pub enum Event {
    Command(Value),
    Failed(String),
}

impl Host {
    pub fn start(
        bundle: PathBuf,
        tool: String,
        online: bool,
        helper: PathBuf,
        send: impl Fn(Uuid, Event) + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::sync_channel::<Input>(32);
        let token = Uuid::new_v4();
        let interrupt = std::sync::Arc::new(std::sync::OnceLock::new());
        let shutdown = interrupt.clone();
        let worker = thread::spawn(move || {
            let result = run(&bundle, &tool, online, &helper, &rx, &shutdown, |v| {
                send(token, Event::Command(v))
            });
            if let Err(e) = result {
                send(token, Event::Failed(e.to_string()))
            }
        });
        Self {
            api: Default::default(),
            token,
            online,
            stop_after: false,
            interrupt,
            input: Some(tx),
            worker: Some(worker),
        }
    }

    pub fn post(&mut self, value: Value) {
        let mut bytes = value.to_string().into_bytes();
        bytes.push(b'\n');
        self.send(Input::Line(bytes))
    }
    pub(super) fn playlist(&mut self, rows: crate::list::Rows, offset: usize, all: bool) {
        self.send(Input::Playlist(
            rows,
            offset,
            all,
            self.api.gain || self.api.reread,
            self.token,
        ))
    }
    fn send(&mut self, input: Input) {
        let Some(tx) = &self.input else { return };
        if matches!(&input,Input::Line(b) if b.len()>LINE) || tx.try_send(input).is_err() {
            self.input = None;
            macos::dispatch(Message::Plugin(
                self.token,
                Event::Failed("Plug-in input blocked or too large".into()),
            ));
        }
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        self.close_ui();
        self.input = None;
        if let Some(socket) = self.interrupt.get() {
            let _ = socket.shutdown(std::net::Shutdown::Both);
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        unsafe {
            kill(-(self.0.id() as i32), 9);
        }
        let _ = self.0.wait();
    }
}

fn run(
    bundle: &Path,
    tool: &str,
    online: bool,
    helper: &Path,
    rx: &mpsc::Receiver<Input>,
    interrupt: &std::sync::OnceLock<UnixStream>,
    emit: impl Fn(Value),
) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let host = root.join("PluginHost");
    if !helper.is_file() {
        return Err("Missing signed helper. Reinstall YarixAmp.".into());
    }
    fs::copy(helper, &host)?;
    package::copy(bundle, &root.join("Plugin.macampplugin"))?;
    let executable = root.join("Plugin.macampplugin/Contents/MacOS").join(tool);
    let (mut socket, end) = UnixStream::pair()?;
    let _ = interrupt.set(socket.try_clone()?);
    socket.set_read_timeout(Some(Duration::from_millis(100)))?;
    socket.set_write_timeout(Some(TIMEOUT))?;
    let mut process = Process(
        Command::new(host)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "en_US.UTF-8")
            .current_dir(root)
            .process_group(0)
            .arg(if online { "1" } else { "0" })
            .arg(executable)
            .stdin(Stdio::from(OwnedFd::from(end.try_clone()?)))
            .stdout(Stdio::from(OwnedFd::from(end)))
            .stderr(Stdio::null())
            .spawn()?,
    );
    let mut line = vec![];
    let mut buffer = [0; 8192];
    let mut window = Instant::now();
    let mut count = 0;
    let mut partial = None;
    loop {
        if let Some(exit) = process.0.try_wait()? {
            return Err(format!(
                "Tool exited ({exit}). Check its architecture, sandbox and libraries."
            )
            .into());
        }
        for _ in 0..16 {
            match rx.try_recv() {
                Ok(Input::Line(bytes)) => socket.write_all(&bytes)?,
                Ok(Input::Playlist(rows, start, all, gain, token)) => {
                    write_pages(&mut socket, &rows, start, all, gain, token)?
                }
                Err(TryRecvError::Disconnected) => return Ok(()),
                Err(TryRecvError::Empty) => break,
            }
        }
        if partial.is_some_and(|t: Instant| t.elapsed() > TIMEOUT) {
            return Err("Timed out reading a plug-in command".into());
        }
        let n = match socket.read(&mut buffer) {
            Ok(0) => return Err("Tool disconnected. Check its executable and dependencies.".into()),
            Ok(n) => n,
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        for &b in &buffer[..n] {
            if b != b'\n' {
                partial.get_or_insert_with(Instant::now);
                if line.len() >= 1024 * 1024 {
                    return Err("Oversized plug-in command".into());
                }
                line.push(b);
                continue;
            }
            partial = None;
            if window.elapsed() >= Duration::from_secs(1) {
                window = Instant::now();
                count = 0;
            }
            count += 1;
            if count > 64 {
                return Err("Too many plug-in commands".into());
            }
            if count <= 20 {
                emit(serde_json::from_slice(&line).unwrap_or(Value::Null));
            }
            line.clear();
        }
    }
}

// Serialize immutable snapshots here so large lists never fill the control queue.
fn write_pages(
    out: &mut impl Write,
    rows: &crate::list::Rows,
    start: usize,
    all: bool,
    gain: bool,
    owner: Uuid,
) -> Result<()> {
    let mut offset = start.min(rows.len());
    loop {
        let mut data = String::from("{\"event\":\"playlist\",\"tracks\":[");
        let mut next = offset;
        for (i, row) in rows.iter().enumerate().skip(offset) {
            let mut item = json!({"index":i+1,"title":row.track.title,"artist":row.track.artist,"duration":row.duration,
 "stream":!row.local(),"url":row_url(row,owner)});
            if gain && row.local() {
                item["file"] = json!(row.track.path)
            }
            let mut encoded = item.to_string();
            if encoded.len() > 60000 {
                for key in ["artist", "title"] {
                    item[key] = json!(
                        item[key]
                            .as_str()
                            .unwrap_or_default()
                            .chars()
                            .take(1024)
                            .collect::<String>()
                    )
                }
                encoded = item.to_string();
                if encoded.len() > 60000 {
                    item.as_object_mut().unwrap().remove("file");
                    encoded = item.to_string()
                }
            }
            if data.len() + encoded.len() > LINE - 160 {
                break;
            }
            if i > offset {
                data.push(',')
            }
            data.push_str(&encoded);
            next = i + 1;
        }
        let more = next < rows.len();
        writeln!(
            out,
            "{data}],\"offset\":{offset},\"total\":{},\"more\":{more}}}",
            rows.len()
        )?;
        if !all || !more {
            return Ok(());
        }
        offset = next;
    }
}
#[test]
fn large_playlist_pages() -> Result<()> {
    let mut row = crate::list::Row::new(yarixamp_core::playback::Track {
        path: "/private/music.mp3".into(),
        title: "🎵".repeat(20000),
        artist: "Artist".into(),
        start: 0.,
        end: None,
    });
    let mut rows = vec![std::sync::Arc::new(row.clone())];
    row.track.title = "Music".into();
    rows.resize(10000, std::sync::Arc::new(row));
    let mut bytes = vec![];
    write_pages(&mut bytes, &rows.into(), 0, true, false, Uuid::nil())?;
    let mut seen = 0;
    for line in std::str::from_utf8(&bytes)?.lines() {
        assert!(line.len() < LINE && !line.contains("/private"));
        let v: Value = serde_json::from_str(line)?;
        assert_eq!(v["offset"], seen);
        for t in v["tracks"].as_array().unwrap() {
            seen += 1;
            assert_eq!(t["index"], seen)
        }
        assert_eq!(v["more"], seen < 10000)
    }
    assert_eq!(seen, 10000);
    Ok(())
}
