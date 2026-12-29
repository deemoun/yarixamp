use super::*;

#[cfg(windows)]
use crate::windows::file_types;
#[cfg(any(windows, target_os = "linux"))]
const FILE_TYPES: usize = PLAYBACK + 1;
#[cfg(any(windows, target_os = "linux"))]
const MORE_TYPES: usize = FILE_TYPES + 1;
#[cfg(any(windows, target_os = "linux"))]
pub(super) const PLUGINS: usize = MORE_TYPES + 1;
#[cfg(windows)]
const MIDI_START: usize = 13;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn desktop_login(toggle: bool) -> i32;
    fn desktop_login_settings();
}
pub(super) const STEP: usize = 32;
const NAV_TOP: usize = 62;
const NAV_STEP: usize = 40;
const PAGES: &[(&str, NamedKey)] = &[
    ("General", NamedKey::F1),
    ("Audio", NamedKey::F2),
    ("Radio directory", NamedKey::F4),
    #[cfg(target_os = "macos")]
    ("Video", NamedKey::F6),
    ("Display", NamedKey::F7),
    ("Playback", NamedKey::F8),
    #[cfg(any(windows, target_os = "linux"))]
    ("File types", NamedKey::F9),
    #[cfg(any(windows, target_os = "linux"))]
    ("More types", NamedKey::F10),
    #[cfg(any(windows, target_os = "linux"))]
    ("Plug-ins", NamedKey::F11),
    #[cfg(target_os = "macos")]
    ("Library", NamedKey::F9),
    #[cfg(target_os = "macos")]
    ("Interface", NamedKey::F10),
    #[cfg(target_os = "macos")]
    ("Bookmarks", NamedKey::F11),
    #[cfg(target_os = "macos")]
    ("Radio filters", NamedKey::F12),
    ("Podcasts", NamedKey::F13),
    ("Plug-in catalog", NamedKey::F3),
];
pub(super) const CATALOG: usize = PAGES.len() - 1;
pub(super) const PODCASTS: usize = CATALOG - 1;
pub(super) const DISPLAY: usize = if cfg!(target_os = "macos") { 4 } else { 3 };
pub(super) const PLAYBACK: usize = DISPLAY + 1;
const LOOK: &[&str] = &[
    "Show playlist numbers",
    "Show analyzer peaks",
    "Dim inactive title bars",
    "Use skin cursors",
    "Snap windows together",
    "Reverse playlist scrolling",
    "Show underscores as spaces in playlist",
    "Show %20 as spaces in playlist",
    "Sort selected files when opening",
    "Save relative playlist paths when possible",
    #[cfg(target_os = "macos")]
    "Reverse volume wheel direction",
    #[cfg(not(target_os = "macos"))]
    "Scroll long titles",
    "Playlist font",
    "Playlist text size",
    "Media library font",
    "Media library text size",
    "Track title font",
    "Track title size",
];
pub(super) const LIST_FONT: usize = 11;
pub(super) const LIST_SIZE: usize = 12;
pub(super) const LIB_FONT: usize = 13;
pub(super) const LIB_SIZE: usize = 14;
pub(super) const TITLE_FONT: usize = 15;
pub(super) const TITLE_SIZE: usize = 16;
pub(super) const DISPLAY_STEP: usize = 26;
const PLAY: &[&str] = &[
    "Shuffle",
    "Repeat playlist",
    "Manual playlist advance",
    "Enable equalizer",
    "Load EQ preset by genre",
    #[cfg(target_os = "macos")]
    "Link equalizer to player size",
    #[cfg(target_os = "macos")]
    "Single-click playlist menus",
    #[cfg(not(target_os = "macos"))]
    "Player tooltips",
];
#[cfg(target_os = "macos")]
const VIDEO: &[&str] = &[
    "Keep video aspect ratio",
    "Open video window automatically",
    "Resize to video dimensions",
    "Close window after playback",
    "Exit full screen on stop",
    "Prevent sleep during full screen",
    "Stop playback when window closes",
    "Show subtitles automatically",
];
const GENERAL: &[&str] = &[
    "Restore playlist on startup",
    "Resume position on Play",
    "Show remaining time",
    "Always on top",
    "Player size",
    "Interface scale",
    "Player skin",
    "Skin Museum",
    "Automatic update checks",
    "Import settings (.toml)...",
    "Export settings (.toml)...",
    #[cfg(target_os = "linux")]
    "Application launcher and icon",
    #[cfg(target_os = "macos")]
    "Global shortcuts",
    #[cfg(target_os = "macos")]
    "File types and document icons",
    #[cfg(target_os = "macos")]
    "Open at login",
];
fn checkbox(p: &mut Paint, y: usize, _name: &str, checked: bool) {
    controls::checkbox(p, 468, y, checked);
    #[cfg(target_os = "macos")]
    if let Some(tree) = p.access.as_deref_mut() {
        tree.checkbox(_name, checked, [15, y, 475, 24]);
    }
}

