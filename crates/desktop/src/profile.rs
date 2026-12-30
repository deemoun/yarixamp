mod bookmarks;
#[cfg(any(target_os = "linux", all(test, unix)))]
pub(crate) mod launcher;
mod paths;
use crate::{App, Command, INTERFACE_SCALES, SCALES, State, audio, is_skin, list::Row};
pub(crate) use bookmarks::confirm;
pub(crate) use bookmarks::public_station;
#[cfg(target_os = "linux")]
pub(crate) use paths::appimage_exe;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};
use yarixamp_core::playback::local_path;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct VideoOptions {
    pub aspect: bool,
    pub open: bool,
    pub resize: bool,
    pub close: bool,
    pub exit_full: bool,
    pub awake: bool,
    pub stop: bool,
    pub captions: bool,
}
impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            aspect: true,
            open: true,
            resize: true,
            close: true,
            exit_full: false,
            awake: true,
            stop: true,
            captions: false,
        }
    }
}
#[cfg(target_os = "macos")]
impl VideoOptions {
    pub fn flag(&mut self, i: usize) -> &mut bool {
        match i {
            0 => &mut self.aspect,
            1 => &mut self.open,
            2 => &mut self.resize,
            3 => &mut self.close,
            4 => &mut self.exit_full,
            5 => &mut self.awake,
            6 => &mut self.stop,
            _ => &mut self.captions,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayOptions {
    pub interface_scale: u16,
    pub modern_theme: usize,
    pub eq_linked: bool,
    pub single_click: bool,
    pub snap_distance: u8,
    pub clutter: bool,
    pub tips: bool,
    pub marquee: bool,
    pub zero: bool,
    pub extensions: bool,
    pub font: u8,
    pub font_size: u8,
    pub playlist_font: usize,
    pub playlist_size: usize,
    pub menu_bar: bool,
    pub hide_dock: bool,
    pub random_skin: bool,
    pub sort: bool,
    pub relative: bool,
    pub numbers: bool,
    pub peaks: bool,
    pub dim: bool,
    pub cursors: bool,
    pub snap: bool,
    pub reverse_scroll: bool,
    pub reverse_volume: bool,
    pub underscores: bool,
    pub spaces: bool,
}
impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            interface_scale: 110,
            modern_theme: 0,
            eq_linked: true,
            single_click: true,
            snap_distance: 10,
            clutter: true,
            tips: true,
            marquee: true,
            zero: true,
            extensions: false,
            font: 1,
            font_size: 13,
            playlist_font: 0,
            playlist_size: 15,
            menu_bar: false,
            hide_dock: false,
            random_skin: false,
            sort: false,
            relative: false,
            numbers: true,
            peaks: true,
            dim: true,
            cursors: true,
            snap: true,
            reverse_scroll: false,
            reverse_volume: false,
            underscores: false,
            spaces: false,
        }
    }
}
impl DisplayOptions {
    // Keep the existing macOS font IDs in saved profiles.
    pub const TITLE_IDS: [u8; 5] = [1, 4, 2, 3, 5];
    pub fn title_face(&self) -> usize {
        Self::TITLE_IDS
            .iter()
            .position(|&id| id == self.font)
            .unwrap_or(0)
    }
    pub fn flag(&mut self, i: usize) -> &mut bool {
        match i {
            0 => &mut self.numbers,
            1 => &mut self.peaks,
            2 => &mut self.dim,
            3 => &mut self.cursors,
            4 => &mut self.snap,
            5 => &mut self.reverse_scroll,
            6 => &mut self.underscores,
            7 => &mut self.spaces,
            8 => &mut self.sort,
            9 => &mut self.relative,
            _ => &mut self.reverse_volume,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Languages {
    pub audio: String,
    pub subtitles: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default)]
    pub languages: Languages,
    #[serde(default)]
    video: VideoOptions,
    #[serde(default)]
    display: DisplayOptions,
    #[serde(default)]
    library: crate::library::Options,
    #[serde(default)]
    pub manual: bool,
    version: u32,
    restore_session: bool,
    resume_position: bool,
    scale: f64,
    pinned: bool,
    #[serde(default)]
    global_shortcuts: bool,
    #[serde(default)]
    play_inserted_cds: bool,
    remaining: bool,
    skin: Option<PathBuf>,
    pub volume: f32,
    pub balance: f32,
    pub shuffle: bool,
    pub repeat: bool,
    #[serde(default)]
    pub repeat_one: bool,
    pub eq: bool,
    #[serde(default)]
    pub auto_eq: bool,
    pub gains: [f32; 11],
    #[serde(default)]
    pub sound: crate::audio::Sound,
    output: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Session {
    #[serde(default)]
    podcasts: Vec<([u8; 32], f64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    listened: Vec<[u8; 32]>,
    version: u32,
    visible: [bool; 3],
    shade: [bool; 3],
    origins: [Option<(i32, i32)>; 3],
    extra: (usize, usize),
    rows: Vec<Row>,
    current: usize,
    position: f64,
    order: Vec<usize>,
}

pub struct Profile {
    pub dir: PathBuf,
    portable: bool,
    _lock: fs::File,
}

#[cfg(unix)]
impl Drop for Profile {
    fn drop(&mut self) {
        // A concurrent fork can keep a duplicate descriptor alive until exec.
        if let Err(error) = self._lock.unlock() {
            eprintln!("Could not unlock the player profile: {error}");
        }
    }
}

pub fn resolve(path: &Path, base: Option<&Path>) -> Result<PathBuf> {
    let local = local_path(path.to_str().ok_or("Invalid profile path")?)?;
    if local.is_absolute() {
        return Ok(local);
    }
    if local
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err("Unsafe relative path".into());
    }
    Ok(base.ok_or("Expected absolute path")?.join(local))
}

pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing directory")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

impl Profile {
    pub(crate) fn open(exe: &Path, portable: bool) -> Result<Self> {
        let (dir, portable) = Self::location(exe, portable)?;
        Self::lock(dir, portable)
    }

    pub(crate) fn location(exe: &Path, portable: bool) -> Result<(PathBuf, bool)> {
        let mut base = exe.parent().ok_or("Missing application directory")?;
        if cfg!(target_os = "macos") && base.ends_with("Contents/MacOS") {
            base = exe.ancestors().nth(4).ok_or("Missing bundle directory")?;
        }
        let portable = portable || base.join("YarixAmp.portable").try_exists()?;
        let dir = if portable {
            base.join("YarixAmp Desktop Data")
        } else {
            paths::normal_dir()
                .filter(|p| p.is_absolute())
                .ok_or("Missing profile directory")?
        };
        Ok((dir, portable))
    }

    fn lock(dir: PathBuf, portable: bool) -> Result<Self> {
        fs::create_dir_all(&dir)?;
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("profile.lock"))?;
        lock.try_lock()
            .map_err(|e| format!("Cannot lock {}: {e}", dir.display()))?;
        Ok(Self {
            dir,
            portable,
            _lock: lock,
        })
    }
    pub fn base(&self) -> Option<&Path> {
        if self.portable {
            self.dir.parent()
        } else {
            None
        }
    }
    // Preserve unreadable data before allowing a clean exit to replace it.
    fn recover<T>(&self, name: &str, load: impl FnOnce(&Path) -> Result<T>) -> Result<Option<T>> {
        let path = self.dir.join(name);
        if !path.try_exists()? {
            return Ok(None);
        }
        match load(&path) {
            Ok(value) => Ok(Some(value)),
            Err(e) => {
                let backup = self
                    .dir
                    .join(format!("{name}.{}.bak", uuid::Uuid::new_v4()));
                if !path.symlink_metadata()?.is_file() {
                    return Err(e);
                }
                let mut copy = tempfile::NamedTempFile::new_in(&self.dir)?;
                std::io::copy(&mut fs::File::open(&path)?, &mut copy)?;
                copy.as_file().sync_all()?;
                copy.persist_noclobber(&backup)?;
                eprintln!(
                    "Could not restore {name}: {e}. Preserved at {}",
                    backup.display()
                );
                Ok(None)
            }
        }
    }

    fn load_session(&self) -> Result<Session> {
        let mut s: Session = serde_json::from_slice(&fs::read(self.dir.join("session.json"))?)?;
        if s.version != 1
            || s.podcasts.len() > 64
            || s.listened.len() > 4096
            || s.podcasts
                .iter()
                .any(|(_, pos)| !(0.0..=u32::MAX as f64).contains(pos))
            || !s.visible[0]
            || !crate::view::valid_playlist_extra(s.extra)
            || s.origins
                .iter()
                .flatten()
                .any(|(x, y)| x.unsigned_abs().max(y.unsigned_abs()) > 1_000_000)
            || s.current >= s.rows.len().max(1)
            || !(0.0..=u32::MAX as f64).contains(&s.position)
        {
            return Err("Invalid desktop session".into());
        }
        for row in &mut s.rows {
            let t = &mut row.track;
            if (row.song.is_some() && (t.start != 0. || t.end.is_some()))
                || row.duration < 0.
                || t.start < 0.
                || t.end.is_some_and(|end| end <= t.start)
            {
                return Err("Invalid track range".into());
            }
            t.path = resolve(&t.path, self.base())?;
        }
        Ok(s)
    }
}

pub fn stored(path: &Path, base: Option<&Path>) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    if let Some(relative) = base.and_then(|b| path.strip_prefix(b).ok())
        && resolve(relative, base).is_ok_and(|p| p == path)
    {
        return Ok(relative.to_owned());
    }
    resolve(&path, None)
}

