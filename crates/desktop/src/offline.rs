//! Shared staging and execution for the signed offline converter host.
use std::{
    env,
    ffi::{CString, c_char},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};
use tempfile::TempDir;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[cfg(test)]
pub(crate) fn test_app() -> PathBuf {
    env::var_os("YARIXAMP_TEST_APP")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/YarixAmp Desktop.app")
        })
}

pub(crate) fn helper() -> PathBuf {
    #[cfg(test)]
    return test_app().join("Contents/Helpers/PluginHost");
    #[cfg(not(test))]
    env::current_exe()
        .map(|p| p.with_file_name("../Helpers/PluginHost"))
        .unwrap_or_default()
}
pub(crate) fn run(
    command: &mut Command,
    cancel: &AtomicBool,
    stale: impl Fn() -> bool,
) -> Result<bool> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Canceled".into());
    }
    let mut child = command.spawn()?;
    loop {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(true);
            }
            return Err(format!("Offline plug-in helper failed ({status})").into());
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Canceled".into());
        }
        if stale() {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
        thread::sleep(Duration::from_millis(15));
    }
}

unsafe extern "C" {
    fn desktop_converter(
        audio: bool,
        bundle: *const c_char,
        extension: *const c_char,
        descriptor: *mut bool,
    ) -> bool;
}

static MANAGED: std::sync::RwLock<Option<Option<PathBuf>>> = std::sync::RwLock::new(None);
pub(crate) fn set_plugin(path: Option<PathBuf>) {
    *MANAGED.write().unwrap() = Some(path);
}
pub(crate) fn plugin_path(helper: &Path) -> Option<PathBuf> {
    MANAGED
        .read()
        .unwrap()
        .clone()
        .unwrap_or_else(|| default_plugin(helper))
}
pub(crate) fn default_plugin(helper: &Path) -> Option<PathBuf> {
    env::var_os("YARIXAMP_FFMPEG_PLUGIN")
        .map(PathBuf::from)
        .or_else(|| {
            let bundled = helper.with_file_name("../Resources/YarixAmp FFmpeg.macampplugin");
            if bundled.is_dir() {
                Some(bundled)
            } else {
                Some(env::home_dir()?.join(
                    "Library/Application Support/YarixAmp/Plug-ins/YarixAmp FFmpeg.macampplugin",
                ))
            }
        })
}

pub(crate) fn stage_tools(
    helper: &Path,
    ext: &std::ffi::OsStr,
    audio: bool,
) -> Result<(TempDir, bool)> {
    let plugin = plugin_path(helper).ok_or("Enable FFmpeg in Plug-ins")?;
    let bundle = CString::new(plugin.as_os_str().as_encoded_bytes())?;
    let format = CString::new(ext.as_encoded_bytes())?;
    let mut descriptor = false;
    if !plugin.is_absolute()
        || !unsafe { desktop_converter(audio, bundle.as_ptr(), format.as_ptr(), &mut descriptor) }
    {
        return Err("Install the offline YarixAmp FFmpeg plug-in for this format".into());
    }
    if !helper.is_file() {
        return Err("Missing offline PluginHost in the desktop application".into());
    }
    let stage = tempfile::tempdir()?;
    let root = stage.path();
    let host = root.join("PluginHost");
    fs::copy(helper, &host)?;
    // Keep @executable_path/../Frameworks valid inside the private staging directory.
    for dir in ["MacOS", "Frameworks"] {
        let from = plugin.join("Contents").join(dir);
        if dir == "Frameworks" && !from.exists() {
            continue;
        }
        fs::create_dir(root.join(dir))?;
        for item in fs::read_dir(from)? {
            let item = item?;
            let needed = match dir {
                "MacOS" => matches!(item.file_name().to_str(), Some("ffprobe" | "ffmpeg")),
                _ => item.path().extension().is_some_and(|e| e == "dylib"),
            };
            if needed && item.file_type()?.is_file() {
                fs::copy(item.path(), root.join(dir).join(item.file_name()))?;
            }
        }
    }
    Ok((stage, descriptor))
}

pub(crate) fn offline(root: &Path, tool: &str) -> Command {
    let mut cmd = Command::new(root.join("PluginHost"));
    cmd.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "en_US.UTF-8")
        .current_dir(root)
        .arg("0")
        .arg(root.join("MacOS").join(tool))
        .args(["-v", "error", "-protocol_whitelist"]);
    cmd
}

pub(crate) fn encode_audio(
    helper: &Path,
    wav: &Path,
    output: &Path,
    ext: &str,
    kbps: u32,
    cancel: &AtomicBool,
) -> Result<()> {
    let codec = match ext {
        "mp3" => "libmp3lame",
        "ogg" => "libvorbis",
        _ => return Err("Unsupported plug-in encoder".into()),
    };
    let (stage, _) = stage_tools(helper, ext.as_ref(), true)?;
    let mut cmd = offline(stage.path(), "ffmpeg");
    cmd.arg("pipe")
        .args([
            "-nostdin", "-f", "wav", "-i", "pipe:0", "-c:a", codec, "-b:a",
        ])
        .arg(format!("{kbps}k"))
        .args(["-f", ext, "pipe:1"])
        .stdin(fs::File::open(wav)?)
        .stdout(fs::File::create_new(output)?);
    run(&mut cmd, cancel, || false)?;
    Ok(())
}
