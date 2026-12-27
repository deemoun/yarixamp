//! Explicit, local-only exports. Snapshot the queue before starting the worker.
use super::*;
pub mod cd;
use std::{
    ffi::{CString, c_char},
    fs::File,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
use yarixamp_core::{audio::disk, playback::Track};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const CODECS: [&str; 6] = ["wav", "aiff", "flac", "alac", "ogg", "mp3"];

unsafe extern "C" {
    fn desktop_export_options(
        count: usize,
        selected: usize,
        ogg: bool,
        mp3: bool,
        scope: &mut usize,
        codec: &mut usize,
        kbps: &mut u32,
        rip: *mut std::ffi::c_void,
    ) -> bool;
    fn desktop_export_status(text: *const c_char);
}

#[derive(Clone)]
struct Output {
    folder: PathBuf,
    codec: &'static str,
    kbps: u32,
}

fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err("Canceled".into())
    } else {
        Ok(())
    }
}

fn publish(
    path: &Path,
    folder: &Path,
    title: &str,
    ext: &str,
    cancel: &AtomicBool,
) -> Result<PathBuf> {
    let name = title.replace(['/', ':', '\0'], "-");
    let name = name.trim().trim_start_matches('.');
    let mut base = String::new();
    for c in name.chars() {
        if base.len() + c.len_utf8() > 230 {
            break;
        }
        base.push(c);
    }
    if base.is_empty() {
        base.push_str("Track");
    }
    let mut staged = tempfile::TempPath::try_from_path(path)?;
    for n in 1..=10000 {
        check(cancel)?;
        let name = if n == 1 {
            format!("{base}.{ext}")
        } else {
            format!("{base} ({n}).{ext}")
        };
        let dest = folder.join(name);
        match staged.persist_noclobber(&dest) {
            Ok(()) => return Ok(dest),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => staged = e.path,
            Err(e) => return Err(e.error.into()),
        }
    }
    Err("Too many matching output names".into())
}

impl Output {
    fn write(&self, track: &Track, cancel: &AtomicBool, host: &Path) -> Result<PathBuf> {
        self.convert(track, cancel, host, None)
    }
    fn convert(
        &self,
        track: &Track,
        cancel: &AtomicBool,
        host: &Path,
        rip: Option<(&str, u64, Option<yarixamp_core::tag_edit::Fields>)>,
    ) -> Result<PathBuf> {
        check(cancel)?;
        if list::movie(&track.path) || !track.path.is_file() {
            return Err("Choose a local audio file".into());
        }
        let stage = tempfile::Builder::new()
            .prefix(".yarixamp-")
            .tempdir_in(&self.folder)?;
        let ext = match self.codec {
            "alac" => "m4a",
            other => other,
        };
        let path = stage.path().join(format!("output.{ext}"));
        let plugin = matches!(ext, "mp3" | "ogg");
        if plugin && !offline::can_encode(host, ext) {
            return Err(
                "Install and enable the offline FFmpeg plug-in for MP3 or Ogg export.".into(),
            );
        }
        let pcm = if plugin {
            stage.path().join("input.wav")
        } else {
            path.clone()
        };
        let source = track.decode()?;
        let rate = source.sample_rate();
        let channels = source.channels();
        let frames = disk::encode(
            source,
            &pcm,
            if plugin { "wav" } else { self.codec },
            self.kbps,
            cancel,
        )?;
        if let Some((_, expected, _)) = &rip
            && (rate.get() != 44100 || channels.get() != 2 || frames != *expected)
        {
            return Err(format!("CD read error: {frames} of {expected} stereo frames").into());
        }
        if plugin {
            offline::encode_audio(host, &pcm, &path, ext, self.kbps, cancel)
                .map_err(|e| e.to_string())?;
        }
        check(cancel)?;
        let mut name = None;
        if let Some((title, _, fields)) = rip {
            name = Some(title);
            if let Some(values) = fields {
                let mut edit = yarixamp_core::tag_edit::Edit::open(&path)?;
                edit.values = values;
                edit.save(|_| check(cancel))?;
            }
        }
        let file = File::open(&path)?;
        file.sync_all()?;
        if plugin {
            use lofty::{file::FileType, probe::Probe};
            let expected = if ext == "mp3" {
                FileType::Mpeg
            } else {
                FileType::Vorbis
            };
            let probe = Probe::new(std::io::BufReader::new(file)).guess_file_type()?;
            if probe.file_type() != Some(expected) {
                return Err("Unexpected plug-in output format".into());
            }
        }
        let decoded = Track {
            path: path.clone(),
            start: 0.,
            end: None,
            ..track.clone()
        }
        .decode()?;
        if decoded.sample_rate() != rate || decoded.channels() != channels {
            return Err("Output format mismatch".into());
        }
        let mut n = 0u64;
        for sample in decoded {
            if n.is_multiple_of(32768) {
                check(cancel)?;
            }
            if !sample.is_finite() {
                return Err("Invalid output samples".into());
            }
            n += 1;
        }
        let stride = u64::from(channels.get());
        let tolerance = if plugin { 4096 } else { 0 };
        if n == 0 || !n.is_multiple_of(stride) || (n / stride).abs_diff(frames) > tolerance {
            return Err(format!("Incomplete output: {} of {frames} frames", n / stride).into());
        }
        let title = if let Some(title) = name {
            title.into()
        } else if track.title.is_empty() {
            track
                .path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        } else {
            track.display_name()
        };
        publish(&path, &self.folder, &title, ext, cancel)
    }
}