impl Setup {
    fn row_step(&self) -> usize {
        if self.page == DISPLAY {
            return DISPLAY_STEP;
        }
        #[cfg(windows)]
        if self.page == MORE_TYPES {
            return 28;
        }
        STEP
    }
    #[cfg(windows)]
    fn format_index(&self, i: usize) -> Option<usize> {
        (i + 1 < self.options().len()).then_some(if self.page == MORE_TYPES {
            MIDI_START + i
        } else {
            i
        })
    }

    fn toggle_state(&self, i: usize, state: &State, view: &View) -> Option<bool> {
        let d = view.display;
        Some(match (self.page, i) {
            (0, 0) => view.restore_session,
            (0, 1) => view.resume_position,
            (0, 2) => view.remaining,
            (0, 3) => view.pinned,
            #[cfg(target_os = "macos")]
            (0, 11) => view.global_shortcuts,
            #[cfg(target_os = "macos")]
            (0, 13) if matches!(self.login, 0 | 1) => self.login == 1,
            #[cfg(windows)]
            (FILE_TYPES | MORE_TYPES, _) => {
                return self.format_index(i).map(|idx| self.formats[idx]);
            }
            #[cfg(target_os = "linux")]
            (FILE_TYPES | MORE_TYPES, _) => {
                return self.defaults[self.page - FILE_TYPES].get(i).copied();
            }
            #[cfg(not(target_os = "macos"))]
            (DISPLAY, 10) => d.marquee,
            (DISPLAY, 0..LIST_FONT) => *{ d }.flag(i),
            #[cfg(not(target_os = "macos"))]
            (PLAYBACK, 5) => d.tips,
            (PLAYBACK, _) => [
                state.shuffle,
                state.repeat,
                state.manual,
                state.eq,
                state.auto_eq,
                d.eq_linked,
                d.single_click,
            ][i],
            #[cfg(target_os = "macos")]
            (3, _) => *{ view.video }.flag(i),
            #[cfg(target_os = "macos")]
            (6, 1) => self.library.whole_query,
            #[cfg(target_os = "macos")]
            (6, 2) => !self.library.single_from_playlist,
            #[cfg(target_os = "macos")]
            (6, 3) => self.library.remember,
            #[cfg(target_os = "macos")]
            (6, 4) => self.library.rescan,
            #[cfg(target_os = "macos")]
            (6, 6) => self.library.compact,
            #[cfg(target_os = "macos")]
            (7, 1..=5) => [d.clutter, d.tips, d.marquee, d.zero, d.extensions][i - 1],
            #[cfg(target_os = "macos")]
            (7, 6..=8) => [d.menu_bar, !d.hide_dock, d.random_skin][i - 6],
            #[cfg(target_os = "macos")]
            (9, 2..=4) => !self.library.disabled_sources[i - 2],
            _ => return None,
        })
    }

