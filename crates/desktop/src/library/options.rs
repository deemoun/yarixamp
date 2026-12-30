use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LibraryText {
    pub font: usize,
    pub size: usize,
}

impl Default for LibraryText {
    fn default() -> Self {
        Self { font: 0, size: 16 }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub enqueue: bool,
    pub whole_query: bool,
    pub single_from_playlist: bool,
    pub remember: bool,
    pub rescan: bool,
    pub compact: bool,
    pub text: LibraryText,
    pub bolt_library: bool,
    // Old profiles always wrote bolt_about=false, even without a user choice.
    #[serde(rename = "bolt_about", skip_serializing)]
    pub _legacy_bolt: bool,
    pub resize: u8,
    pub station_limit: Option<usize>,
    pub languages: String,
    pub disabled_sources: [bool; 3],
}

impl Options {
    pub fn valid(&self) -> bool {
        self.resize < 3
            && self.text.font < crate::controls::LIST_FONTS.len()
            && (13..=20).contains(&self.text.size)
            && (10..=10000).contains(&self.limit())
            && self.languages.len() <= 512
            && !self.languages.contains(char::is_control)
    }
    pub fn limit(&self) -> usize {
        self.station_limit.unwrap_or(5000)
    }
    fn activation(&self, playlist: bool, single: bool, shift: bool, all: bool) -> (bool, bool) {
        let play = self.enqueue == shift;
        let whole = if playlist {
            !self.single_from_playlist
        } else {
            self.whole_query
        };
        (play, all || play && single && whole)
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Layout {
    albums: bool,
    widths: [usize; 6],
    filter: Filter,
}
impl Browser {
    pub fn load_layout(&mut self, profile: &profile::Profile, remember: bool) -> Result<()> {
        let path = profile.dir.join("library-view.json");
        if !path.try_exists()? {
            return Ok(());
        }
        if path.metadata()?.len() > 65536 {
            return Err("Library view is too large".into());
        }
        let Layout {
            widths,
            mut filter,
            albums,
        } = serde_json::from_slice(&std::fs::read(path)?)?;
        self.gallery.enabled = albums;
        if widths.iter().all(|n| (40..=65536).contains(n)) {
            self.widths = widths
        }
        if remember
            && filter.column < 6
            && filter.search.chars().count() <= 512
            && !filter.search.contains(char::is_control)
        {
            if let Some(folder) = filter.folder.as_mut() {
                *folder = text(&profile::resolve(Path::new(folder), profile.base())?)?;
            }
            self.filter = filter;
        }
        Ok(())
    }
    pub fn save_layout(&self, profile: &profile::Profile, remember: bool) -> Result<()> {
        let mut filter = if remember {
            self.filter.clone()
        } else {
            Filter::default()
        };
        if let Some(folder) = filter.folder.as_mut() {
            *folder = text(&profile::stored(Path::new(folder), profile.base())?)?;
        }
        profile::write(
            &profile.dir.join("library-view.json"),
            &serde_json::to_vec(&Layout {
                widths: self.widths,
                albums: self.gallery.enabled,
                filter,
            })?,
        )
    }
    #[cfg(target_os = "macos")]
    pub fn reset_columns(&mut self) {
        self.widths = [0; 6];
        self.resize = None;
        self.redraw()
    }
    pub(super) fn columns(&self, w: usize) -> [usize; 7] {
        let total: usize = self.widths.iter().sum();
        if total == 0 && self.column_mode == 0 {
            return render::columns(w, self.text.size);
        }
        let span = w - render::SIDE - 12;
        let mut widths = self.widths;
        if total == 0 {
            let defaults = render::columns(920, self.text.size);
            widths = std::array::from_fn(|i| defaults[i + 1] - defaults[i]);
        }
        let total: usize = widths.iter().sum();
        if self.column_mode != 2 {
            let i = if self.column_mode == 1 {
                self.filter.column
            } else {
                5
            };
            if span + widths[i] >= total + 40 {
                widths[i] = span + widths[i] - total;
                let mut edges = [render::SIDE; 7];
                for (i, width) in widths.iter().enumerate() {
                    edges[i + 1] = edges[i] + width
                }
                return edges;
            }
        }
        let mut edges = [render::SIDE; 7];
        let mut used = 0;
        for (i, width) in widths.iter().enumerate() {
            used += width - 40;
            edges[i + 1] += 40 * (i + 1) + used * (span - 240) / (total - 240).max(1);
        }
        edges[6] = w - 12;
        edges
    }
    pub(super) fn resize_column(&mut self, edge: usize, start: [usize; 7], x: usize, mode: u8) {
        let last = if mode == 0 { edge + 1 } else { 6 };
        let x = x.clamp(start[edge - 1] + 40, start[last] - 40 * (last - edge));
        let mut cols = start;
        cols[edge] = x;
        for i in edge + 1..last {
            let desired = if mode == 1 {
                x + start[i] - start[edge]
            } else {
                x + (start[i] - start[edge]) * (start[last] - x) / (start[last] - start[edge])
            };
            cols[i] = desired.clamp(cols[i - 1] + 40, cols[last] - 40 * (last - i));
        }
        self.widths = std::array::from_fn(|i| cols[i + 1] - cols[i]);
    }
}
impl App {
    #[cfg(target_os = "macos")]
    pub fn startup_scan(&mut self) {
        if self.setup.library.rescan
            && self
                .profile
                .as_ref()
                .is_some_and(|p| p.dir.join("library.sqlite").is_file())
        {
            self.library_job(Job::Scan(vec![]))
        }
    }
    pub fn scan_library(&mut self, add: bool) {
        if self.library.job.is_some() {
            profile::warn("A library operation is in progress.");
            return;
        }
        if !add {
            self.library_job(Job::Scan(vec![]))
        } else if let Some(paths) = rfd::FileDialog::new()
            .set_title("Add music folder")
            .pick_folders()
        {
            self.library_job(Job::Scan(paths))
        }
    }
    pub(super) fn activate_library(&mut self, all: bool) {
        let b = &self.library;
        if !cfg!(target_os = "macos") {
            return self.library_play(!b.mods.shift_key(), all);
        }
        let (play, whole) = self.setup.library.activation(
            b.filter.playlist.is_some(),
            !b.gallery.enabled && b.selected.len() == 1,
            b.mods.shift_key(),
            all,
        );
        let start = if whole && !all {
            b.selected.first().copied()
        } else {
            None
        };
        self.play_from_library(play, whole, start);
    }
}

#[test]
fn lightning_bolt_defaults_to_about_on_upgrade() {
    let mut o = Options::default();
    assert!(!o.bolt_library);
    for old in [true, false] {
        let migrated: Options =
            serde_json::from_value(serde_json::json!({"bolt_about":old})).unwrap();
        assert!(!migrated.bolt_library);
        assert!(
            serde_json::to_value(migrated)
                .unwrap()
                .get("bolt_about")
                .is_none()
        );
    }
    o.bolt_library = true;
    assert!(
        toml::from_str::<Options>(&toml::to_string(&o).unwrap())
            .unwrap()
            .bolt_library
    );
}
#[test]
fn actions_and_column_bounds() {
    let mut o = Options::default();
    assert_eq!(o.activation(true, true, false, false), (true, true));
    assert_eq!(o.activation(false, true, false, false), (true, false));
    o.whole_query = true;
    o.enqueue = true;
    assert_eq!(o.activation(false, true, false, false), (false, false));
    assert_eq!(o.activation(false, true, true, false), (true, true));
    assert_eq!(o.activation(false, false, true, false), (true, false));
    let mut b = Browser {
        column_mode: 1,
        ..Browser::default()
    };
    b.filter.column = 2;
    let normal = b.columns(920);
    let wide = b.columns(1020);
    assert_eq!(normal[2], wide[2]);
    assert_eq!(normal[3] + 100, wide[3]);
    for mode in 0..3 {
        b.column_mode = mode;
        for i in 1..6 {
            for x in [0, 530, 3000] {
                b.resize_column(i, b.columns(920), x, mode);
                for w in [640, 920, 1900] {
                    let cols = b.columns(w);
                    assert_eq!(cols[6], w - 12);
                    assert!(cols.windows(2).all(|v| v[1] >= v[0] + 40));
                }
            }
        }
    }
}

#[test]
fn layout_is_portable_and_search_history_is_optional() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("player");
    std::fs::create_dir(&root)?;
    let profile = profile::Profile::open(&root.join("player"), true)?;
    let mut b = Browser::default();
    b.gallery.enabled = true;
    b.filter.search = "private search".into();
    b.filter.folder = Some(text(&root.join("Music"))?);
    b.filter.column = 3;
    b.resize_column(1, b.columns(920), 310, 0);
    b.save_layout(&profile, true)?;
    let path = profile.dir.join("library-view.json");
    assert!(!std::fs::read_to_string(&path)?.contains(text(&root)?.as_str()));
    drop(profile);
    let moved = temp.path().join("moved");
    std::fs::rename(root, &moved)?;
    let profile = profile::Profile::open(&moved.join("player"), true)?;
    let mut next = Browser::default();
    next.load_layout(&profile, true)?;
    assert_eq!(next.filter.folder, Some(text(&moved.join("Music"))?));
    assert_eq!(next.filter.search, b.filter.search);
    assert!(next.gallery.enabled);
    assert_eq!(next.filter.column, 3);
    assert_eq!(next.columns(920), b.columns(920));
    next.save_layout(&profile, false)?;
    let stored = std::fs::read_to_string(profile.dir.join("library-view.json"))?;
    assert!(!stored.contains("private search") && !stored.contains("Music"));
    Ok(())
}
