// Local converters always run through the signed offline App Sandbox host.
use serde::Deserialize;
use std::{
    env,
    ffi::{CString, c_char},
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use tempfile::TempDir;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Deserialize)]
struct Probe {
    streams: Vec<Stream>,
    format: Option<Format>,
}
#[derive(Deserialize)]
struct Format {
    duration: Option<String>,
}
#[derive(Deserialize)]
struct Stream {
    index: u32,
    codec_type: String,
    codec_name: Option<String>,
    height: Option<u32>,
    disposition: Option<Disposition>,
    tags: Option<Tags>,
}
#[derive(Deserialize)]
struct Disposition {
    attached_pic: Option<u8>,
}
#[derive(Deserialize)]
struct Tags {
    title: Option<String>,
}
impl Probe {
    fn arguments(&self) -> Result<Vec<String>> {
        let video = self
            .streams
            .iter()
            .find(|s| {
                s.codec_type == "video"
                    && s.disposition.as_ref().and_then(|d| d.attached_pic) != Some(1)
            })
            .ok_or("No picture track in this file")?;
        let mut args = vec!["-map".into(), format!("0:{}", video.index), "-c:v".into()];
        match video.codec_name.as_deref() {
            Some("h264" | "hevc" | "av1" | "vp9") => {
                args.push("copy".into());
                if video.codec_name.as_deref() == Some("hevc") {
                    args.extend(["-tag:v", "hvc1"].map(String::from));
                }
            }
            _ => {
                let rate = match video.height.unwrap_or(0) {
                    1000.. => "8M",
                    700.. => "5M",
                    _ => "2500k",
                };
                args.extend(
                    ["h264_videotoolbox", "-b:v", rate, "-pix_fmt", "yuv420p"].map(String::from),
                );
            }
        }
        let (mut audio, mut sub) = (0, 0);
        for s in &self.streams {
            let codec = s.codec_name.as_deref().unwrap_or("");
            let key = match s.codec_type.as_str() {
                "audio" => {
                    let key = format!("a:{audio}");
                    audio += 1;
                    key
                }
                "subtitle"
                    if matches!(
                        codec,
                        "subrip" | "srt" | "ass" | "ssa" | "webvtt" | "mov_text" | "text"
                    ) =>
                {
                    let key = format!("s:{sub}");
                    sub += 1;
                    key
                }
                _ => continue,
            };
            args.extend(["-map".into(), format!("0:{}", s.index), format!("-c:{key}")]);
            if s.codec_type == "subtitle" {
                args.push("mov_text".into());
            } else if matches!(codec, "aac" | "mp3" | "ac3" | "eac3" | "alac") {
                args.push("copy".into());
            } else {
                args.extend(["aac".into(), format!("-b:{key}"), "192k".into()]);
            }
            if let Some(name) = s
                .tags
                .as_ref()
                .and_then(|t| t.title.as_deref())
                .filter(|t| !t.is_empty() && t.len() < 512 && !t.contains(char::is_control))
            {
                args.extend([format!("-metadata:s:{key}"), format!("handler_name={name}")]);
            }
        }
        Ok(args)
    }
}

// The producer stays at most one chunk ahead. A seek reprioritizes the active
// ffmpeg invocation without restaging the tools or probing the file again.
const SPAN: f64 = 4.;
const OVERLAP: f64 = 0.25;
pub struct Part {
    pub start: f64,
    pub end: f64,
    dir: TempDir,
}
impl Part {
    pub fn path(&self) -> PathBuf {
        self.dir.path().join("movie.mp4")
    }
}

