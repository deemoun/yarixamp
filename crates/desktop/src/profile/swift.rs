//! Explicit, read-only import of Swift JSON. Never deserialize plug-in or network settings.
use super::*;
use crate::{audio::Visual, list};
use std::{collections::HashSet, io::Read, sync::Arc};
use url::Url;
use uuid::Uuid;
use yarixamp_core::{
    bookmarks::{Bookmark, Candidate, Edit},
    playback, playlist,
};

const LIMIT: u64 = 32 * 1024 * 1024;

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("Expected a regular JSON file".into());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("JSON exceeds 32 MiB".into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}

#[derive(Deserialize)]
struct Item {
    url: String,
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    duration: f64,
}

impl Item {
    fn row(self) -> Result<Arc<Row>> {
        let url = Url::parse(&self.url)?;
        if !self.url.starts_with("file:///")
            || self.url.starts_with("file:////")
            || url.query().is_some()
            || url.fragment().is_some_and(|f| !f.starts_with("t="))
        {
            return Err("Expected a local track or CUE segment".into());
        }
        let entry = playlist::Entry {
            location: self.url,
            ..Default::default()
        };
        let (file, start, end) = playback::media_range(&entry)?;
        let path = playback::local_path(file)?;
        if !path.is_absolute()
            || path.as_os_str().as_encoded_bytes().contains(&0)
            || !path.extension().is_some_and(|e| {
                list::MEDIA_EXTENSIONS
                    .iter()
                    .any(|ext| e.eq_ignore_ascii_case(ext))
            })
        {
            return Err("Unsupported local audio file".into());
        }
        let title = if self.title.is_empty() {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        } else {
            self.title
        };
        let duration = end.map_or(self.duration, |to| to - start);
        Ok(Arc::new(Row {
            id: list::next_id(),
            track: playback::Track {
                path,
                title,
                artist: self.artist,
                start,
                end,
            },
            duration: if (0.0..playlist::MAX_SECONDS).contains(&duration) {
                duration
            } else {
                0.
            },
        }))
    }
}

fn bookmark_row(b: &Bookmark) -> Result<Arc<Row>> {
    Item {
        url: b.url.clone(),
        title: b.title.clone(),
        artist: String::new(),
        duration: 0.,
    }
    .row()
}

fn candidate(row: &Row, id: String) -> Result<Candidate> {
    Ok(Candidate {
        bookmark: Bookmark {
            id,
            url: row.location()?,
            title: String::new(),
        },
        display: row.label(),
    })
}

fn validate_mark(b: &Bookmark) -> Result<()> {
    if b.url.starts_with("file:") {
        bookmark_row(b)?;
    } else {
        let url = Url::parse(&b.url)?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.as_str() != b.url
            || b.url.len() > 8192
        {
            return Err(
                "Use a public station URL without credentials, query or fragment for bookmarks."
                    .into(),
            );
        }
    }
    Ok(())
}

impl Profile {
    pub(super) fn bookmarks(&self) -> Result<Vec<Bookmark>> {
        let path = self.dir.join("bookmarks.json");
        if !path.try_exists()? {
            return Ok(vec![]);
        }
        let mut items: Vec<Bookmark> = read(&path)?;
        let mut ids = HashSet::new();
        for b in &mut items {
            if !ids.insert(Uuid::parse_str(&b.id)?) {
                return Err("Duplicate bookmark ID".into());
            }
            if let Some(relative) = b.url.strip_prefix("./") {
                let base = self.base().ok_or("Missing portable root")?;
                let url = Url::from_directory_path(base)
                    .map_err(|_| "Invalid root")?
                    .join(relative)?;
                if !playback::local_path(url.as_str())?.starts_with(base) {
                    return Err("Invalid portable bookmark".into());
                }
                b.url = url.into();
            }
            validate_mark(b)?;
        }
        Ok(items)
    }

    fn edit(&self, current: &[Bookmark], edit: Edit) -> Result<Vec<Bookmark>> {
        if self.bookmarks()? != current {
            return Err("Bookmarks changed on disk. Reopen the player.".into());
        }
        let mut next = current.to_vec();
        edit.apply(&mut next);
        for b in &next {
            validate_mark(b)?;
        }
        let mut stored = next.clone();
        if let Some(base) = self.base() {
            let root = Url::from_directory_path(base).map_err(|_| "Invalid portable root")?;
            for b in &mut stored {
                if let Some(relative) = b.url.strip_prefix(root.as_str()) {
                    b.url = format!("./{relative}");
                }
            }
        }
        let bytes = serde_json::to_vec(&stored)?;
        if bytes.len() as u64 > LIMIT {
            return Err("Bookmarks exceed 32 MiB".into());
        }
        write(&self.dir.join("bookmarks.json"), &bytes)?;
        Ok(next)
    }
}

