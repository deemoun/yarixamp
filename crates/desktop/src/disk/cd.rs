//! macOS exposes CD audio as numbered AIFF files and a session table.
use super::*;
use serde::Deserialize;
use serde_json::Value;
use std::{
    ffi::{CStr, c_void},
    fs,
    io::Read,
    time::Duration,
};
use yarixamp_core::{playlist, tag_edit::Fields};

unsafe extern "C" {
    fn cd_parse(data: *const u8, len: usize, context: *mut c_void);
    fn cd_id(text: *const c_char, out: *mut c_char);
    fn cd_choose(context: *mut c_void);
    fn cd_tracks(title: *const c_char, lines: *const c_char, context: *mut c_void);
    fn cd_eject(path: *const c_char) -> bool;
}

// AppKit and Foundation return JSON synchronously, without sharing object ownership.
#[unsafe(no_mangle)]
unsafe extern "C" fn desktop_cd_result(json: *const c_char, context: *mut c_void) {
    if !json.is_null() {
        unsafe { *context.cast::<Vec<u8>>() = CStr::from_ptr(json).to_bytes().to_vec() };
    }
}
fn receive<T: serde::de::DeserializeOwned>(call: impl FnOnce(*mut c_void)) -> Result<Option<T>> {
    let mut data = Vec::<u8>::new();
    call((&mut data as *mut Vec<u8>).cast());
    Ok(if data.is_empty() {
        None
    } else {
        Some(serde_json::from_slice(&data)?)
    })
}

