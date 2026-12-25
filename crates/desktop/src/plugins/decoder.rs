//! Local renderer packages and FFmpeg run on a cancellable worker.
use super::*;
use crate::list::{Row, next_id};
use std::{
    io::{Read, Seek},
    num::NonZeroU16,
    process::{Command, Stdio},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tempfile::TempDir;

#[derive(Clone)]
pub(crate) struct Decoder {
    bundle: PathBuf,
    pub(crate) tool: Option<String>,
    pub multi: bool,
}
static ACTIVE: RwLock<BTreeMap<String, Decoder>> = RwLock::new(BTreeMap::new());

pub(super) fn refresh(manager: &Manager) {
    let mut active = BTreeMap::new();
    let mut register = |bundle: &Path, p: &Package| {
        if p.kind != "converter" || !p.reason.is_empty() {
            return;
        }
        for ext in &p.extensions {
            if !matches!(
                ext.as_str(),
                "aac"
                    | "ac3"
                    | "eac3"
                    | "dts"
                    | "wma"
                    | "amr"
                    | "hevc"
                    | "h264"
                    | "h265"
                    | "av1"
                    | "vp9"
                    | "wmv"
            ) && !crate::list::AUDIO_EXTENSIONS.contains(&ext.as_str())
                && !crate::list::VIDEO_EXTENSIONS.contains(&ext.as_str())
            {
                active.entry(ext.clone()).or_insert_with(|| Decoder {
                    bundle: bundle.into(),
                    tool: p.renderer.clone(),
                    multi: p.songs.contains(ext),
                });
            }
        }
    };
    for (e, r) in manager.entries.iter().zip(&manager.registry.packages) {
        if r.enabled
            && let Some(p) = &e.package
        {
            register(&e.path, p)
        }
    }
    if let Some(path) = offline::plugin_path(&offline::helper())
        && let Ok(p) = package::read(&path)
        && p.id == FFMPEG
    {
        register(&path, &p)
    }
    *ACTIVE.write().unwrap() = active;
}
pub(crate) fn extensions() -> Vec<String> {
    ACTIVE.read().unwrap().keys().cloned().collect()
}
pub(crate) fn lookup(path: &Path) -> Option<Decoder> {
    ACTIVE
        .read()
        .unwrap()
        .get(&path.extension()?.to_str()?.to_ascii_lowercase())
        .cloned()
}

pub(crate) struct Job {
    pub id: u64,
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<std::result::Result<TempDir, String>>,
    ready: Option<TempDir>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release)
    }
}
impl Job {
    pub fn start(id: u64, path: PathBuf, song: Option<NonZeroU16>, decoder: Decoder) -> Self {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            let result =
                render(&decoder, &path, song, &offline::helper(), &flag).map_err(|e| e.to_string());
            let _ = tx.send(result);
        });
        Self {
            id,
            cancel,
            rx,
            ready: None,
        }
    }
    pub fn waiting(&self) -> bool {
        self.ready.is_none()
    }
    pub fn poll(&mut self) -> Result<Option<PathBuf>> {
        if self.waiting() {
            match self.rx.try_recv() {
                Ok(result) => self.ready = Some(result?),
                Err(mpsc::TryRecvError::Empty) => return Ok(None),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(self.ready.as_ref().map(output_path))
    }
}

pub(super) fn output_path(dir: &TempDir) -> PathBuf {
    let wav = dir.path().join("audio.wav");
    if wav.is_file() {
        wav
    } else {
        dir.path().join("audio.flac")
    }
}
struct Stage {
    dir: TempDir,
    tools: TempDir,
    input: PathBuf,
}
impl Stage {
    fn new(decoder: &Decoder, path: &Path, helper: &Path) -> Result<Self> {
        let cache = std::env::home_dir()
            .ok_or("Missing cache directory")?
            .join("Library/Caches/YarixAmp/Converted");
        fs::create_dir_all(&cache)?;
        let dir = tempfile::Builder::new()
            .prefix("audio-")
            .tempdir_in(cache)?;
        let stage = tempfile::tempdir()?;
        let root = stage.path();
        let host = root.join("PluginHost");
        fs::copy(helper, &host)?;
        let contents = root.join("Contents");
        package::copy(&decoder.bundle.join("Contents"), &contents)?;
        let mut input = path.to_owned();
        if decoder.tool.is_some() {
            input = dir
                .path()
                .join("input")
                .with_extension(path.extension().ok_or("Missing extension")?);
            if path.metadata()?.len() > 256 << 20 {
                return Err("Module exceeds 256 MiB".into());
            }
            fs::copy(path, &input)?;
        }
        Ok(Self {
            dir,
            tools: stage,
            input,
        })
    }
    fn command(&self, decoder: &Decoder, info: bool, song: Option<NonZeroU16>) -> Command {
        let root = self.tools.path();
        let host = root.join("PluginHost");
        let contents = root.join("Contents");
        let mut cmd = Command::new(host);
        cmd.current_dir(root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LANG", "en_US.UTF-8")
            .arg("0")
            .arg(
                contents
                    .join("MacOS")
                    .join(decoder.tool.as_deref().unwrap_or("ffmpeg")),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if info {
            cmd.arg("--info");
        }
        if let Some(n) = song {
            cmd.arg("--track").arg(n.to_string());
        }
        cmd
    }

    fn info(&self, decoder: &Decoder, row: &mut Row, deadline: Instant) -> Result<u16> {
        let mut file = tempfile::tempfile()?;
        let mut cmd = self.command(decoder, true, row.song);
        cmd.arg(&self.input).stdout(file.try_clone()?);
        if !offline::run(&mut cmd, &AtomicBool::new(false), || {
            Instant::now() >= deadline || file.metadata().is_ok_and(|m| m.len() > 65536)
        })
        .map_err(|e| e.to_string())?
        {
            return Err("Renderer metadata timeout or size limit".into());
        }
        file.rewind()?;
        let mut data = String::new();
        file.take(65537).read_to_string(&mut data)?;
        if data.len() > 65536 {
            return Err("Renderer metadata exceeds 64 KiB".into());
        }
        let mut count = 1;
        for line in data.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key {
                "tracks" => count = value.parse()?,
                "duration" => row.duration = value.parse()?,
                "title" if !value.is_empty() => row.track.title = value.chars().take(512).collect(),
                "artist" if !value.is_empty() => {
                    row.track.artist = value.chars().take(512).collect()
                }
                _ => (),
            }
        }
        if !(1..=512).contains(&count)
            || row.song.is_some_and(|n| n.get() > count)
            || !(0.0..yarixamp_core::playlist::MAX_SECONDS).contains(&row.duration)
        {
            return Err("Invalid song count, index or duration".into());
        }
        Ok(count)
    }
}

pub(crate) fn expand(
    rows: Vec<Arc<Row>>,
    start: Option<usize>,
    helper: &Path,
) -> Result<(Vec<Arc<Row>>, Option<usize>)> {
    let mut out = Vec::with_capacity(rows.len());
    let mut position = start;
    for (i, row) in rows.into_iter().enumerate() {
        if start == Some(i) {
            position = Some(out.len())
        }
        let Some(d) = lookup(&row.track.path).filter(|d| d.tool.is_some()) else {
            if row.song.is_some() {
                return Err("Enable a multi-song decoder for this track".into());
            }
            out.push(row);
            continue;
        };
        if row.track.start != 0. || row.track.end.is_some() {
            out.push(row);
            continue;
        }
        if row.song.is_some() && !d.multi {
            return Err("This renderer does not support numbered songs".into());
        }
        let mut first = (*row).clone();
        let stage = Stage::new(&d, &row.track.path, helper)?;
        let deadline = Instant::now() + Duration::from_secs(60);
        if !d.multi {
            // Older single-song renderers can render audio without supporting --info.
            if stage.info(&d, &mut first, deadline).is_ok() {
                out.push(Arc::new(first));
            } else {
                out.push(row);
            }
            continue;
        }
        let count = stage.info(&d, &mut first, deadline)?;
        if first.song.is_some() || count == 1 {
            out.push(Arc::new(first));
            continue;
        }
        first.song = NonZeroU16::new(1);
        out.push(Arc::new(first));
        for n in 2..=count {
            let mut item = (*row).clone();
            item.id = next_id();
            item.song = NonZeroU16::new(n);
            stage.info(&d, &mut item, deadline)?;
            out.push(Arc::new(item));
        }
    }
    Ok((out, position))
}

pub(super) fn render(
    decoder: &Decoder,
    path: &Path,
    song: Option<NonZeroU16>,
    helper: &Path,
    cancel: &AtomicBool,
) -> Result<TempDir> {
    if song.is_some() && !decoder.multi {
        return Err("Multi-song renderer required".into());
    }
    let stage = Stage::new(decoder, path, helper)?;
    let mut cmd = stage.command(decoder, false, song);
    let dir = stage.dir;
    let output = dir.path().join(if decoder.tool.is_some() {
        "audio.wav"
    } else {
        "audio.flac"
    });
    if decoder.tool.is_some() {
        cmd.arg(stage.input).arg(&output);
    } else {
        cmd.args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "pipe",
            "-i",
            "pipe:0",
            "-vn",
            "-map",
            "0:a:0",
            "-c:a",
            "flac",
            "-f",
            "flac",
        ])
        .arg(&output)
        .stdin(fs::File::open(path)?);
        // FFmpeg needs the file protocol for its own output, never for input.
    }
    let start = Instant::now();
    if !offline::run(&mut cmd, cancel, || {
        start.elapsed() > Duration::from_secs(300)
            || output.metadata().is_ok_and(|m| m.len() > 2 << 30)
    })
    .map_err(|e| e.to_string())?
    {
        return Err("Audio render exceeded five minutes or 2 GiB".into());
    }
    let meta = output.symlink_metadata()?;
    if !meta.is_file() || meta.len() < 44 || meta.len() > 2 << 30 {
        return Err("Invalid decoder output".into());
    }
    Ok(dir)
}