impl Settings {
    fn read(path: &Path, base: Option<&Path>) -> Result<Self> {
        let mut s: Self = toml::from_str(&fs::read_to_string(path)?)?;
        s.validate()?;
        // Earlier builds wrote the fixed bitmap default to every profile.
        if s.display.font == 0 {
            s.display.font = 1;
            if s.display.font_size == 9 {
                s.display.font_size = 13;
            }
        }
        if s.skin.as_deref() == Some(Path::new(crate::AFTERGLOW)) {
            s.skin = None;
        }
        if let Some(skin) = &mut s.skin {
            *skin = resolve(skin, base)?;
            if !is_skin(skin) {
                return Err("Expected a WSZ, MSZ or WAL skin".into());
            }
        }
        Ok(s)
    }
    fn validate(&self) -> Result<()> {
        let s = self;
        if s.version != 1
            || [&s.languages.audio, &s.languages.subtitles]
                .iter()
                .any(|tag| {
                    tag.len() > 63
                        || !tag
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                })
            || !SCALES.contains(&s.scale)
            || !INTERFACE_SCALES.contains(&s.display.interface_scale)
            || !(0.0..=1.).contains(&s.volume)
            || !(-1.0..=1.).contains(&s.balance)
            || !s.library.valid()
            || s.display.modern_theme >= 8
            || !(1..=32).contains(&s.display.snap_distance)
            || !(8..=14).contains(&s.display.font_size)
            || s.display.font > 5
            || s.display.playlist_font >= crate::controls::LIST_FONTS.len()
            || !(11..=18).contains(&s.display.playlist_size)
            || !s.sound.valid()
            || s.output
                .as_ref()
                .is_some_and(|id| id.is_empty() || id.len() > 4096 || id.contains(char::is_control))
            || s.gains.iter().any(|g| !(-12.0..=12.).contains(g))
        {
            return Err("Unsupported settings version or value".into());
        }
        Ok(())
    }
}