#[derive(Deserialize)]
struct Toc {
    #[serde(rename = "Sessions")]
    sessions: Vec<Session>,
}
#[derive(Deserialize)]
struct Session {
    #[serde(rename = "Session Number")]
    number: Option<u8>,
    #[serde(rename = "Leadout Block")]
    end: u32,
    #[serde(rename = "Track Array")]
    tracks: Vec<Point>,
}
#[derive(Deserialize)]
struct Point {
    #[serde(rename = "Point")]
    number: u8,
    #[serde(rename = "Start Block")]
    start: u32,
    #[serde(rename = "Data", default)]
    data: Value,
}
#[derive(Clone)]
struct Song {
    number: u8,
    sectors: u32,
    track: Track,
}
pub struct Disc {
    root: PathBuf,
    toc: String,
    id: String,
    songs: Vec<Song>,
    artist: String,
    album: String,
    year: String,
}
fn identity(first: u8, last: u8, end: u32, starts: &[u32]) -> String {
    use std::fmt::Write;
    let mut s = format!("{first:02X}{last:02X}{end:08X}");
    for i in 0..99 {
        write!(s, "{:08X}", starts.get(i).copied().unwrap_or_default()).unwrap();
    }
    let mut out = [0; 29];
    unsafe {
        cd_id(CString::new(s).unwrap().as_ptr(), out.as_mut_ptr());
        CStr::from_ptr(out.as_ptr())
            .to_string_lossy()
            .replace('+', ".")
            .replace('/', "_")
            .replace('=', "-")
    }
}
fn credit(v: &Value) -> String {
    v["artist-credit"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| format!("{}{}", text(&a["name"]), text(&a["joinphrase"])))
        .collect()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
impl Disc {
    fn read(root: PathBuf) -> Result<Self> {
        let path = root.join(".TOC.plist");
        if !path.symlink_metadata()?.is_file() {
            return Err("Invalid disc table".into());
        }
        let mut data = Vec::new();
        File::open(path)?.take(1048577).read_to_end(&mut data)?;
        if data.len() > 1048576 {
            return Err("Disc table too large".into());
        }
        let toc: Toc = receive(|ctx| unsafe { cd_parse(data.as_ptr(), data.len(), ctx) })?
            .ok_or("Invalid CD table")?;
        let session = toc
            .sessions
            .into_iter()
            .find(|s| s.number.unwrap_or(1) == 1)
            .ok_or("No audio session")?;
        let mut points = session.tracks;
        points.sort_by_key(|t| t.number);
        if points.is_empty()
            || points.len() > 99
            || session.end >= i32::MAX as u32
            || points[0].number == 0
            || points.last().unwrap().number > 99
            || points.last().unwrap().start >= session.end
            || points
                .windows(2)
                .any(|w| w[0].number >= w[1].number || w[0].start >= w[1].start)
        {
            return Err("Invalid CD track boundaries".into());
        }
        let mut files = std::collections::BTreeMap::new();
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(n) = digits.parse::<u8>()
                && name[digits.len()..].starts_with([' ', '.', '-', '_'])
                && (name.ends_with(".aiff") || name.ends_with(".aif"))
                && entry.file_type()?.is_file()
                && files.insert(n, entry.path()).is_some()
            {
                return Err("Duplicate CD track".into());
            }
        }
        let mut songs = vec![];
        let mut starts = vec![];
        let shift = if points[0].start < 150 { 150 } else { 0 };
        let mut end = 0;
        for (i, p) in points.iter().enumerate() {
            match &p.data {
                Value::Null | Value::Bool(false) => (),
                Value::Bool(true) => continue,
                n if n.as_u64() == Some(0) => (),
                n if n.as_u64() == Some(1) => continue,
                _ => return Err("Invalid CD track type".into()),
            }
            end = points.get(i + 1).map_or(session.end, |t| t.start);
            starts.push(p.start + shift);
            let number = p.number;
            let path = files
                .remove(&number)
                .ok_or_else(|| format!("Missing AIFF track {number}"))?;
            songs.push(Song {
                number,
                sectors: end - p.start,
                track: Track {
                    path,
                    title: format!("Track {number}"),
                    artist: String::new(),
                    start: 0.,
                    end: None,
                },
            });
        }
        let first = songs.first().ok_or("No audio tracks")?.number;
        let last = songs.last().unwrap().number;
        let end = end + shift;
        let id = identity(first, last, end, &starts);
        let toc = format!(
            "{first}+{last}+{end}+{}",
            starts
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join("+")
        );
        Ok(Self {
            root,
            toc,
            id,
            songs,
            artist: String::new(),
            album: String::new(),
            year: String::new(),
        })
    }
    fn lookup(&mut self, base: &str) -> Result<()> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .max_redirects(0)
            .build()
            .into();
        let url = format!(
            "{base}/{}?toc={}&inc=recordings+artist-credits&fmt=json",
            self.id, self.toc
        );
        let data = agent
            .get(&url)
            .header(
                "User-Agent",
                concat!(
                    "YarixAmp/",
                    env!("CARGO_PKG_VERSION"),
                    " (macOS audio player)"
                ),
            )
            .call()?
            .body_mut()
            .with_config()
            .limit(2_097_152)
            .read_to_vec()?;
        let json: Value = serde_json::from_slice(&data)?;
        for release in json["releases"].as_array().into_iter().flatten() {
            for medium in release["media"].as_array().into_iter().flatten() {
                if !medium["discs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|d| text(&d["id"]) == self.id)
                {
                    continue;
                }
                self.artist = credit(release);
                self.album = text(&release["title"]).into();
                self.year = text(&release["date"])
                    .chars()
                    .take(4)
                    .filter(char::is_ascii_digit)
                    .collect();
                for t in medium["tracks"].as_array().into_iter().flatten() {
                    if let Some(s) = self.songs.iter_mut().find(|s| t["position"] == s.number) {
                        let name = text(&t["title"]);
                        if !name.is_empty() {
                            s.track.title = name.into()
                        }
                        s.track.artist = credit(t);
                        if s.track.artist.is_empty() {
                            s.track.artist = self.artist.clone()
                        }
                    }
                }
                return Ok(());
            }
        }
        Err("No matching disc found".into())
    }
    fn rows(&self) -> Vec<Arc<list::Row>> {
        self.songs
            .iter()
            .map(|s| {
                Arc::new(list::Row {
                    audio_info: None,
                    song: None,
                    #[cfg(target_os = "macos")]
                    remote: None,
                    id: list::next_id(),
                    track: s.track.clone(),
                    duration: f64::from(s.sectors) / 75.,
                })
            })
            .collect()
    }
    fn current(&self) -> bool {
        Self::read(self.root.clone()).is_ok_and(|d| {
            d.id == self.id
                && self
                    .songs
                    .iter()
                    .all(|s| d.songs.iter().any(|t| t.track.path == s.track.path))
        })
    }
}
#[derive(Deserialize)]
struct Options {
    pattern: String,
    playlist: String,
    tags: bool,
    library: bool,
    collection: bool,
    m3u: bool,
    extended: bool,
    pls: bool,
}