    fn pages(&self) -> &'static [(&'static str, NamedKey)] {
        if self.plugin_catalog {
            PAGES
        } else {
            &PAGES[..CATALOG]
        }
    }

    pub(super) fn page_key(&self, key: NamedKey) -> Option<usize> {
        if self.mods.control_key()
            && matches!(key, NamedKey::Tab | NamedKey::PageUp | NamedKey::PageDown)
        {
            let count = self.pages().len();
            let back = key == NamedKey::PageUp || (key == NamedKey::Tab && self.mods.shift_key());
            let step = if back { count - 1 } else { 1 };
            return Some((self.page + step) % count);
        }
        self.pages()
            .iter()
            .position(|&(_, shortcut)| shortcut == key)
    }

    pub(super) fn move_focus(&mut self, key: NamedKey) -> bool {
        use NamedKey::*;
        let count = if self.page == 1 {
            Y.len()
        } else {
            self.options().len()
        };
        if count == 0 {
            return false;
        }
        self.focus = match key {
            Home => 0,
            End => count - 1,
            Tab if self.mods.shift_key() => (self.focus + count - 1) % count,
            ArrowUp => (self.focus + count - 1) % count,
            Tab | ArrowDown => (self.focus + 1) % count,
            _ => return false,
        };
        self.dragging = false;
        true
    }

    fn options(&self) -> &'static [&'static str] {
        match self.page {
            #[cfg(target_os = "macos")]
            6 => &[
                "Double-click or Enter",
                "Play entire query from chosen track",
                "Play entire playlist from chosen track",
                "Remember search and sort",
                "Rescan folders at startup",
                "Lightning bolt opens",
                "Compact library rows",
                "Resize columns",
                "Reset column widths",
                "Add folders",
                "Rescan now",
            ],
            #[cfg(target_os = "macos")]
            7 => &[
                "Snap distance",
                "Always show clutter bar",
                "Player tooltips",
                "Scroll long titles",
                "Show leading zero in clock",
                "Show playlist extensions",
                "Menu bar controls",
                "Show in Dock",
                "Random skin from current skin folder",
            ],
            #[cfg(target_os = "macos")]
            8 => &[
                "Manage bookmarks",
                "Bookmark current track",
                "Bookmark playlist selection",
            ],
            #[cfg(target_os = "macos")]
            9 => &[
                "Station limit per download",
                "Preferred languages",
                "Radio Browser",
                "SomaFM",
                "Icecast / Xiph",
            ],
            0 => GENERAL,
            #[cfg(target_os = "linux")]
            FILE_TYPES | MORE_TYPES => &profile::launcher::LABELS[self.page - FILE_TYPES],
            DISPLAY => LOOK,
            PLAYBACK => PLAY,
            #[cfg(windows)]
            FILE_TYPES => &[
                "MP3 audio",
                "WAV audio",
                "FLAC audio",
                "OGG audio (Vorbis or Opus)",
                "MP2 audio",
                "M4A audio (ALAC or system AAC)",
                "AAC audio (system decoder)",
                "AIF audio",
                "AIFF audio",
                "Opus audio",
                "OGA audio (Vorbis or Opus)",
                "AU audio",
                "SND audio",
                "Choose your default player",
            ],
            #[cfg(windows)]
            MORE_TYPES => &[
                "MID sequence",
                "MIDI sequence",
                "KAR karaoke sequence",
                "RMI sequence",
                "M3U playlist",
                "M3U8 playlist",
                "PLS playlist",
                "XSPF playlist",
                "CUE sheet",
                "MP4 video",
                "MOV video",
                "M4V video",
                "MKV video",
                "AVI video",
                "WebM video (VP8)",
                "Choose your default player",
            ],
            #[cfg(target_os = "macos")]
            3 => VIDEO,
            _ => &[],
        }
    }
    pub(super) fn navigation(&self, x: usize, y: usize) -> Option<usize> {
        let i = y.checked_sub(NAV_TOP)? / NAV_STEP;
        ((9..SIDE - 5).contains(&x) && i < self.pages().len()).then_some(i)
    }
    pub(super) fn render(&self, p: &mut Paint, state: &State, view: &View, scale: f64) {
        p.pixels.fill(p.theme.face);
        p.rounded([7, 7, SIDE - 10, HEIGHT - 14], 9, p.theme.bg);
        let t = p.theme;
        for (i, h) in [8, 16, 24, 12, 20, 10].into_iter().enumerate() {
            p.rect(
                21 + i * 5,
                32 - h / 2,
                3,
                h,
                controls::mix(t.accent, t.ink, (i * 20) as u32),
            );
        }
        p.sized_label(22., 60, 17, SIDE - 68, "YarixAmp", t.accent);
        p.rect(18, 53, SIDE - 34, 1, controls::mix(t.bg, t.ink, 24));
        for (i, &(name, key)) in self.pages().iter().enumerate() {
            let y = NAV_TOP + i * NAV_STEP;
            let selected = i == self.page;
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click(name, [9, y, SIDE - 14, NAV_STEP]);
                if selected {
                    tree.describe_last(format!("{name}, selected"));
                }
            }
            let color = if selected {
                p.rounded([11, y, SIDE - 18, NAV_STEP - 2], 6, t.selected);
                p.rounded([11, y + 7, 3, NAV_STEP - 16], 2, t.accent);
                t.selected_text
            } else {
                if self.nav_hover == Some(i) {
                    p.rounded(
                        [11, y, SIDE - 18, NAV_STEP - 2],
                        6,
                        controls::mix(t.bg, t.ink, 12),
                    );
                }
                t.ink
            };
            p.label(21, y + 7, SIDE - 60, name, color);
            p.sized_label(
                14.,
                SIDE - 36,
                y + 9,
                30,
                &format!("{key:?}"),
                if selected {
                    color
                } else {
                    controls::mix(t.bg, color, 74)
                },
            );
        }
        let offset = (SIDE as f32 * p.dpi).round() as usize;
        let Some(pixels) = p.pixels.get_mut(offset..) else {
            return;
        };
        #[cfg(target_os = "macos")]
        if let Some(tree) = p.access.as_deref_mut() {
            tree.offset = SIDE;
        }
        let p = &mut Paint {
            theme: p.theme,
            #[cfg(target_os = "macos")]
            access: p.access.as_deref_mut(),
            font: p.font,
            dpi: p.dpi,
            width: p.width,
            pixels,
        };
        self.render_page(p, state, view, scale);
        if let Some(menu) = &self.dropdown {
            menu.paint(p);
        }
    }
    fn render_page(&self, p: &mut Paint, state: &State, view: &View, scale: f64) {
        if self.page == 1 {
            return self.audio(p, state);
        }
        #[cfg(any(windows, target_os = "linux"))]
        if self.page == PLUGINS {
            return self.manager.render(p, self.focus, self.plugin_catalog);
        }
        p.rounded([9, 7, 488, 28], 6, p.theme.bg);
        p.rounded([9, 12, 3, 18], 2, p.theme.accent);
        p.sized_label(20., 20, 7, 464, PAGES[self.page].0, p.theme.accent);
        p.action(418, FOOTER, 78, "Close", true);
        if self.page == 2 {
            return self.radio.render(p);
        } else if self.page == PODCASTS {
            return self.podcasts.render(p, state);
        } else if self.page == CATALOG {
            return self.catalog.render(p);
        }
        p.label(
            16,
            36,
            470,
            match self.page {
                #[cfg(target_os = "macos")]
                6 => "Shift reverses Play and Enqueue. Drag a header edge to resize.",
                #[cfg(target_os = "macos")]
                8 => "Shift or Command selects files. Radio opens separately.",
                #[cfg(target_os = "macos")]
                9 => "Filters use the local cache. Downloads are always manual.",
                #[cfg(windows)]
                FILE_TYPES | MORE_TYPES => "Show in Open with. Set defaults in Windows Settings.",
                #[cfg(target_os = "linux")]
                FILE_TYPES | MORE_TYPES => {
                    "Only checked types on this page will change after confirmation."
                }
                PLAYBACK => "Manual advance stops at the end of each track.",
                #[cfg(target_os = "macos")]
                3 => "Use the Video menu for size, audio tracks and subtitles.",
                _ => "Changes apply immediately and are saved on quit.",
            },
            p.theme.label,
        );
        for (i, name) in self.options().iter().enumerate() {
            let y = 70 + i * self.row_step();
            if self.page == 0 {
                let shade = if self.focus == i {
                    12
                } else if matches!(i,4..=7|11..) {
                    6
                } else {
                    3
                };
                p.rect(
                    9,
                    y - 3,
                    488,
                    30,
                    controls::mix(p.theme.face, p.theme.label, shade),
                );
            }
            if self.focus == i {
                p.rect(10, y, 3, 24, p.theme.accent);
            }
            p.label(20, y, 310, name, p.theme.label);
            if let Some((labels, index)) = self.preset(i, state, view, scale) {
                choices::field(p, self.page, i, name, labels[index]);
                continue;
            }
            if self.page == 0 && matches!(i, 6 | 8) {
                let v = if i == 6 {
                    self.skin_name.as_deref().unwrap_or("Afterglow")
                } else {
                    self.updates
                        .frequency
                        .unwrap_or(updates::Frequency::Off)
                        .label()
                };
                choices::field(p, self.page, i, name, v);
                continue;
            }
            if let Some(on) = self.toggle_state(i, state, view) {
                checkbox(p, y, name, on);
                continue;
            }
            let action: String = match (self.page, i) {
                #[cfg(windows)]
                (FILE_TYPES | MORE_TYPES, _) => "Default apps...".into(),
                #[cfg(target_os = "linux")]
                (FILE_TYPES | MORE_TYPES, _) => if self.applying_defaults {
                    "Applying..."
                } else {
                    "Set defaults..."
                }
                .into(),
                (0, 7) => "Browse skins...".into(),
                (0, 9) => "Import...".into(),
                (0, 10) => "Export...".into(),
                #[cfg(target_os = "linux")]
                (0, 11) => "Add / update...".into(),
                #[cfg(target_os = "macos")]
                (0, 12) => "Configure...".into(),
                #[cfg(target_os = "macos")]
                (0, 13) => if self.login == 2 {
                    "Needs approval"
                } else {
                    "Unavailable"
                }
                .into(),
                #[cfg(target_os = "macos")]
                (6, 8) => "Reset".into(),
                #[cfg(target_os = "macos")]
                (6, 9) => "Browse...".into(),
                #[cfg(target_os = "macos")]
                (6, 10) => "Scan".into(),
                #[cfg(target_os = "macos")]
                (7, 0) => format!("{} px", view.display.snap_distance),
                (DISPLAY, TITLE_SIZE) => {
                    p.label(217, y, 270, "Fixed by bitmap font", p.theme.label);
                    #[cfg(target_os = "macos")]
                    if let Some(tree) = p.access.as_deref_mut() {
                        tree.add(
                            "Title size fixed by bitmap font",
                            "",
                            [SIDE + 210, y, 280, 24],
                        );
                    }
                    continue;
                }
                #[cfg(target_os = "macos")]
                (8, 0) => "Open...".into(),
                #[cfg(target_os = "macos")]
                (8, _) => "Add".into(),
                #[cfg(target_os = "macos")]
                (9, 0) => self.library.limit().to_string(),
                #[cfg(target_os = "macos")]
                (9, 1) => {
                    if self.library.languages.is_empty() {
                        "All...".into()
                    } else {
                        self.library.languages.clone()
                    }
                }
                _ => unreachable!(),
            };
            p.button(340, y, 150, &action);
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.describe_last(format!("{name}, {action}"));
            }
        }
        p.label(
            16,
            FOOTER + 1,
            396,
            "Tab or Shift+Tab to select, Enter to change.",
            p.theme.label,
        );
    }
}