pub fn warn(error: impl std::fmt::Display) {
    rfd::MessageDialog::new()
        .set_title("YarixAmp")
        .set_description(error.to_string())
        .show();
}

impl App {
    fn settings(&self, state: &State, base: Option<&Path>) -> Result<Settings> {
        Ok(Settings {
            video: self.view.video,
            languages: self.view.languages.clone(),
            display: DisplayOptions {
                random_skin: false,
                menu_bar: false,
                hide_dock: false,
                ..self.view.display
            },
            library: crate::library::Options {
                rescan: false,
                ..self.setup.library.clone()
            },
            manual: state.manual,
            version: 1,
            restore_session: self.view.restore_session,
            resume_position: self.view.resume_position,
            scale: self.scale,
            pinned: self.view.pinned,
            global_shortcuts: false,
            play_inserted_cds: false,
            remaining: self.view.remaining,
            skin: self
                .canvas
                .selection()
                .map(|p| stored(p, base))
                .transpose()?,
            volume: state.volume,
            balance: state.balance,
            shuffle: state.shuffle,
            repeat: state.repeat,
            repeat_one: state.repeat_one,
            eq: state.eq,
            auto_eq: state.auto_eq,
            gains: state.gains,
            sound: audio::Sound {
                speed_percent: state.general_speed.unwrap_or(state.sound.speed_percent),
                ..state.sound
            },
            output: None,
        })
    }