#[test]
#[ignore = "Requires the signed offline helper and Chiptune bundle"]
fn multi_song() -> Result<()> {
    use crate::list;
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("Demo #1.nsf");
    // Synthetic NSF. Init sets the pulse period from the zero-based song index.
    let mut nsf = vec![0u8; 128];
    nsf[..14].copy_from_slice(b"NESM\x1a\x01\x02\x01\x00\x80\x00\x80\x15\x80");
    nsf[14..18].copy_from_slice(b"Demo");
    nsf[110..112].copy_from_slice(&16639u16.to_le_bytes());
    nsf.extend([
        0xaa, 0xa9, 1, 0x8d, 0x15, 0x40, 0xa9, 0xbf, 0x8d, 0, 0x40, 0x8e, 2, 0x40, 0xa9, 1, 0x8d,
        3, 0x40, 0x60, 0x60, 0x60,
    ]);
    fs::write(&path, &nsf)?;
    let bundle = PathBuf::from(std::env::var("YARIXAMP_FFMPEG_PLUGIN")?)
        .with_file_name("YarixAmp Chiptune.macampplugin");
    let mut m = Manager::open(tmp.path(), &State::default())?;
    m.install(&bundle, |_| true)?;
    m.action(
        &format!("plugins-toggle:{}", m.registry.packages[0].folder),
        0,
        &State::default(),
    )?;
    let d = lookup(&path).unwrap();
    assert!(d.multi);
    let rows = list::load(vec![path.clone()])?;
    assert_eq!(rows.len(), 2);
    let mut pcm = vec![];
    for (index, row) in rows.iter().enumerate() {
        let n = index + 1;
        assert_eq!(row.track.title, format!("Demo #{n}"));
        assert!(row.duration > 0.);
        assert!(row.location()?.ends_with(&format!("#track={n}")));
        let dir = render(
            &d,
            &path,
            row.song,
            &offline::helper(),
            &AtomicBool::new(false),
        )?;
        let track = list::load(vec![output_path(&dir)])?;
        let samples = track[0].track.decode()?.take(65536).collect::<Vec<_>>();
        assert!(samples.iter().any(|s| s.abs() > 0.001));
        pcm.push(samples);
    }
    assert_ne!(pcm[0], pcm[1]);
    let mut list = list::List::default();
    list.insert(rows.clone(), true);
    list.insert(rows, false);
    list.dedup(0);
    assert_eq!(list.rows.len(), 2);
    for ext in ["m3u8", "pls"] {
        let file = tmp.path().join(format!("songs.{ext}"));
        list::export(&list.rows, &file, true)?;
        let copy = list::load(vec![file])?;
        assert_eq!(copy.len(), 2);
        assert_eq!(copy[1].location()?, list.rows[1].location()?);
    }
    assert_eq!(fs::read(&path)?, nsf);
    let src = Path::new("../../build/chiptune-plugin/src-0.6.5");
    if src.join("test.nsf").exists() {
        // Exercise the local libgme fixtures and three-song header.
        let root = tmp.path().join("album");
        fs::create_dir(&root)?;
        let mut soundtrack = fs::read(src.join("test.nsf"))?;
        soundtrack[6] = 3;
        fs::write(root.join("game.nsf"), soundtrack)?;
        fs::copy(src.join("test.vgz"), root.join("song.vgz"))?;
        let album = list::load(vec![root])?;
        assert_eq!(album.len(), 4);
        for (i, row) in album[..3].iter().enumerate() {
            assert_eq!(row.track.title, format!("Tetris (GB) #{}", i + 1));
            assert!((row.duration - 158.).abs() < 0.5);
        }
        assert_eq!(album[3].track.title, "Blast Processing Power");
        assert_eq!(album[3].track.artist, "Ivan YO");
    }
    m.remove(0)?;
    Ok(())
}