#[derive(Default)]
pub struct Window {
    parts: std::sync::Mutex<std::collections::BTreeMap<u64, Arc<Part>>>,
    cursor: std::sync::atomic::AtomicU64,
    duration: std::sync::atomic::AtomicU64,
    canceled: AtomicBool,
}
impl Window {
    pub fn duration(&self) -> f64 {
        f64::from_bits(self.duration.load(Ordering::Acquire))
    }
    // Fold a short audio tail into the last picture segment.
    fn index(&self, pos: f64) -> u64 {
        let duration = self.duration();
        if duration == 0. {
            return (pos / SPAN) as u64;
        }
        let last = ((duration - OVERLAP) / SPAN).ceil().max(1.) as u64 - 1;
        ((pos / SPAN) as u64).min(last)
    }
    pub fn part(&self, pos: f64) -> Option<Arc<Part>> {
        self.parts.lock().unwrap().get(&self.index(pos)).cloned()
    }
    pub fn stopped(&self) -> bool {
        self.canceled.load(Ordering::Relaxed)
    }
    fn needed(&self) -> Option<u64> {
        let n = self.cursor.load(Ordering::Relaxed);
        let mut parts = self.parts.lock().unwrap();
        // Unlink large fragments outside the lock shared with the UI and PCM reader.
        let expired: Vec<_> = parts.extract_if(.., |&k, _| k.abs_diff(n) > 1).collect();
        let wanted = [n, n + 1]
            .into_iter()
            .find(|&k| k <= self.index(self.duration()) && !parts.contains_key(&k));
        drop(parts);
        drop(expired);
        wanted
    }
}
pub struct Job {
    pub source: PathBuf,
    pub window: Arc<Window>,
    worker: Option<thread::JoinHandle<Result<()>>>,
    pub pending: Option<f64>,
    pub resume: bool,
    pub initial: bool,
}
impl Job {
    pub fn start(source: PathBuf, pos: f64) -> Self {
        let helper = env::current_exe()
            .map(|p| p.with_file_name("../Helpers/PluginHost"))
            .unwrap_or_default();
        Self::spawn(source, helper, pos)
    }
    fn spawn(source: PathBuf, helper: PathBuf, pos: f64) -> Self {
        let window = Arc::new(Window::default());
        window.cursor.store((pos / SPAN) as u64, Ordering::Relaxed);
        let (file, out) = (source.clone(), window.clone());
        let worker = thread::spawn(move || convert(file, &helper, &out));
        Self {
            source,
            window,
            worker: Some(worker),
            pending: None,
            resume: false,
            initial: true,
        }
    }
    pub fn request(&self, pos: f64) {
        let n = self.window.index(pos);
        if self.window.cursor.swap(n, Ordering::Relaxed) != n
            && let Some(worker) = &self.worker
        {
            worker.thread().unpark();
        }
    }
    pub fn check(&mut self) -> std::result::Result<(), String> {
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            return Err(match self.worker.take().unwrap().join() {
                Ok(Err(e)) => e.to_string(),
                _ => "Movie producer stopped".into(),
            });
        }
        Ok(())
    }
    pub fn ready(&self, pos: f64) -> bool {
        let Some(part) = self.window.part(pos) else {
            return false;
        };
        part.end >= self.window.duration()
            || part.end - pos > OVERLAP
            || self.window.part(part.end).is_some()
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.window.canceled.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

fn run(command: &mut Command, cancel: &AtomicBool, stale: impl Fn() -> bool) -> Result<bool> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Canceled".into());
    }
    let mut child = command.spawn()?;
    loop {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(true);
            }
            return Err(format!("Offline FFmpeg helper failed ({status})").into());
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
    fn movie_converter(
        bundle: *const c_char,
        extension: *const c_char,
        descriptor: *mut bool,
    ) -> bool;
}