pub enum Update {
    Progress(String),
    Finished(String),
}
#[derive(Default)]
pub struct Writer {
    pub autoplay: bool,
    armed: Option<Output>,
    running: Option<(Arc<AtomicBool>, thread::JoinHandle<()>)>,
}
fn status(message: &str) {
    let text = CString::new(message.replace('\0', " ")).unwrap();
    unsafe { desktop_export_status(text.as_ptr()) }
}
impl Writer {
    pub fn route(&self, c: &Command, app: &App) -> bool {
        if matches!(c, Command::Stop) {
            self.cancel();
            if self.armed.is_some() {
                let _ = app
                    .proxy
                    .send_event(Message::Mac("writer-cancel".into(), 0.));
            }
            return false;
        }
        if self.armed.is_none() && self.running.is_none() {
            return false;
        }
        let index = match c {
            Command::Play | Command::Toggle | Command::RemotePlay => app.view.editor.list.focus,
            Command::Select(i, rows) => {
                if let Some(rows) = rows {
                    let _ = app.tx.send(Command::List(rows.clone(), false));
                }
                *i
            }
            Command::List(rows, true) => {
                let _ = app.tx.send(Command::List(rows.clone(), false));
                return true;
            }
            Command::Step(_) | Command::Tune(_) => return true,
            _ => return false,
        };
        if self.armed.is_some() {
            let _ = app.proxy.send_event(Message::WriteFrom(index));
        }
        true
    }
    pub fn cancel(&self) {
        if let Some((flag, _)) = &self.running {
            flag.store(true, Ordering::Relaxed);
        }
    }
    pub fn shutdown(&mut self) {
        self.cancel();
        if let Some((_, worker)) = self.running.take() {
            let _ = worker.join();
        }
    }
    pub fn update(&mut self, update: Update) {
        match update {
            Update::Progress(text) => status(&text),
            Update::Finished(text) => {
                self.shutdown();
                status("");
                profile::warn(text);
            }
        }
    }
}
impl App {
    pub fn cancel_writer(&mut self) {
        self.writer.cancel();
        if self.writer.armed.take().is_some() {
            status("");
        }
    }
    pub fn disk_writer(&mut self) {
        if self.writer.running.is_some() || self.writer.armed.is_some() {
            self.cancel_writer();
            return;
        }
        let list = &self.view.editor.list;
        let selected = list.selected.iter().filter(|s| **s != 0).count();
        let (mut scope, mut codec, mut kbps) = (0, 0, 0);
        if !unsafe {
            desktop_export_options(
                list.rows.len(),
                selected,
                offline::can_encode(&offline::helper(), "ogg"),
                offline::can_encode(&offline::helper(), "mp3"),
                &mut scope,
                &mut codec,
                &mut kbps,
                std::ptr::null_mut(),
            )
        } {
            return;
        }
        let Some(&codec) = CODECS.get(codec) else {
            return;
        };
        let mut files = Vec::new();
        let rows = match scope {
            0 => list.rows.iter().skip(list.focus).cloned().collect(),
            1 => list
                .rows
                .iter()
                .zip(&list.selected)
                .filter(|(_, s)| **s != 0)
                .map(|(r, _)| r.clone())
                .collect(),
            2 => list.rows.to_vec(),
            3 => {
                let Some(paths) = rfd::FileDialog::new()
                    .set_title("Choose audio files")
                    .add_filter("Audio", &list::AUDIO_EXTENSIONS)
                    .pick_files()
                else {
                    return;
                };
                files = paths;
                vec![]
            }
            4 => vec![],
            _ => return,
        };
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Choose output folder")
            .pick_folder()
        else {
            return;
        };
        let output = Output {
            folder,
            codec,
            kbps,
        };
        if scope == 4 {
            self.send(Command::Stop);
            self.writer.armed = Some(output);
            status("Press Play to write from the selected track");
        } else {
            self.export_audio(output, rows, files);
        }
    }
    pub fn write_on_play(&mut self, index: usize) {
        let Some(output) = self.writer.armed.take() else {
            return;
        };
        let rows = self
            .view
            .editor
            .list
            .rows
            .iter()
            .skip(index)
            .cloned()
            .collect();
        self.export_audio(output, rows, vec![]);
    }
    fn export_audio(&mut self, output: Output, rows: Vec<Arc<list::Row>>, files: Vec<PathBuf>) {
        self.start_writer(move |stop, proxy| {
            let send = |event| {
                let _ = proxy.send_event(Message::Writer(event));
            };
            let host = offline::helper();
            let rows = if files.is_empty() {
                rows
            } else {
                list::load(files)?
            };
            if rows.is_empty() {
                return Err("No audio files selected".into());
            }
            let mut done = 0;
            let mut failure = None;
            for (n, row) in rows.iter().enumerate() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                send(Update::Progress(format!(
                    "Writing {}/{} — {}",
                    n + 1,
                    rows.len(),
                    row.label()
                )));
                match output.write(&row.track, stop, &host) {
                    Ok(_) => done += 1,
                    Err(e) => {
                        failure.get_or_insert_with(|| format!("{}: {e}", row.label()));
                    }
                }
            }
            let summary = format!(
                "Saved {done} of {} files in {}",
                rows.len(),
                output.folder.display()
            );
            Ok(if stop.load(Ordering::Relaxed) {
                format!("Canceled. {summary}")
            } else if let Some(e) = failure {
                format!("{summary}\nFirst error: {e}")
            } else {
                summary
            })
        });
    }
    fn start_writer(
        &mut self,
        job: impl FnOnce(&AtomicBool, &winit::event_loop::EventLoopProxy<Message>) -> Result<String>
        + Send
        + 'static,
    ) {
        self.send(Command::Stop);
        let proxy = self.proxy.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        status("Preparing audio…");
        let worker = thread::spawn(move || {
            let result = job(&stop, &proxy);
            let _ = proxy.send_event(Message::Writer(Update::Finished(
                result.unwrap_or_else(|e| e.to_string()),
            )));
        });
        self.writer.running = Some((cancel, worker));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    pub(super) fn fixture(folder: &Path) -> Track {
        let path = folder.join("Song.wav");
        let samples: Vec<_> = (0..44100)
            .flat_map(|i| {
                let v = ((i as f32 * 0.063).sin() * 12000.) as i16;
                [v, -v]
            })
            .flat_map(i16::to_le_bytes)
            .collect();
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + samples.len() as u32).to_le_bytes());
        bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0data");
        bytes.extend((samples.len() as u32).to_le_bytes());
        bytes.extend(samples);
        fs::write(&path, bytes).unwrap();
        Track {
            path,
            title: "Song".into(),
            artist: String::new(),
            start: 0.25,
            end: Some(0.75),
        }
    }

    #[test]
    fn cue_and_conflicts() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let track = fixture(folder.path());
        let original = fs::read(&track.path)?;
        let expected = track.decode()?.collect::<Vec<_>>();
        let full = Track {
            start: 0.,
            end: None,
            ..track.clone()
        }
        .decode()?
        .collect::<Vec<_>>();
        assert_eq!(expected.len(), 44100);
        assert!(expected == full[22050..66150]);
        let mut seek = track.decode()?;
        seek.try_seek(std::time::Duration::from_millis(250))?;
        assert_eq!(seek.count(), 22050);
        std::os::unix::fs::symlink("missing", folder.path().join("Song (2).wav"))?;
        let cancel = AtomicBool::new(false);
        for codec in ["wav", "flac", "aiff", "alac"] {
            let out = Output {
                folder: folder.path().into(),
                codec,
                kbps: 256,
            };
            let path = out
                .write(&track, &cancel, Path::new("missing"))
                .unwrap_or_else(|e| panic!("{codec}: {e}"));
            if codec == "wav" {
                assert!(path.ends_with("Song (3).wav"));
            }
            {
                let result = Track {
                    path,
                    start: 0.,
                    end: None,
                    ..track.clone()
                }
                .decode()?
                .collect::<Vec<_>>();
                assert_eq!(result.len(), expected.len());
                assert!(
                    result
                        .iter()
                        .zip(&expected)
                        .all(|(a, b)| (a - b).abs() < 0.00004),
                    "{codec}"
                );
            }
        }
        assert_eq!(original, fs::read(&track.path)?);
        Ok(())
    }

    #[test]
    fn canceled_and_failed_jobs_leave_no_files() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let track = fixture(folder.path());
        let output = Output {
            folder: folder.path().into(),
            codec: "mp3",
            kbps: 192,
        };
        assert!(!offline::can_encode(Path::new("missing"), "mp3"));
        let flag = AtomicBool::new(true);
        assert!(output.write(&track, &flag, Path::new("missing")).is_err());
        flag.store(false, Ordering::Relaxed);
        assert!(output.write(&track, &flag, Path::new("missing")).is_err());
        assert_eq!(fs::read_dir(folder.path())?.count(), 1);
        use rodio::Source;
        let partial = folder.path().join("partial.wav");
        let source = track
            .decode()?
            .periodic_access(std::time::Duration::from_millis(10), |_| {
                flag.store(true, Ordering::Relaxed)
            });
        assert!(disk::encode(source, &partial, "wav", 192, &flag).is_err());
        assert!(flag.load(Ordering::Relaxed));
        Ok(())
    }

    #[test]
    #[ignore = "Requires the signed desktop bundle and FFmpeg plug-in"]
    fn sandboxed_encoders() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let helpers = offline::test_app().join("Contents/Helpers");
        let track = fixture(folder.path());
        let flag = AtomicBool::new(false);
        for codec in ["mp3", "ogg"] {
            assert!(offline::can_encode(&helpers.join("PluginHost"), codec));
            let output = Output {
                folder: folder.path().into(),
                codec,
                kbps: 192,
            };
            let denied = output
                .write(&track, &flag, &helpers.join("NetworkPluginHost"))
                .unwrap_err();
            assert!(denied.to_string().contains("126"), "{denied}");
            let path = output.write(&track, &flag, &helpers.join("PluginHost"))?;
            assert!(path.ends_with(format!("Song.{codec}")));
            let result = Track {
                path,
                start: 0.,
                end: None,
                ..track.clone()
            };
            assert!(result.decode()?.any(|v| v.abs() > 0.1));
        }
        Ok(())
    }
}