    fn apply_settings(&mut self, mut s: Settings, startup: bool) -> Result<()> {
        if !startup {
            s.sound.output_mode = self.state.sound.output_mode;
            if s.sound.output_mode == yarixamp_core::playback::OutputMode::BitPerfect {
                s.volume = self.state.volume;
            }
        }
        if startup {
            self.view.global_shortcuts = s.global_shortcuts;
            #[cfg(target_os = "macos")]
            {
                self.writer.autoplay = s.play_inserted_cds;
            }
            if !self.canvas.select(s.skin.as_deref()) {
                eprintln!("Saved skin unavailable, using Afterglow");
            }
        } else if self.canvas.selection() != s.skin.as_deref() {
            self.change_skin(s.skin.as_deref());
            if self.canvas.selection() != s.skin.as_deref() {
                return Err("Settings import canceled".into());
            }
        }
        self.view.languages = s.languages.clone();
        self.view.video = s.video;
        #[cfg(target_os = "macos")]
        {
            if !startup {
                self.refresh_movie_options(7);
            }
        }
        let mut display = s.display;
        if !startup {
            display.random_skin = self.view.display.random_skin;
            display.menu_bar = self.view.display.menu_bar;
            display.hide_dock = self.view.display.hide_dock;
        }
        self.view.display = display;
        let rescan = if startup {
            s.library.rescan
        } else {
            self.setup.library.rescan
        };
        self.library.column_mode = s.library.resize;
        self.library.apply_text(&s.library);
        self.setup.library = crate::library::Options {
            rescan,
            ..s.library.clone()
        };
        self.reset_cursors();
        self.view.restore_session = s.restore_session;
        self.view.resume_position = s.resume_position;
        self.view.remaining = s.remaining;
        if self.view.pinned != s.pinned {
            self.pin();
        }
        self.scale = s.scale;
        self.scale_panels();
        if startup && s.output.is_some() {
            self.send(Command::Output(s.output.clone()));
        }
        self.send(Command::Configure(Box::new(s)));
        if !startup {
            self.resize();
        }
        Ok(())
    }

    pub fn restore(&mut self, exe: &Path, portable: bool) -> Result<()> {
        let profile = Profile::open(exe, portable)?;
        use yarixamp_core::audio::presets;
        match presets::users(&profile.dir.join(presets::USER_FILE)) {
            Ok(list) => self.set_presets(list),
            Err(e) => warn(format!("Cannot load equalizer presets: {e}")),
        }
        if let Some(settings) =
            profile.recover("settings.toml", |path| Settings::read(path, profile.base()))?
        {
            self.apply_settings(settings, true)?;
        }
        if let Some(speeds) = profile.recover("podcast-speeds.json", |path| {
            if fs::metadata(path)?.len() > 1 << 20 {
                return Err("Podcast speed file too large".into());
            }
            let rates: audio::PodcastSpeeds = serde_json::from_slice(&fs::read(path)?)?;
            if rates.len() > 4096 || rates.iter().any(|(_, rate)| !(50..=300).contains(rate)) {
                return Err("Invalid podcast speeds".into());
            }
            Ok(rates)
        })? {
            self.send(Command::PodcastSpeeds(speeds));
        }
        self.send(Command::PodcastFolder(profile.dir.join("Podcasts")));
        if self.view.restore_session
            && let Some(s) = profile.recover("session.json", |_| profile.load_session())?
        {
            self.send(Command::PodcastPositions(
                if self.view.resume_position {
                    s.podcasts
                } else {
                    vec![]
                },
                s.listened,
            ));
            self.origins = s.origins;
            self.view.visible = s.visible;
            self.view.shade = s.shade;
            self.view.extra = s.extra;
            if !s.rows.is_empty() {
                let list = &mut self.view.editor.list;
                list.insert(s.rows.into_iter().map(Arc::new).collect(), true);
                list.select(s.current, false, false);
                let position = if self.view.resume_position {
                    s.position
                } else {
                    0.
                };
                self.send(Command::Restore(
                    self.view.editor.list.rows.clone(),
                    s.current,
                    position,
                    s.order,
                ));
            }
        }
        if let Some(geometry) = profile.recover("windows.json", crate::windows::Geometry::read)? {
            self.view.extra = geometry.extra;
            self.view.shade = geometry.shade;
            self.geometry = geometry;
        }
        #[cfg(target_os = "macos")]
        crate::macos::load_frames(&self.geometry);
        // Bookmark validation needs the installed decoders' file extensions.
        #[cfg(target_os = "macos")]
        if !self.smoke {
            match crate::plugins::Manager::open(&profile.dir, &self.state) {
                Ok(m) => self.plugins = m,
                Err(e) => warn(format!("Plug-ins unavailable. {e}")),
            }
        }
        match profile.bookmarks() {
            Ok(items) => self.view.bookmarks = items,
            Err(e) => warn(format!("Cannot read bookmarks: {e}")),
        }
        if let Err(e) = self
            .library
            .load_layout(&profile, self.setup.library.remember)
        {
            warn(e)
        }
        self.profile = Some(profile);
        Ok(())
    }