impl App {
    fn release_disc(&self) -> Result<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.send(Command::ReleaseDisc(tx));
        rx.recv_timeout(Duration::from_secs(2))
            .map_err(|_| "Audio device is busy")?;
        Ok(())
    }
    pub fn open_cd(&mut self, mounted: Option<PathBuf>) {
        let auto = mounted.is_some();
        if self.writer.running.is_some() || self.writer.armed.is_some() || self.view.editor.busy {
            if !auto {
                profile::warn("Finish the current operation before opening a CD")
            }
            return;
        }
        let root = if let Some(path) = mounted {
            if !self.writer.autoplay {
                return;
            }
            path
        } else {
            let Ok(Some(mut paths)) = receive::<Vec<PathBuf>>(|ctx| unsafe { cd_choose(ctx) })
            else {
                return;
            };
            let Some(path) = paths.pop() else { return };
            path
        };
        match Disc::read(root) {
            Ok(cd) if auto => self.imported(Ok(cd.rows()), true),
            Ok(cd) => self.show_cd(cd),
            Err(e) if !auto => profile::warn(e),
            _ => (),
        }
    }
    pub fn show_cd(&mut self, cd: Disc) {
        if let Err(e) = self.cd_action(cd) {
            profile::warn(e)
        }
    }
    fn cd_action(&mut self, mut cd: Disc) -> Result<()> {
        if !cd.current()
            || self.writer.running.is_some()
            || self.writer.armed.is_some()
            || self.view.editor.busy
        {
            return Err("Disc changed or player busy".into());
        }
        let title = CString::new(if cd.album.is_empty() {
            "Audio CD".into()
        } else {
            format!("{} — {} {}", cd.artist, cd.album, cd.year)
        })?;
        let lines = CString::new(
            cd.songs
                .iter()
                .map(|s| {
                    let sec = s.sectors / 75;
                    format!(
                        "{:02}    {}:{:02}    {}",
                        s.number,
                        sec / 60,
                        sec % 60,
                        s.track.display_name().replace(['\n', '\r'], " ")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )?;
        let Some(indices) =
            receive::<Vec<usize>>(|ctx| unsafe { cd_tracks(title.as_ptr(), lines.as_ptr(), ctx) })?
        else {
            return Ok(());
        };
        let (&action, selected) = indices.split_first().ok_or("Missing CD command")?;
        if !cd.current() {
            return Err("CD changed or ejected".into());
        }
        if action == 3 {
            let proxy = self.proxy.clone();
            let mut disc = cd;
            thread::spawn(move || {
                let error = disc
                    .lookup("https://musicbrainz.org/ws/2/discid")
                    .err()
                    .map(|e| e.to_string());
                let _ = proxy.send_event(Message::Disc(Box::new(disc), error));
            });
            return Ok(());
        }
        if action == 4 {
            self.release_disc()?;
            if !unsafe { cd_eject(CString::new(cd.root.as_os_str().as_encoded_bytes())?.as_ptr()) }
            {
                return Err("Could not eject CD".into());
            }
            return Ok(());
        }
        if selected.is_empty() {
            return Err("Select a track".into());
        }
        let total = cd.songs.len();
        let mut i = 0;
        cd.songs.retain(|_| {
            i += 1;
            selected.contains(&(i - 1))
        });
        if action < 2 {
            self.imported(Ok(cd.rows()), action == 0);
            return Ok(());
        }
        let (mut codec, mut kbps) = (0, 0);
        let Some(opts) = receive::<Options>(|ctx| unsafe {
            desktop_export_options(
                1,
                1,
                offline::can_encode(&offline::helper(), "ogg"),
                offline::can_encode(&offline::helper(), "mp3"),
                &mut 0,
                &mut codec,
                &mut kbps,
                ctx,
            );
        })?
        else {
            return Ok(());
        };
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Choose CD output folder")
            .pick_folder()
        else {
            return Ok(());
        };
        let output = Output {
            folder,
            codec: CODECS.get(codec).ok_or("Invalid audio format")?,
            kbps,
        };
        self.release_disc()?;
        self.start_writer(move |stop, proxy| {
            cd.rip(&opts, &output, total, stop, |event| {
                let _ = proxy.send_event(event);
            })
        });
        Ok(())
    }
}

mod rip;
#[cfg(test)]
mod tests;
