//! Desktop profiles never share storage with the Swift client.
mod swift;
use crate::{App, Command, State, is_skin, list::Row};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::Write,
    path::{Component, Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};
#[cfg(target_os = "macos")]
pub(crate) use swift::confirm;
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
    pub sort: bool,
    pub relative: bool,
    pub numbers: bool,
    pub peaks: bool,
    pub dim: bool,
    pub cursors: bool,
    pub snap: bool,
    pub reverse_scroll: bool,
    pub underscores: bool,
    pub spaces: bool,
}
impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            sort: false,
            relative: false,
            numbers: true,
            peaks: true,
            dim: true,
            cursors: true,
            snap: true,
            reverse_scroll: false,
            underscores: false,
            spaces: false,
        }
    }
}
impl DisplayOptions {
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
            _ => &mut self.relative,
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
    pub manual: bool,
    version: u32,
    restore_session: bool,
    resume_position: bool,
    scale: usize,
    pinned: bool,
    #[serde(default)]
    global_shortcuts: bool,
    remaining: bool,
    skin: Option<PathBuf>,
    pub volume: f32,
    pub balance: f32,
    pub shuffle: bool,
    pub repeat: bool,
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

fn normal_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return Some(env::home_dir()?.join("Library/Application Support/YarixAmp Desktop"));
    #[cfg(windows)]
    return Some(PathBuf::from(env::var_os("APPDATA")?).join("YarixAmp Desktop"));
    #[cfg(target_os = "linux")]
    return Some(
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::home_dir().map(|p| p.join(".config")))?
            .join("yarixamp-desktop"),
    );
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
    fn open(exe: &Path, portable: bool) -> Result<Self> {
        let mut base = exe.parent().ok_or("Missing application directory")?;
        if base.ends_with("Contents/MacOS") {
            base = exe.ancestors().nth(4).ok_or("Missing bundle directory")?;
        }
        let portable = portable || base.join("YarixAmp.portable").try_exists()?;
        let dir = if portable {
            base.join("YarixAmp Desktop Data")
        } else {
            normal_dir()
                .filter(|p| p.is_absolute())
                .ok_or("Missing profile directory")?
        };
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
    fn load_session(&self) -> Result<Session> {
        let mut s: Session = serde_json::from_slice(&fs::read(self.dir.join("session.json"))?)?;
        let (w, h) = s.extra;
        if s.version != 1
            || !s.visible[0]
            || w > 500
            || h > 580
            || !w.is_multiple_of(25)
            || !h.is_multiple_of(29)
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
            if row.duration < 0. || t.start < 0. || t.end.is_some_and(|end| end <= t.start) {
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
        if let Some(skin) = &mut s.skin {
            *skin = resolve(skin, base)?;
            if !is_skin(skin) {
                return Err("Expected a WSZ or MSZ skin".into());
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
            || !(1..=4).contains(&s.scale)
            || !(0.0..=1.).contains(&s.volume)
            || !(-1.0..=1.).contains(&s.balance)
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
        .set_title("YarixAmp Desktop")
        .set_description(error.to_string())
        .show();
}

impl App {
    fn settings(&self, state: &State, base: Option<&Path>) -> Result<Settings> {
        Ok(Settings {
            video: self.view.video,
            languages: self.view.languages.clone(),
            display: self.view.display,
            manual: state.manual,
            version: 1,
            restore_session: self.view.restore_session,
            resume_position: self.view.resume_position,
            scale: self.scale,
            pinned: self.view.pinned,
            global_shortcuts: false,
            remaining: self.view.remaining,
            skin: self
                .skin_path
                .as_deref()
                .map(|p| stored(p, base))
                .transpose()?,
            volume: state.volume,
            balance: state.balance,
            shuffle: state.shuffle,
            repeat: state.repeat,
            eq: state.eq,
            auto_eq: state.auto_eq,
            gains: state.gains,
            sound: state.sound,
            output: None,
        })
    }

    fn apply_settings(&mut self, s: Settings, startup: bool) -> Result<()> {
        if startup {
            self.view.global_shortcuts = s.global_shortcuts;
            if self.canvas.select(s.skin.as_deref()) {
                self.skin_path = s.skin.clone();
            } else {
                eprintln!("Saved skin unavailable, using classic skin");
            }
        } else if self.skin_path != s.skin {
            self.change_skin(s.skin.as_deref());
            if self.skin_path != s.skin {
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
        self.view.display = s.display;
        self.reset_cursors();
        self.view.restore_session = s.restore_session;
        self.view.resume_position = s.resume_position;
        self.view.remaining = s.remaining;
        if self.view.pinned != s.pinned {
            self.pin();
        }
        self.scale = s.scale;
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
        self.view.portable = profile.portable;
        use yarixamp_core::audio::presets;
        match presets::users(&profile.dir.join(presets::USER_FILE)) {
            Ok(list) => self.set_presets(list),
            Err(e) => warn(format!("Cannot load equalizer presets: {e}")),
        }
        let path = profile.dir.join("settings.toml");
        if path.try_exists()? {
            self.apply_settings(Settings::read(&path, profile.base())?, true)?;
        }
        if self.view.restore_session && profile.dir.join("session.json").try_exists()? {
            let s = profile.load_session()?;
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
        match profile.bookmarks() {
            Ok(items) => self.view.bookmarks = items,
            Err(e) => warn(format!("Cannot read bookmarks: {e}")),
        }
        self.profile = Some(profile);
        Ok(())
    }

    pub fn save_profile(&self) -> Result<()> {
        // The audio worker also releases any movie conversion on shutdown.
        let (tx, rx) = mpsc::channel();
        self.send(Command::Snapshot(tx));
        let (state, order) = rx.recv_timeout(Duration::from_secs(2))?;
        let Some(profile) = &self.profile else {
            return Ok(());
        };
        if self.smoke {
            println!(
                "Snapshot {:?} at {:.3} s, error {:?}",
                state.status, state.position, state.error
            );
        }
        let base = profile.base();
        let mut settings = self.settings(&state, base)?;
        settings.output = state.output.clone();
        settings.global_shortcuts = self.view.global_shortcuts;
        let session = profile.dir.join("session.json");
        if settings.restore_session {
            let list = &self.view.editor.list;
            let mut rows = Vec::with_capacity(list.rows.len());
            for row in list.rows.iter() {
                let mut row = (**row).clone();
                row.track.path = stored(&row.track.path, base)?;
                rows.push(row);
            }
            let s = Session {
                version: 1,
                visible: self.view.visible,
                shade: self.view.shade,
                origins: self.frames().map(|f| f.map(|r| (r.x, r.y))),
                extra: self.view.extra,
                current: rows.iter().position(|r| r.id == state.current).unwrap_or(0),
                position: if settings.resume_position {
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
        write(
            &profile.dir.join("settings.toml"),
            toml::to_string_pretty(&settings)?.as_bytes(),
        )
    }

    pub fn verify_saved(&self, exe: &Path) -> Result<()> {
        let profile = Profile::open(exe, true)?;
        let settings = Settings::read(&profile.dir.join("settings.toml"), profile.base())?;
        let session = profile.load_session()?;
        #[cfg(target_os = "macos")]
        assert!(settings.repeat, "The Playback menu action was lost");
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
    fn portable_folder_can_move_and_preserves_segments() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("portable");
        fs::create_dir(&root)?;
        fs::write(root.join("YarixAmp.portable"), "")?;
        let exe = Path::new("Player.app/Contents/MacOS/player");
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
            version: 1,
            visible: [true, false, true],
            shade: [false, false, true],
            origins: [Some((-500, 40)), None, None],
            extra: (25, 29),
            rows: vec![row.clone(), row],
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
        assert_eq!(restored.current, 1);
        assert_eq!(restored.position, 3.);
        assert_ne!(restored.rows[0].id, restored.rows[1].id);
        assert_eq!(restored.rows[1].track.path, moved.join("Music/Трек.flac"));
        assert_eq!(restored.rows[1].track.end, Some(12.));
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
            manual: false,
            version: 1,
            restore_session: true,
            resume_position: false,
            scale: 3,
            pinned: true,
            global_shortcuts: false,
            remaining: true,
            skin: Some("custom.wsz".into()),
            volume: 0.5,
            balance: -0.25,
            shuffle: true,
            repeat: false,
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
        let legacy = fs::read_to_string(&path)?.replace("auto_eq = true", "");
        fs::write(&path, legacy.split("[sound]").next().unwrap())?;
        assert!(!read()?.auto_eq);
        assert_eq!(read()?.sound, crate::audio::Sound::default());
        settings.languages.audio = "en-GB".into();
        settings.languages.subtitles = "rus".into();
        save(&settings)?;
        assert_eq!(read()?.languages.audio, "en-GB");
        assert_eq!(read()?.languages.subtitles, "rus");
        settings.languages.audio = "invalid tag".into();
        save(&settings)?;
        assert!(read().is_err());
        settings.languages.audio.clear();
        settings.sound.crossfade = 4.5;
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