impl App {
    #[cfg(target_os = "macos")]
    pub fn refresh_login(&mut self) {
        if !self.smoke && self.setup.page == 0 && self.setup.display.is_some() {
            self.setup.login = unsafe { desktop_login(false) };
            self.setup.redraw();
        }
    }
    #[cfg(windows)]
    fn refresh_formats(&mut self) {
        match file_types::load() {
            Ok(formats) => self.setup.formats = formats,
            Err(e) => profile::warn(format!("Cannot read file types.\n{e}")),
        }
    }

    pub(super) fn select_page(&mut self, page: usize) {
        if page >= self.setup.pages().len() {
            return;
        }
        #[cfg(windows)]
        if matches!(page, FILE_TYPES | MORE_TYPES) && !self.smoke {
            self.refresh_formats();
        }
        #[cfg(target_os = "macos")]
        if page == 0 && !self.smoke {
            self.setup.login = unsafe { desktop_login(false) }
        }
        #[cfg(any(windows, target_os = "linux"))]
        {
            self.setup.manager.edit = None;
            if matches!(page, PLUGINS | CATALOG) && !self.smoke {
                self.load_plugins();
            }
        }
        self.setup.dropdown = None;
        if page != CATALOG {
            self.setup.catalog.dismiss();
        }
        self.setup.page = page;
        if page == PODCASTS {
            self.load_podcasts();
        }
        if page == CATALOG {
            self.refresh_catalog();
            self.setup.catalog.caret.reset();
        }
        self.setup.dragging = false;
        self.setup.focus = 0;
        if page == 2 && !self.setup.radio.busy {
            self.load_stations(None);
        }
        self.setup.redraw();
    }
    pub(crate) fn setup_click(&mut self, x: usize, y: usize) {
        if self.setup.dropdown.is_some() {
            self.dropdown_click(x, y);
            self.setup.redraw();
            return;
        }
        if x < SIDE {
            if let Some(page) = self.setup.navigation(x, y) {
                self.select_page(page);
            }
            return;
        }
        let x = x - SIDE;
        if (FOOTER..FOOTER_END).contains(&y) && (418..496).contains(&x) {
            self.setup.close();
            return;
        }
        if self.setup.page == 1 {
            return self.audio_click(x, y);
        }
        if self.setup.page == 2 {
            return self.radio_click(x, y);
        } else if self.setup.page == PODCASTS {
            return self.podcast_click(x, y);
        } else if self.setup.page == CATALOG {
            return self.catalog_click(x, y);
        }
        #[cfg(any(windows, target_os = "linux"))]
        if self.setup.page == PLUGINS {
            return self.plugin_click(x, y);
        }
        let step = self.setup.row_step();
        if y >= 70 && (y - 70) % step < 24 && (15..490).contains(&x) {
            let i = (y - 70) / step;
            if i < self.setup.options().len() {
                self.setup.focus = i;
                self.apply_option();
            }
        }
    }
    pub(super) fn apply_option(&mut self) {
        let i = self.setup.focus;
        if self
            .setup
            .preset(i, &self.state, &self.view, self.scale)
            .is_some()
        {
            return self.open_dropdown(i);
        }
        match self.setup.page {
            #[cfg(target_os = "macos")]
            6..=9 => return self.advanced_option(i),
            #[cfg(windows)]
            FILE_TYPES | MORE_TYPES => {
                if self.smoke {
                    return;
                }
                if let Some(i) = self.setup.format_index(i) {
                    if let Err(e) = file_types::set_format(i, !self.setup.formats[i]) {
                        profile::warn(format!("Cannot update file types.\n{e}"));
                    }
                    self.refresh_formats();
                } else if self.setup.formats.contains(&true) {
                    open_browser("ms-settings:defaultapps?registeredAppUser=YarixAmp");
                } else {
                    open_browser("ms-settings:defaultapps");
                }
                return;
            }
            #[cfg(target_os = "linux")]
            page @ (FILE_TYPES | MORE_TYPES) => {
                if self.smoke || self.setup.applying_defaults {
                    return;
                }
                let n = page - FILE_TYPES;
                if let Some(on) = self.setup.defaults[n].get_mut(i) {
                    *on = !*on;
                } else {
                    self.apply_defaults(n);
                }
                self.setup.redraw();
                return;
            }
            DISPLAY if i == TITLE_SIZE => return,
            #[cfg(not(target_os = "macos"))]
            DISPLAY if i == 10 => {
                self.view.display.marquee ^= true;
                self.redraw();
                return;
            }
            DISPLAY => {
                *self.view.display.flag(i) ^= true;
                if i == 3 {
                    self.reset_cursors();
                }
                self.redraw();
                return;
            }
            #[cfg(target_os = "macos")]
            PLAYBACK if i == 5 => {
                self.view.display.eq_linked ^= true;
                self.resize();
                return;
            }
            #[cfg(target_os = "macos")]
            PLAYBACK if i == 6 => {
                self.view.display.single_click ^= true;
                return;
            }
            #[cfg(not(target_os = "macos"))]
            PLAYBACK if i == 5 => {
                self.view.display.tips ^= true;
                return;
            }
            PLAYBACK => {
                return self.send(match i {
                    0 => Command::Shuffle,
                    1 => Command::Repeat,
                    2 => Command::Manual,
                    3 => Command::Eq,
                    _ => Command::AutoEq,
                });
            }
            #[cfg(target_os = "macos")]
            3 => {
                *self.view.video.flag(i) ^= true;
                self.refresh_movie_options(i);
                return;
            }
            _ => {}
        }
        let result = match i {
            #[cfg(target_os = "linux")]
            11 if !self.smoke => profile::launcher::install(),
            0 | 1 | 9 | 10 => self.preference(match i {
                0 => "s",
                1 => "r",
                9 => "i",
                _ => "e",
            }),
            _ => {
                match i {
                    2 => self.view.remaining ^= true,
                    3 => self.pin(),
                    6 | 8 => self.open_dropdown(i),
                    7 => {
                        let _ = self.proxy.send_event(Message::OpenMuseum);
                    }
                    #[cfg(target_os = "macos")]
                    12 => self.file_types(),
                    #[cfg(target_os = "macos")]
                    13 if !self.smoke => {
                        if self.setup.login < 0 {
                            profile::warn("Login items require macOS 13 or newer.")
                        } else if profile::confirm(if matches!(self.setup.login, 1 | 2) {
                            "Remove YarixAmp from Login Items?"
                        } else {
                            "Open YarixAmp automatically when you log in?"
                        }) {
                            self.setup.login = unsafe { desktop_login(true) };
                            if self.setup.login == 2
                                && profile::confirm(
                                    "Open System Settings to approve YarixAmp in Login Items?",
                                )
                            {
                                unsafe { desktop_login_settings() }
                            }
                        }
                    }
                    #[cfg(target_os = "macos")]
                    11 => {
                        self.view.global_shortcuts ^= true;
                        self.register_shortcuts();
                    }
                    _ => {}
                }
                Ok(())
            }
        };
        if let Err(e) = result {
            profile::warn(e);
        }
        self.redraw();
    }
}