    pub fn save_profile(&self) -> Result<()> {
        // The audio worker also releases any movie conversion on shutdown.
        let (tx, rx) = mpsc::channel();
        self.send(Command::Snapshot(tx));
        let snapshot = rx.recv_timeout(Duration::from_secs(2));
        let Some(profile) = &self.profile else {
            return Ok(());
        };
        let state = snapshot.as_ref().map_or(&self.state, |(state, _)| state);
        if self.smoke {
            println!(
                "Snapshot {:?} at {:.3} s, error {:?}",
                state.status, state.position, state.error
            );
        }
        let base = profile.base();
        let mut settings = self.settings(state, base)?;
        settings.display = self.view.display;
        settings.output = state.output.clone();
        settings.library.rescan = self.setup.library.rescan;
        if let Err(e) = self.library.save_layout(profile, settings.library.remember) {
            warn(e)
        }
        settings.global_shortcuts = self.view.global_shortcuts;
        #[cfg(target_os = "macos")]
        {
            settings.play_inserted_cds = self.writer.autoplay;
        }
        write(
            &profile.dir.join("settings.toml"),
            toml::to_string_pretty(&settings)?.as_bytes(),
        )?;
        if let Err(error) = write(
            &profile.dir.join("windows.json"),
            &serde_json::to_vec(&self.geometry)?,
        ) {
            warn(format!("Could not save window layout: {error}"));
        }
        if !state.podcast_speeds.is_empty() {
            write(
                &profile.dir.join("podcast-speeds.json"),
                &serde_json::to_vec(state.podcast_speeds.as_ref())?,
            )?;
        }
        let session = profile.dir.join("session.json");
        if settings.restore_session {
            let (_, order) = snapshot
                .as_ref()
                .map_err(|e| format!("Settings saved, previous session retained: {e}"))?;
            let list = &self.view.editor.list;
            let mut rows = Vec::with_capacity(list.rows.len());
            for row in list.rows.iter().filter(|r| r.local()) {
                let mut row = (**row).clone();
                row.track.path = stored(&row.track.path, base)?;
                rows.push(row);
            }
            let current = rows.iter().position(|r| r.id == state.current);
            let order = if rows.len() == list.rows.len() {
                order.clone()
            } else {
                vec![]
            };
            let s = Session {
                listened: state.listened.as_ref().clone(),
                podcasts: if settings.resume_position {
                    state.podcasts.as_ref().clone()
                } else {
                    vec![]
                },
                version: 1,
                visible: self.view.visible,
                shade: self.view.shade,
                origins: self.frames().map(|f| f.map(|r| (r.x, r.y))),
                extra: self.view.extra,
                current: current.unwrap_or(0),
                position: if current.is_some() && settings.resume_position {
                    state.position
                } else {
                    0.
                },
                rows,
                order,
            };
            write(&session, &serde_json::to_vec(&s)?)?;
        } else if session.try_exists()? {
            fs::remove_file(session)?;
        }
        Ok(())
    }

    pub fn verify_saved(&self, exe: &Path) -> Result<()> {
        let profile = Profile::open(exe, true)?;
        let settings = Settings::read(&profile.dir.join("settings.toml"), profile.base())?;
        let session = profile.load_session()?;
        if std::env::var_os("YARIXAMP_TEST_RECOVERY").is_some() {
            assert_eq!(
                fs::read_dir(&profile.dir)?
                    .flatten()
                    .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
                    .count(),
                2
            );
            assert!(settings.display.reverse_volume);
            println!("Profile recovery passed");
        } else if std::env::var_os("YARIXAMP_TEST_UPGRADE").is_some() {
            assert!(settings.skin.is_none());
            assert_eq!(settings.scale, 2.);
            assert_eq!(settings.volume, 0.25);
            assert!(settings.remaining && settings.resume_position);
            println!("Profile upgrade passed");
        }
        #[cfg(target_os = "macos")]
        assert!(settings.repeat, "The Playback menu action was lost");
        assert_eq!(settings.skin.as_deref(), self.canvas.selection());
        assert_eq!(settings.scale, self.scale);
        assert_eq!(session.visible, self.view.visible);
        assert_eq!(session.rows.len(), self.view.editor.list.rows.len());
        if self.check_audio {
            assert!(session.position > 0.);
            assert_eq!(profile.bookmarks()?, self.view.bookmarks);
        }
        Ok(())
    }