fn convert(source: PathBuf, helper: &Path, window: &Window) -> Result<()> {
    let cancel = &window.canceled;
    let home = env::home_dir().ok_or("No home directory")?;
    let plugin = env::var_os("YARIXAMP_FFMPEG_PLUGIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let bundled = helper.with_file_name("../Resources/YarixAmp FFmpeg.macampplugin");
            if bundled.is_dir() {
                bundled
            } else {
                home.join(
                    "Library/Application Support/YarixAmp/Plug-ins/YarixAmp FFmpeg.macampplugin",
                )
            }
        });
    let ext = source.extension().ok_or("Missing movie extension")?;
    let bundle = CString::new(plugin.as_os_str().as_encoded_bytes())?;
    let format = CString::new(ext.as_encoded_bytes())?;
    let mut descriptor = false;
    if !plugin.is_absolute()
        || !unsafe { movie_converter(bundle.as_ptr(), format.as_ptr(), &mut descriptor) }
    {
        return Err("Install the YarixAmp FFmpeg plug-in to play this movie".into());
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
    if !source.is_file() {
        return Err("Expected a regular local movie".into());
    }
    // A fresh read-only descriptor per child gives FFmpeg independent seek offsets.
    let input = if descriptor {
        PathBuf::from("fd:")
    } else {
        let path = root.join("input").with_extension(ext);
        stage_input(&source, &path, cancel)?;
        path
    };
    let command = |tool: &str| -> Result<Command> {
        let mut cmd = Command::new(&host);
        cmd.env_clear()
            .stdin(if descriptor {
                Stdio::from(fs::File::open(&source)?)
            } else {
                Stdio::null()
            })
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "en_US.UTF-8")
            .current_dir(root)
            .arg("0")
            .arg(root.join("MacOS").join(tool))
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                if descriptor { "fd" } else { "file" },
            ]);
        Ok(cmd)
    };
    let mut json = tempfile::tempfile()?;
    run(
        command("ffprobe")?
            .args(["-of", "json", "-show_streams", "-show_format"])
            .arg(&input)
            .stdout(json.try_clone()?),
        cancel,
        || false,
    )?;
    json.rewind()?;
    let probe: Probe = serde_json::from_reader(json.take(4 << 20))?;
    let cache = home.join("Library/Caches/YarixAmp/Converted");
    fs::create_dir_all(&cache)?;
    // Clean up even if the window or audio callback outlives shutdown.
    let session = tempfile::Builder::new()
        .prefix("desktop-")
        .tempdir_in(cache)?;
    let duration = probe
        .format
        .as_ref()
        .and_then(|f| f.duration.as_ref()?.parse::<f64>().ok())
        .filter(|v| *v > 0. && *v < yarixamp_core::playlist::MAX_SECONDS)
        .ok_or("Missing or invalid movie duration")?;
    let args = probe.arguments()?;
    window.duration.store(duration.to_bits(), Ordering::Release);
    while !window.stopped() {
        let Some(n) = window.needed() else {
            thread::park();
            continue;
        };
        let start = n as f64 * SPAN;
        let end = if start + SPAN + OVERLAP >= duration {
            duration
        } else {
            start + SPAN
        };
        let part = Part {
            start,
            end,
            dir: tempfile::tempdir_in(session.path())?,
        };
        let mut cmd = command("ffmpeg")?;
        cmd.args(["-nostdin", "-n", "-ss"])
            .arg(start.to_string())
            .arg("-i")
            .arg(&input)
            .arg("-t")
            .arg((SPAN + OVERLAP).to_string())
            .args(&args)
            .args(["-use_editlist", "1", "-nostats"])
            .arg(part.path())
            .stdout(Stdio::null());
        let stale = || {
            let wanted = window.cursor.load(Ordering::Relaxed);
            n < wanted || n > wanted + 1
        };
        if !run(&mut cmd, cancel, stale)? || stale() {
            continue;
        }
        let file = part.path().symlink_metadata()?;
        if !file.is_file() || file.len() == 0 {
            return Err("Invalid movie segment".into());
        }
        window.parts.lock().unwrap().insert(n, Arc::new(part));
    }
    Ok(())
}