#[test]
fn settings_keyboard_navigation() {
    use NamedKey::*;
    use winit::keyboard::ModifiersState;
    let mut settings = Setup::default();
    assert_eq!(settings.page_key(F3), None);
    settings.mods = ModifiersState::CONTROL;
    assert_eq!(settings.page_key(PageUp), Some(CATALOG - 1));
    settings.page = CATALOG - 1;
    assert_eq!(settings.page_key(Tab), Some(0));
    settings = Setup {
        plugin_catalog: true,
        ..Default::default()
    };
    for (i, &(_, key)) in PAGES.iter().enumerate() {
        assert_eq!(settings.page_key(key), Some(i));
    }
    #[cfg(windows)]
    {
        let mut formats = file_types::formats().enumerate();
        for page in [FILE_TYPES, MORE_TYPES] {
            settings.page = page;
            let rows = settings.options();
            for (i, name) in rows[..rows.len() - 1].iter().enumerate() {
                let (idx, ext) = formats.next().unwrap();
                assert_eq!(settings.format_index(i), Some(idx));
                assert_eq!(
                    name.split_whitespace().next().unwrap().to_ascii_lowercase(),
                    ext
                );
                assert!(70 + i * settings.row_step() + 24 < FOOTER);
            }
            assert!(70 + (rows.len() - 1) * settings.row_step() + 24 < FOOTER);
            assert_eq!(settings.format_index(rows.len() - 1), None);
        }
        assert!(formats.next().is_none());
        settings.page = 0;
    }
    assert_eq!(settings.page_key(F5), None);
    assert_eq!(settings.page_key(F13), Some(PODCASTS));
    assert_eq!(settings.page_key(F3), Some(CATALOG));
    assert_eq!(settings.page_key(Tab), None);
    assert_eq!(settings.page_key(PageUp), None);
    settings.mods = ModifiersState::CONTROL | ModifiersState::SHIFT;
    assert_eq!(settings.page_key(Tab), Some(PAGES.len() - 1));
    settings.mods = ModifiersState::CONTROL;
    assert_eq!(settings.page_key(PageUp), Some(PAGES.len() - 1));
    settings.page = PAGES.len() - 1;
    assert_eq!(settings.page_key(Tab), Some(0));
    assert_eq!(settings.page_key(PageDown), Some(0));
    settings.mods = ModifiersState::SHIFT;
    for (page, count) in [(0, GENERAL.len()), (1, Y.len()), (DISPLAY, LOOK.len())] {
        settings.page = page;
        assert!(settings.move_focus(Tab));
        assert_eq!(settings.focus, count - 1);
        assert!(settings.move_focus(ArrowDown));
        assert_eq!(settings.focus, 0);
        assert!(settings.move_focus(End));
        assert_eq!(settings.focus, count - 1);
        assert!(settings.move_focus(Home));
        assert_eq!(settings.focus, 0);
    }
    settings.dragging = true;
    settings.close();
    assert!(settings.mods.is_empty() && !settings.dragging);
    assert_eq!(settings.page, DISPLAY);
}