#[derive(Deserialize)]
struct Marks {
    #[serde(rename = "bookmarksStorage")]
    bookmarks: Vec<Bookmark>,
}

impl Marks {
    fn merge(self, current: &[Bookmark], stations: bool) -> Result<Vec<Candidate>> {
        let mut ids: HashSet<_> = current
            .iter()
            .map(|b| Uuid::parse_str(&b.id))
            .collect::<std::result::Result<_, _>>()?;
        let mut urls: HashSet<String> = current.iter().map(|b| b.url.clone()).collect();
        let mut add = vec![];
        for b in self.bookmarks {
            let c = if stations {
                if b.url.starts_with("file:") {
                    continue;
                }
                let Ok(url) = Url::parse(&b.url) else {
                    continue;
                };
                let mut bookmark = Bookmark {
                    url: url.into(),
                    ..b
                };
                if validate_mark(&bookmark).is_err() {
                    continue;
                }
                if bookmark.title.is_empty() {
                    bookmark.title = bookmark.url.clone();
                }
                Candidate {
                    bookmark,
                    display: String::new(),
                }
            } else {
                let Ok(row) = bookmark_row(&b) else { continue };
                candidate(&row, b.id)?
            };
            if urls.insert(c.bookmark.url.clone()) {
                if !ids.insert(Uuid::parse_str(&c.bookmark.id)?) {
                    return Err("Conflicting bookmark IDs".into());
                }
                add.push(c);
            }
        }
        Ok(add)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionSettings {
    show_numbers_in_playlist: Option<bool>,
    visualizer_show_peaks: Option<bool>,
    dim_titlebars_storage: Option<bool>,
    use_skinned_cursors_storage: Option<bool>,
    convert_underscore_storage: Option<bool>,
    convert_percent20_storage: Option<bool>,
    sort_files_on_load_storage: Option<bool>,
    save_playlist_relative_paths_storage: Option<bool>,
    manual_playlist_advance_storage: Option<bool>,
    #[cfg(target_os = "macos")]
    video_keep_aspect_storage: Option<bool>,
    #[cfg(target_os = "macos")]
    video_auto_open_storage: Option<bool>,
    #[cfg(target_os = "macos")]
    video_auto_close_storage: Option<bool>,
    #[cfg(target_os = "macos")]
    video_auto_resize_storage: Option<bool>,
    #[cfg(target_os = "macos")]
    video_remove_fullscreen_on_stop_storage: Option<bool>,
    #[cfg(target_os = "macos")]
    video_disable_screensaver_storage: Option<bool>,
    #[cfg(target_os = "macos")]
    video_stop_on_close_storage: Option<bool>,
    #[cfg(target_os = "macos")]
    video_subtitle_language: Option<String>,

    volume: f32,
    balance: f32,
    is_eq_enabled: bool,
    is_eq_auto: bool,
    preamp_db: f32,
    eq_bands_db: [f32; 10],
    is_shuffle: bool,
    is_repeat: bool,
    scale_factor: usize,
    interface_scale_storage: Option<usize>,
    is_always_on_top: bool,
    time_display_mode: String,
    visualizer_mode: u8,
    crossfade_seconds_storage: Option<f64>,
    is_dsp_enabled: bool,
    dsp_pitch_semitones: f64,
    dsp_playback_rate: f64,
    dsp_reverb_mix: f64,
}

impl SessionSettings {
    fn apply(self, mut s: Settings) -> Result<Settings> {
        if let Some(value) = self.show_numbers_in_playlist {
            s.display.numbers = value;
        }
        if let Some(value) = self.visualizer_show_peaks {
            s.display.peaks = value;
        }
        if let Some(value) = self.dim_titlebars_storage {
            s.display.dim = value;
        }
        if let Some(value) = self.use_skinned_cursors_storage {
            s.display.cursors = value;
        }
        if let Some(value) = self.convert_underscore_storage {
            s.display.underscores = value;
        }
        if let Some(value) = self.convert_percent20_storage {
            s.display.spaces = value;
        }
        if let Some(value) = self.sort_files_on_load_storage {
            s.display.sort = value;
        }
        if let Some(value) = self.save_playlist_relative_paths_storage {
            s.display.relative = value;
        }
        if let Some(value) = self.manual_playlist_advance_storage {
            s.manual = value;
        }
        #[cfg(target_os = "macos")]
        if let Some(value) = self.video_keep_aspect_storage {
            s.video.aspect = value;
        }
        #[cfg(target_os = "macos")]
        if let Some(value) = self.video_auto_open_storage {
            s.video.open = value;
        }
        #[cfg(target_os = "macos")]
        if let Some(value) = self.video_auto_close_storage {
            s.video.close = value;
        }
        #[cfg(target_os = "macos")]
        if let Some(value) = self.video_auto_resize_storage {
            s.video.resize = value;
        }
        #[cfg(target_os = "macos")]
        if let Some(value) = self.video_remove_fullscreen_on_stop_storage {
            s.video.exit_full = value;
        }
        #[cfg(target_os = "macos")]
        if let Some(value) = self.video_disable_screensaver_storage {
            s.video.awake = value;
        }
        #[cfg(target_os = "macos")]
        if let Some(value) = self.video_stop_on_close_storage {
            s.video.stop = value;
        }
        #[cfg(target_os = "macos")]
        if let Some(language) = self.video_subtitle_language.filter(|tag| !tag.is_empty()) {
            s.languages.subtitles = language;
            s.video.captions = true;
        }
        s.volume = self.volume;
        s.balance = self.balance;
        s.eq = self.is_eq_enabled;
        s.auto_eq = self.is_eq_auto;
        s.gains[0] = self.preamp_db;
        s.gains[1..].copy_from_slice(&self.eq_bands_db);
        s.shuffle = self.is_shuffle;
        s.repeat = self.is_repeat;
        s.pinned = self.is_always_on_top;
        s.remaining = match self.time_display_mode.as_str() {
            "remaining" => true,
            "elapsed" => false,
            _ => return Err("Invalid clock mode".into()),
        };
        if !matches!(self.scale_factor, 1 | 2)
            || !matches!(self.interface_scale_storage, None | Some(100 | 150 | 200))
        {
            return Err("Invalid Swift scale".into());
        }
        s.scale = (self.scale_factor * self.interface_scale_storage.unwrap_or(100) + 50) / 100;
        s.sound.visual = match self.visualizer_mode {
            0 => Visual::Spectrum,
            1 => Visual::Waveform,
            2 => Visual::Off,
            _ => return Err("Invalid visualization".into()),
        };
        s.sound.crossfade = self.crossfade_seconds_storage.unwrap_or(0.);
        if self.is_dsp_enabled {
            if !(0.5..=2.).contains(&self.dsp_playback_rate)
                || !(-24.0..=24.).contains(&self.dsp_pitch_semitones)
                || !(0.0..=100.).contains(&self.dsp_reverb_mix)
            {
                return Err("Unsupported DSP values".into());
            }
            s.sound.speed_percent = (100. * self.dsp_playback_rate).round() as u16;
            s.sound.pitch_semitones = self.dsp_pitch_semitones.round() as i8;
            s.sound.reverb_percent = self.dsp_reverb_mix.round() as u8;
        } else {
            s.sound.speed_percent = 100;
            s.sound.pitch_semitones = 0;
            s.sound.reverb_percent = 0;
        }
        s.validate()?;
        Ok(s)
    }
}

pub(crate) fn confirm(message: impl Into<String>) -> bool {
    rfd::MessageDialog::new()
        .set_title("YarixAmp Desktop")
        .set_description(message)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}

impl App {
    fn edit_marks(&mut self, edit: Edit) -> Result<()> {
        self.view.bookmarks = self
            .profile
            .as_ref()
            .ok_or("Bookmarks require a writable profile")?
            .edit(&self.view.bookmarks, edit)?;
        Ok(())
    }

    pub fn bookmark(&mut self, selection: bool) -> Result<()> {
        let list = &self.view.editor.list;
        let mut items = vec![];
        if !selection && let Some((url, name)) = &self.state.station {
            let bookmark = Bookmark {
                id: Uuid::new_v4().to_string(),
                title: name.clone(),
                url: url.to_string(),
            };
            validate_mark(&bookmark)?;
            items.push(Candidate {
                bookmark,
                display: String::new(),
            });
        } else {
            for (i, row) in list.rows.iter().enumerate() {
                let include = if selection {
                    list.selected[i] != 0
                } else {
                    row.id == self.state.current
                };
                if include {
                    items.push(candidate(row, Uuid::new_v4().to_string())?);
                }
            }
        }
        if items.is_empty() {
            return Err("Choose a track first.".into());
        }
        let old = self.view.bookmarks.len();
        self.edit_marks(Edit::Add(items))?;
        if old == self.view.bookmarks.len() {
            warn("Already bookmarked.");
        }
        Ok(())
    }

    pub fn play_mark(&mut self, index: usize, play: bool) -> Result<()> {
        if self.view.editor.busy {
            return Err("Wait for the current import.".into());
        }
        let b = &self.view.bookmarks[index];
        if !b.url.starts_with("file:") {
            #[cfg(target_os = "macos")]
            {
                self.open_radio(&b.url);
                return Ok(());
            }
            #[cfg(not(target_os = "macos"))]
            return Err("Radio playback is available on macOS.".into());
        }
        let row = bookmark_row(b)?;
        if !row.track.path.is_file() {
            return Err("The bookmarked file is unavailable.".into());
        }
        let list = &self.view.editor.list;
        if play
            && let Some(i) = list.rows.iter().position(|r| {
                r.track.path == row.track.path
                    && r.track.start == row.track.start
                    && r.track.end == row.track.end
            })
        {
            self.send(Command::Select(i));
        } else {
            let i = list.rows.len();
            self.imported(Ok(vec![row]), false);
            if play {
                self.send(Command::Select(i));
            }
        }
        Ok(())
    }

    pub fn rename_mark(&mut self, index: usize, title: String) -> Result<()> {
        let mut b = self.view.bookmarks[index].clone();
        b.title = title;
        self.edit_marks(Edit::Update(b))
    }

    pub fn remove_mark(&mut self, index: usize) -> Result<()> {
        let b = &self.view.bookmarks[index];
        if confirm(format!("Remove bookmark “{}”?", b.title)) {
            self.edit_marks(Edit::Remove([b.id.clone()].into()))?;
        }
        Ok(())
    }

    pub fn import_swift(&mut self, kind: &str) -> Result<()> {
        if self.profile.is_none() || self.view.editor.busy {
            return Err("Import requires an idle, writable desktop profile.".into());
        }
        let file = if kind == "playlist" {
            "playlist.json"
        } else {
            "session.json"
        };
        let mut dialog = rfd::FileDialog::new();
        if cfg!(target_os = "macos")
            && let Some(home) = env::home_dir()
        {
            dialog = dialog.set_directory(home.join("Library/Application Support/YarixAmp"));
        }
        let Some(path) = dialog
            .set_title(format!("Import Swift {kind} from {file}"))
            .add_filter("Swift data", &["json"])
            .pick_file()
        else {
            return Ok(());
        };
        match kind {
            "bookmarks" | "stations" => {
                let marks: Marks = read(&path)?;
                let count = marks.bookmarks.len();
                let add = marks.merge(&self.view.bookmarks, kind == "stations")?;
                let n = add.len();
                if n == 0 {
                    warn("No new supported bookmarks.");
                } else if confirm(format!(
                    "Add {n} bookmarks? {} duplicate or unsupported entries skipped.",
                    count - n
                )) {
                    self.edit_marks(Edit::Add(add))?;
                }
            }
            "playlist" => {
                let items: Vec<Item> = read(&path)?;
                let count = items.len();
                let rows: Vec<_> = items.into_iter().filter_map(|i| i.row().ok()).collect();
                let n = rows.len();
                if n == 0 {
                    warn("No supported local tracks.");
                } else if confirm(format!(
                    "Append {n} tracks to the current playlist? {} unsupported entries skipped. Duplicates are kept.",
                    count - n
                )) {
                    self.imported(Ok(rows), false);
                }
            }
            "settings" => {
                let s: SessionSettings = read(&path)?;
                let next = s.apply(self.settings(&self.state, None)?)?;
                if confirm(format!(
                    "Apply Swift playback, EQ, DSP, video, playlist and display settings? Volume will be {:.0}%.",
                    next.volume * 100.
                )) {
                    self.apply_settings(next, false)?;
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_queue_and_bookmarks_survive_relocation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("source");
        fs::create_dir(&root)?;
        let profile = Profile::open(&root.join("player"), true)?;
        let url = format!(
            "{}#t=3.5,12",
            Url::from_file_path(root.join("Рок #1.flac")).unwrap()
        );
        let id = Uuid::new_v4().to_string();
        let file = dir.path().join("session.json");
        let bytes = serde_json::to_vec(&serde_json::json!({"bookmarksStorage":[
            {"id":id,"title":"Рок","url":url},
            {"id":id,"title":"Duplicate","url":url},
            {"id":id,"title":"Radio","url":"https://example.org/live"}
        ]}))?;
        fs::write(&file, &bytes)?;
        let marks: Marks = read(&file)?;
        let items = profile.edit(&[], Edit::Add(marks.merge(&[], false)?))?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, id);
        let row = bookmark_row(&items[0])?;
        assert_eq!((row.track.start, row.duration), (3.5, 8.5));
        assert_eq!(row.track.title, "Рок");
        assert!(read::<Marks>(&file)?.merge(&items, false)?.is_empty());
        assert_eq!(fs::read(file)?, bytes);
        let mut renamed = items[0].clone();
        renamed.title = "Changed".into();
        profile.edit(&items, Edit::Update(renamed))?;
        drop(profile);
        let moved = dir.path().join("moved");
        fs::rename(root, &moved)?;
        let profile = Profile::open(&moved.join("player"), true)?;
        let items = profile.bookmarks()?;
        assert_eq!(items[0].title, "Changed");
        assert_eq!(
            bookmark_row(&items[0])?.track.path,
            moved.join("Рок #1.flac")
        );
        assert!(profile.edit(&items, Edit::Remove([id].into()))?.is_empty());
        let path = profile.dir.join("bookmarks.json");
        fs::write(&path, "bad")?;
        assert!(profile.edit(&[], Edit::Add(vec![])).is_err());
        assert_eq!(fs::read_to_string(path)?, "bad");
        Ok(())
    }

    #[test]
    fn swift_playlist_and_settings() -> Result<()> {
        let rows: Vec<Item> = serde_json::from_str(
            r#"[{"url":"file:///tmp/a.wav","title":"A","artist":"B","duration":12.5},{"url":"file:///tmp/a.wav","title":"Again"},{"url":"file://server/a.wav","title":"remote"},{"url":"file:///tmp/a.wav#t=2,1","title":"bad"}]"#,
        )?;
        let rows: Vec<_> = rows.into_iter().filter_map(|i| i.row().ok()).collect();
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0].id, rows[1].id);
        assert_eq!(rows[0].duration, 12.5);
        let json = r#"{"volume":0.6,"balance":-0.1,"isEqEnabled":true,"isEqAuto":true,"preampDb":3,"eqBandsDb":[1,2,3,4,5,6,7,8,9,10],"isShuffle":false,"isRepeat":true,"scaleFactor":2,"interfaceScaleStorage":150,"isAlwaysOnTop":true,"timeDisplayMode":"remaining","visualizerMode":1,"crossfadeSecondsStorage":4.5,"isDspEnabled":true,"dspPitchSemitones":-1,"dspPlaybackRate":1.1,"dspReverbMix":20,"isGlobalHotkeysEnabled":true,"videoAutoOpenStorage":false,"videoSubtitleLanguage":"ru","showNumbersInPlaylist":false,"manualPlaylistAdvanceStorage":true}"#;
        let current = || {
            serde_json::from_str::<Settings>(
                r#"{"version":1,"restore_session":true,"resume_position":true,"scale":1,"pinned":false,"remaining":false,"volume":0.5,"balance":0,"shuffle":false,"repeat":false,"eq":false,"gains":[0,0,0,0,0,0,0,0,0,0,0]}"#,
            )
        };
        let s = serde_json::from_str::<SessionSettings>(json)?.apply(current()?)?;
        assert!(s.manual && !s.display.numbers && s.auto_eq && s.remaining && !s.global_shortcuts);
        #[cfg(target_os = "macos")]
        assert!(
            !s.video.open && s.video.aspect && s.video.captions && s.languages.subtitles == "ru"
        );
        assert_eq!(s.scale, 3);
        assert_eq!((s.gains[0], s.gains[10]), (3., 10.));
        assert_eq!((s.sound.crossfade, s.sound.speed_percent), (4.5, 110));
        assert!(
            serde_json::from_str::<SessionSettings>(&json.replace("0.6", "2.0"))?
                .apply(current()?)
                .is_err()
        );
        Ok(())
    }
}

#[test]
fn station_bookmarks_stay_offline() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let profile = Profile::open(&dir.path().join("player"), true)?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let url = format!("http://{}/radio", listener.local_addr()?);
    let marks = || Marks {
        bookmarks: [
            url.clone(),
            url.clone(),
            format!("{url}?token=secret"),
            "https://user:pass@example.org/live".into(),
            "file:///tmp/demo.wav".into(),
        ]
        .into_iter()
        .map(|url| Bookmark {
            id: Uuid::new_v4().to_string(),
            title: "FM".into(),
            url,
        })
        .collect(),
    };
    let add = marks().merge(&[], true)?;
    assert_eq!(add.len(), 1);
    let saved = profile.edit(&[], Edit::Add(add))?;
    assert_eq!(saved, profile.bookmarks()?);
    assert_eq!(saved[0].url, url);
    assert!(marks().merge(&saved, true)?.is_empty());
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    Ok(())
}