    pub fn preference(&mut self, key: &str) -> Result<()> {
        let dialog = || rfd::FileDialog::new().add_filter("YarixAmp settings", &["toml"]);
        match key {
            "s" => self.view.restore_session ^= true,
            "r" => self.view.resume_position ^= true,
            "i" => {
                if let Some(path) = dialog().pick_file() {
                    let s = Settings::read(&path, path.parent())?;
                    self.apply_settings(s, false)?;
                }
            }
            "e" => {
                if let Some(path) = dialog().set_file_name("YarixAmp.toml").save_file() {
                    if !path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
                    {
                        return Err("Choose a .toml file".into());
                    }
                    write(
                        &path,
                        toml::to_string_pretty(&self.settings(&self.state, None)?)?.as_bytes(),
                    )?;
                }
            }
            _ => self.view.menu = None,
        }
        self.redraw();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_install_upgrade_and_removal_keep_user_files() -> Result<()> {
        let root = tempfile::tempdir()?;
        let exe = root.path().join(if cfg!(target_os = "macos") {
            "YarixAmp.app/Contents/MacOS/YarixAmp"
        } else if cfg!(windows) {
            "yarixamp-desktop.exe"
        } else {
            "YarixAmp.AppImage"
        });
        let uninstall = || {
            if cfg!(target_os = "macos") {
                fs::remove_dir_all(root.path().join("YarixAmp.app"))
            } else {
                fs::remove_file(&exe)
            }
        };
        fs::write(root.path().join("YarixAmp.portable"), "")?;
        let install = || -> Result<Profile> {
            fs::create_dir_all(exe.parent().unwrap())?;
            fs::write(&exe, b"test executable")?;
            Profile::open(&exe, false)
        };
        let first = install()?;
        let settings = first.dir.join("settings.toml");
        assert!(!settings.exists());
        assert_eq!(first.base(), Some(root.path()));
        write(&settings, include_bytes!("../tests/settings-v1.toml"))?;
        write(
            &first.dir.join("session.json"),
            include_bytes!("../tests/session-1.0.3.json"),
        )?;
        let media = root.path().join("Song.flac");
        fs::write(&media, b"original")?;
        drop(first);
        uninstall()?;
        let upgraded = install()?;
        let session = upgraded.load_session()?;
        assert_eq!(session.order, [2, 0, 1]);
        assert_eq!((session.current, session.position), (2, 2.1226875));
        assert_eq!(session.rows.len(), 3);
        assert_eq!(session.rows[0].track.path, root.path().join("Тест.flac"));
        assert_eq!(session.rows[1].track.path, root.path().join("album.m4a"));
        assert_eq!(session.rows[2].track.path, session.rows[0].track.path);
        let saved = Settings::read(&settings, upgraded.base())?;
        assert!(saved.skin.is_none());
        assert_eq!(saved.sound, crate::audio::Sound::default());
        write(&settings, toml::to_string(&saved)?.as_bytes())?;
        drop(upgraded);
        uninstall()?;
        assert_eq!(Settings::read(&settings, Some(root.path()))?.volume, 0.25);
        assert_eq!(fs::read(media)?, b"original");
        Ok(())
    }

    #[test]
    fn broken_session_keeps_profile_writable_and_preserves_original() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let exe = temp.path().join("player");
        let profile = Profile::open(&exe, true)?;
        let path = profile.dir.join("session.json");
        write(&path, b"broken")?;
        assert!(
            profile
                .recover("session.json", |_| profile.load_session())?
                .is_none()
        );
        write(&path, b"new")?;
        let backup = fs::read_dir(&profile.dir)?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "bak"))
            .unwrap();
        assert_eq!(fs::read(backup)?, b"broken");
        assert!(Profile::open(&exe, true).is_err());
        drop(profile);
        assert!(Profile::open(&exe, true).is_ok());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn profile_releases_lock_with_a_duplicate_descriptor() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let exe = dir.path().join("player");
        let profile = Profile::open(&exe, true)?;
        let duplicate = profile._lock.try_clone()?;
        assert!(Profile::open(&exe, true).is_err());
        drop(profile);
        let reopened = Profile::open(&exe, true)?;
        drop(duplicate);
        assert!(Profile::open(&exe, true).is_err());
        drop(reopened);
        Ok(())
    }

    #[test]
    fn portable_folder_can_move_and_preserves_segments() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("portable");
        fs::create_dir(&root)?;
        fs::write(root.join("YarixAmp.portable"), "")?;
        let exe = Path::new("player");
        let profile = Profile::open(&root.join(exe), false)?;
        assert_eq!(profile.base(), Some(root.as_path()));
        assert!(Profile::open(&root.join(exe), true).is_err());
        let path = stored(&root.join("Music/Трек.flac"), profile.base())?;
        assert!(path.is_relative());
        let mut row = (*crate::list::load(vec!["missing.flac".into()])?[0]).clone();
        row.track.path = path;
        row.track.start = 5.;
        row.track.end = Some(12.);
        row.duration = 7.;
        let mut session = Session {
            podcasts: vec![([17; 32], 42.5)],
            listened: vec![[18; 32]],
            version: 1,
            visible: [true, false, true],
            shade: [false, false, true],
            origins: [Some((-500, 40)), None, None],
            extra: (835, 817),
            rows: vec![
                Row {
                    song: std::num::NonZeroU16::new(2),
                    track: yarixamp_core::playback::Track {
                        path: "Music/Demo.nsf".into(),
                        start: 0.,
                        end: None,
                        ..row.track.clone()
                    },
                    ..row.clone()
                },
                row,
            ],
            current: 1,
            position: 3.,
            order: vec![1, 0],
        };
        write(
            &profile.dir.join("session.json"),
            &serde_json::to_vec(&session)?,
        )?;
        drop(profile);
        let moved = temp.path().join("moved");
        fs::rename(root, &moved)?;
        let profile = Profile::open(&moved.join(exe), false)?;
        let restored = profile.load_session()?;
        assert_eq!(restored.podcasts, session.podcasts);
        assert_eq!(restored.listened, session.listened);
        assert_eq!(restored.extra, session.extra);
        assert_eq!(restored.current, 1);
        assert_eq!(restored.position, 3.);
        assert_ne!(restored.rows[0].id, restored.rows[1].id);
        assert_eq!(restored.rows[1].track.path, moved.join("Music/Трек.flac"));
        assert_eq!(restored.rows[1].track.end, Some(12.));
        assert_eq!(restored.rows[0].song.unwrap().get(), 2);
        assert!(
            restored.rows[0]
                .location()?
                .ends_with("/Music/Demo.nsf#track=2")
        );
        session.extra.0 = usize::MAX;
        write(
            &profile.dir.join("session.json"),
            &serde_json::to_vec(&session)?,
        )?;
        assert!(profile.load_session().is_err());
        Ok(())
    }

    #[test]
    fn validate_settings_before_applying() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings.toml");
        let mut settings = Settings {
            video: Default::default(),
            languages: Default::default(),
            display: Default::default(),
            library: Default::default(),
            manual: false,
            version: 1,
            restore_session: true,
            resume_position: false,
            scale: 3.,
            pinned: true,
            global_shortcuts: false,
            play_inserted_cds: false,
            remaining: true,
            skin: Some("custom.wsz".into()),
            volume: 0.5,
            balance: -0.25,
            shuffle: true,
            repeat: false,
            repeat_one: false,
            eq: true,
            auto_eq: true,
            gains: [1.; 11],
            sound: Default::default(),
            output: None,
        };
        let save = |s: &Settings| write(&path, toml::to_string_pretty(s).unwrap().as_bytes());
        save(&settings)?;
        let read = || Settings::read(&path, path.parent());
        assert_eq!(read()?.skin, Some(dir.path().join("custom.wsz")));
        assert!(read()?.auto_eq);
        let old: DisplayOptions = toml::from_str("font_size = 10")?;
        assert_eq!((old.playlist_font, old.playlist_size), (0, 15));
        settings.display.font = 0;
        settings.display.font_size = 9;
        save(&settings)?;
        let upgraded = read()?.display;
        assert_eq!((upgraded.font, upgraded.font_size), (1, 13));
        settings.display.font_size = 11;
        save(&settings)?;
        assert_eq!(read()?.display.font_size, 11);
        settings.library.text.size = 21;
        assert!(settings.validate().is_err());
        settings.library.text.size = 20;
        settings.library.text.font = 3;
        settings.display.font = 4;
        settings.display.font_size = 15;
        assert!(settings.validate().is_err());
        settings.display.font_size = 14;
        settings.display.playlist_size = 19;
        assert!(settings.validate().is_err());
        settings.display.playlist_size = 18;
        settings.display.playlist_font = 4;
        assert!(settings.validate().is_err());
        settings.display.playlist_font = 2;
        save(&settings)?;
        let saved = read()?;
        assert_eq!((saved.library.text.font, saved.library.text.size), (3, 20));
        let display = saved.display;
        assert_eq!((display.title_face(), display.font_size), (1, 14));
        assert_eq!((display.playlist_font, display.playlist_size), (2, 18));
        fs::write(
            &path,
            fs::read_to_string(&path)?.replace("scale = 3.0", "scale = 3"),
        )?;
        assert_eq!(read()?.scale, 3.);
        settings.scale = 1.3;
        assert!(settings.validate().is_err());
        for scale in SCALES {
            settings.scale = scale;
            save(&settings)?;
            assert_eq!(read()?.scale, scale);
        }
        settings.skin = Some(crate::AFTERGLOW.into());
        save(&settings)?;
        assert!(read()?.skin.is_none());
        settings.skin = None;
        save(&settings)?;
        assert_eq!(read()?.skin, None);
        let legacy = fs::read_to_string(&path)?.replace("auto_eq = true", "");
        fs::write(&path, legacy.split("[sound]").next().unwrap())?;
        assert!(!read()?.auto_eq);
        assert_eq!(read()?.sound, crate::audio::Sound::default());
        assert_eq!(settings.display.interface_scale, 110);
        settings.display.interface_scale = 111;
        assert!(settings.validate().is_err());
        settings.display.interface_scale = 125;
        settings.display.snap_distance = 0;
        assert!(settings.validate().is_err());
        settings.display.snap_distance = 19;
        settings.library.resize = 3;
        assert!(settings.validate().is_err());
        settings.library.resize = 2;
        settings.library.station_limit = Some(10001);
        assert!(settings.validate().is_err());
        settings.library.station_limit = Some(750);
        settings.library.remember = true;
        settings.library.languages = "English, Russian".into();
        save(&settings)?;
        let restored = read()?;
        assert_eq!(restored.display.snap_distance, 19);
        assert_eq!(restored.display.interface_scale, 125);
        assert_eq!(restored.library.limit(), 750);
        assert!(restored.library.remember);
        assert!(!restored.library.rescan);
        settings.languages.audio = "en-GB".into();
        settings.languages.subtitles = "rus".into();
        save(&settings)?;
        assert_eq!(read()?.languages.audio, "en-GB");
        assert_eq!(read()?.languages.subtitles, "rus");
        settings.languages.audio = "invalid tag".into();
        save(&settings)?;
        assert!(read().is_err());
        settings.languages.audio.clear();
        settings.sound.output_mode = yarixamp_core::playback::OutputMode::BitPerfect;
        settings.sound.crossfade = 4.5;
        settings.sound.lfe_percent = 25;
        settings.sound.silence_db = Some(-39.5);
        settings.output = Some("local-device".into());
        save(&settings)?;
        assert_eq!(read()?.sound, settings.sound);
        assert_eq!(read()?.output, settings.output);
        settings.sound.crossfade = f64::NAN;
        save(&settings)?;
        assert!(read().is_err());
        settings.sound.crossfade = 0.;
        for bad in ["https://example.invalid/a.wsz", "//host/a.wsz", "../a.wsz"] {
            settings.skin = Some(bad.into());
            save(&settings)?;
            assert!(read().is_err());
        }
        settings.skin = None;
        settings.volume = f32::NAN;
        save(&settings)?;
        assert!(read().is_err());
        settings.volume = 1.;
        settings.version = 2;
        save(&settings)?;
        assert!(read().is_err());
        Ok(())
    }
}