#[cfg(target_os = "linux")]
impl App {
    fn apply_defaults(&mut self, page: usize) {
        let (names, types) = profile::launcher::chosen(page, self.setup.defaults[page]);
        if names.is_empty() {
            return profile::warn("Select the formats to change first.");
        }
        if !profile::confirm(format!(
            "Add or update your launcher and make YarixAmp the default for {}?\nLinux groups files by MIME type. Unchecked types are left alone.",
            names.join(", ")
        )) {
            return;
        }
        self.setup.applying_defaults = true;
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = profile::launcher::set_defaults(&types).map_err(|e| e.to_string());
            let _ = proxy.send_event(Message::Defaults(page, result));
        });
    }
}

#[cfg(target_os = "linux")]
impl Setup {
    pub(crate) fn defaults_result(&mut self, page: usize, result: Result<(), String>) {
        self.applying_defaults = false;
        match result {
            Ok(()) => {
                self.defaults[page].fill(false);
                profile::warn("YarixAmp is now the default for the selected file types.");
            }
            Err(e) => profile::warn(e),
        }
        self.redraw();
    }
}

#[test]
fn navigation_matches_visible_sections() {
    let mut setup = Setup::default();
    assert_eq!(setup.navigation(21, NAV_TOP - 1), None);
    for i in 0..CATALOG {
        assert_eq!(setup.navigation(21, NAV_TOP + i * NAV_STEP + 12), Some(i));
    }
    let y = NAV_TOP + CATALOG * NAV_STEP;
    assert_eq!(setup.navigation(21, y), None);
    setup.plugin_catalog = true;
    assert_eq!(setup.navigation(21, y), Some(CATALOG));
    assert!(y + NAV_STEP <= HEIGHT - 7);
}