// Prefer a copy-on-write snapshot. Copy across volumes in cancelable blocks.
fn stage_input(source: &Path, input: &Path, cancel: &AtomicBool) -> Result<()> {
    use std::io::Write;
    unsafe extern "C" {
        fn clonefile(src: *const c_char, dst: *const c_char, flags: u32) -> i32;
    }
    let src = CString::new(source.as_os_str().as_encoded_bytes())?;
    let dst = CString::new(input.as_os_str().as_encoded_bytes())?;
    if unsafe { clonefile(src.as_ptr(), dst.as_ptr(), 0) } == 0 {
        return Ok(());
    }
    let mut reader = fs::File::open(source)?;
    let mut writer = fs::File::create_new(input)?;
    let mut bytes = vec![0; 1024 * 1024];
    while !cancel.load(Ordering::Relaxed) {
        let n = reader.read(&mut bytes)?;
        if n == 0 {
            return Ok(());
        }
        writer.write_all(&bytes[..n])?;
    }
    Err("Canceled".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seek_discards_old_parts_and_keeps_short_tail_with_picture() {
        let w = Window::default();
        w.duration.store(20.021_f64.to_bits(), Ordering::Release);
        assert_eq!(w.needed(), Some(0));
        w.parts.lock().unwrap().insert(
            0,
            Arc::new(Part {
                start: 0.,
                end: SPAN,
                dir: tempfile::tempdir().unwrap(),
            }),
        );
        assert_eq!(w.needed(), Some(1));
        w.cursor.store(w.index(20.01), Ordering::Relaxed);
        assert_eq!(w.needed(), Some(4));
        assert!(w.part(0.).is_none());
        assert_eq!(w.index(16.), w.index(20.01));
    }

    #[test]
    fn map_only_supported_streams() {
        let probe: Probe = serde_json::from_str(
            r#"{"streams":[
          {"index":0,"codec_type":"video","codec_name":"mjpeg","disposition":{"attached_pic":1}},
          {"index":1,"codec_type":"video","codec_name":"hevc"},
          {"index":2,"codec_type":"audio","codec_name":"aac"},
          {"index":3,"codec_type":"audio","codec_name":"opus","tags":{"title":"Commentary"}},
          {"index":4,"codec_type":"subtitle","codec_name":"ass"},
          {"index":5,"codec_type":"subtitle","codec_name":"hdmv_pgs_subtitle"}]}"#,
        )
        .unwrap();
        assert_eq!(
            probe.arguments().unwrap(),
            [
                "-map",
                "0:1",
                "-c:v",
                "copy",
                "-tag:v",
                "hvc1",
                "-map",
                "0:2",
                "-c:a:0",
                "copy",
                "-map",
                "0:3",
                "-c:a:1",
                "aac",
                "-b:a:1",
                "192k",
                "-metadata:s:a:1",
                "handler_name=Commentary",
                "-map",
                "0:4",
                "-c:s:0",
                "mov_text"
            ]
        );
        let mut avi = probe;
        avi.streams[1].codec_name = Some("mpeg4".into());
        assert!(
            avi.arguments()
                .unwrap()
                .contains(&"h264_videotoolbox".to_string())
        );
        avi.streams.remove(1);
        assert!(avi.arguments().is_err());
    }

    #[test]
    #[ignore = "Requires the signed desktop bundle and an installed FFmpeg converter"]
    fn sandboxed_movies() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let helpers = root.join("build/YarixAmp Desktop.app/Contents/Helpers");
        let stop = AtomicBool::new(false);

        for ext in ["mkv", "avi"] {
            let input = root.join(format!("scripts/fixtures/plugin-test.{ext}"));
            let original = fs::read(&input).unwrap();
            let mut job = Job::spawn(input.clone(), helpers.join("PluginHost"), 0.);
            let start = std::time::Instant::now();
            while !job.ready(0.) {
                job.check().unwrap();
                assert!(start.elapsed().as_secs() < 10);
                thread::sleep(Duration::from_millis(20));
            }
            let path = job.window.part(0.).unwrap().path();
            let track = yarixamp_core::playback::Track {
                path: path.clone(),
                title: String::new(),
                artist: String::new(),
                start: 0.,
                end: None,
            };
            let movie = crate::video::source::Movie::open(&track, None, "en").unwrap();
            assert!(
                (rodio::Source::total_duration(&movie).unwrap().as_secs_f64() - 2.).abs() < 0.25
            );
            if ext == "mkv" {
                // The fixture has B-frames. MP4 must preserve distinct decode and display times.
                assert!(fs::read(&path).unwrap().windows(4).any(|w| w == b"ctts"));
                assert_eq!(movie.choices.audio.len(), 2);
                assert_eq!(movie.index, 1);
                assert_eq!(
                    crate::video::tracks::preferred(&movie.choices.audio, "ru"),
                    Some(0)
                );
                assert!(!movie.choices.subtitles.is_empty());
            }
            drop(movie);
            drop(job);
            assert!(!path.exists());
            assert_eq!(original, fs::read(&input).unwrap());
            if ext == "avi" {
                let failed = convert(
                    input.clone(),
                    &helpers.join("NetworkPluginHost"),
                    &Window::default(),
                );
                assert!(failed.err().unwrap().to_string().contains("126"));
                let staging = tempfile::tempdir().unwrap();
                let host = staging.path().join("PluginHost");
                fs::copy(helpers.join("PluginHost"), &host).unwrap();
                let mut cmd = Command::new(host);
                cmd.env_clear()
                    .stdin(Stdio::null())
                    .args(["0", "/bin/sleep", "10"]);
                let start = std::time::Instant::now();
                let canceled = run(&mut cmd, &stop, || {
                    if start.elapsed() > Duration::from_millis(400) {
                        stop.store(true, Ordering::Relaxed);
                    }
                    false
                });
                assert_eq!(canceled.unwrap_err().to_string(), "Canceled");
                assert!(start.elapsed() < Duration::from_secs(4));
                assert_eq!(
                    convert(
                        input,
                        &helpers.join("PluginHost"),
                        &Window {
                            canceled: AtomicBool::new(true),
                            ..Default::default()
                        }
                    )
                    .err()
                    .unwrap()
                    .to_string(),
                    "Canceled"
                );
            }
        }
    }
}
