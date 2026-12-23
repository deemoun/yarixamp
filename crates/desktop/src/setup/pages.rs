use super::*;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn desktop_login(toggle: bool) -> i32;
    fn desktop_login_settings();
    fn desktop_snap(input: *const std::ffi::c_char) -> *mut std::ffi::c_char;
    fn desktop_limit(input: *const std::ffi::c_char) -> *mut std::ffi::c_char;
}
const STEP: usize = 30;
const PAGES: &[&str] = &[
    "General",
    "Audio",
    #[cfg(target_os = "macos")]
    "Radio directory",
    #[cfg(target_os = "macos")]
    "Video",
    "Display",
    "Playback",
    #[cfg(target_os = "macos")]
    "Library",
    #[cfg(target_os = "macos")]
    "Interface",
    #[cfg(target_os = "macos")]
    "Bookmarks",
    #[cfg(target_os = "macos")]
    "Radio filters",
];
pub(super) const DISPLAY: usize = if cfg!(target_os = "macos") { 4 } else { 2 };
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
];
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
    "Choose skin...",
    "Use classic skin",
    "Import settings (.toml)...",
    "Export settings (.toml)...",
    #[cfg(target_os = "macos")]
    "Global shortcuts",
    #[cfg(target_os = "macos")]
    "File types and document icons",
    #[cfg(target_os = "macos")]
    "Open at login",
];
impl Setup {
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
                "Main window tooltips",
                "Scroll long titles",
                "Show leading zero in clock",
                "Show playlist extensions",
                "Title font",
                "Title size",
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
            DISPLAY => LOOK,
            PLAYBACK => PLAY,
            #[cfg(target_os = "macos")]
            3 => VIDEO,
            _ => &[],
        }
    }
    pub(super) fn render(&self, p: &mut Paint, state: &State, view: &View, scale: usize) {
        p.pixels.fill(FACE);
        p.rect(7, 7, SIDE - 10, HEIGHT - 14, WHITE);
        for (i, name) in PAGES.iter().enumerate() {
            let y = 9 + i * 32;
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click(name, [9, y, SIDE - 14, 30]);
            }
            if i == self.page {
                p.rect(9, y, SIDE - 14, 30, BLUE);
            }
            p.label(
                15,
                y + 4,
                SIDE - 24,
                name,
                if i == self.page { WHITE } else { INK },
            );
        }
        p.label(
            15,
            441,
            SIDE - 26,
            if view.portable {
                "Portable profile"
            } else {
                "Local profile"
            },
            INK,
        );
        let offset = (SIDE as f32 * p.dpi).round() as usize;
        let Some(pixels) = p.pixels.get_mut(offset..) else {
            return;
        };
        #[cfg(target_os = "macos")]
        if let Some(tree) = p.access.as_deref_mut() {
            tree.offset = SIDE;
        }
        let p = &mut Paint {
            #[cfg(target_os = "macos")]
            access: p.access.as_deref_mut(),
            font: p.font,
            dpi: p.dpi,
            width: p.width,
            pixels,
        };
        if self.page == 1 {
            return self.audio(p, state);
        }
        p.rect(9, 7, 488, 22, BLUE);
        p.label(16, 7, 468, PAGES[self.page], WHITE);
        p.button(418, 440, 78, "Close");
        #[cfg(target_os = "macos")]
        if self.page == 2 {
            return self.radio.render(p);
        }
        p.label(
            16,
            36,
            470,
            match self.page {
                #[cfg(target_os = "macos")]
                6 => "Shift reverses Play and Enqueue. Drag a header edge to resize.",
                #[cfg(target_os = "macos")]
                8 => "Select multiple files with Shift or Command. Radio opens separately.",
                #[cfg(target_os = "macos")]
                9 => "Filters use the local cache. Downloads are always manual.",
                PLAYBACK => "Manual advance stops at the end of each track.",
                #[cfg(target_os = "macos")]
                3 => "Use the Video menu for size, audio tracks and subtitles.",
                _ => "Changes apply immediately and are saved on quit.",
            },
            INK,
        );
        for (i, name) in self.options().iter().enumerate() {
            let y = 70 + i * STEP;
            if self.option == i {
                p.rect(10, y, 3, 24, BLUE);
            }
            p.label(20, y, 310, name, INK);
            #[cfg(target_os = "macos")]
            if self.page >= 6 {
                let l = &self.library;
                let d = view.display;
                let flag = |b| if b { "On" } else { "Off" };
                let value = match self.page {
                    6 => match i {
                        0 => {
                            if l.enqueue {
                                "Enqueue"
                            } else {
                                "Play"
                            }
                        }
                        1 => flag(l.whole_query),
                        2 => flag(!l.single_from_playlist),
                        3 => flag(l.remember),
                        4 => flag(l.rescan),
                        5 => {
                            if l.bolt_about {
                                "About"
                            } else {
                                "Library"
                            }
                        }
                        6 => flag(l.compact),
                        7 => ["Adjacent", "Selected", "Proportional"][l.resize as usize],
                        8 => "Reset",
                        9 => "Browse...",
                        _ => "Scan",
                    }
                    .to_owned(),
                    7 => match i {
                        0 => format!("{} px", d.snap_distance),
                        6 => ["Skin bitmap", "Helvetica", "Menlo", "Times"][d.font as usize]
                            .to_string(),
                        7 if d.font == 0 => "Bitmap".into(),
                        7 => format!("{} px", d.font_size),
                        _ => flag(
                            [
                                false,
                                d.clutter,
                                d.tips,
                                d.marquee,
                                d.zero,
                                d.extensions,
                                false,
                                false,
                                d.menu_bar,
                                !d.hide_dock,
                                d.random_skin,
                            ][i],
                        )
                        .into(),
                    },
                    8 => if i == 0 { "Open..." } else { "Add" }.into(),
                    _ => match i {
                        0 => l.limit().to_string(),
                        1 => {
                            if l.languages.is_empty() {
                                "All...".into()
                            } else {
                                l.languages.clone()
                            }
                        }
                        _ => flag(!l.disabled_sources[i - 2]).into(),
                    },
                };
                p.button(340, y, 150, &value);
                #[cfg(target_os = "macos")]
                if let Some(tree) = p.access.as_deref_mut() {
                    tree.describe_last(format!("{name}, {value}"));
                }
                continue;
            }
            let status = if self.page != 0 {
                let on = match self.page {
                    DISPLAY => *{ view.display }.flag(i),
                    PLAYBACK => [
                        state.shuffle,
                        state.repeat,
                        state.manual,
                        state.eq,
                        state.auto_eq,
                        view.display.eq_linked,
                        view.display.single_click,
                    ][i],
                    #[cfg(target_os = "macos")]
                    3 => *{ view.video }.flag(i),
                    _ => false,
                };
                if on {
                    "On".to_owned()
                } else {
                    "Off".to_owned()
                }
            } else {
                let flag = match i {
                    0 => Some(view.restore_session),
                    1 => Some(view.resume_position),
                    2 => Some(view.remaining),
                    3 => Some(view.pinned),
                    9 => Some(view.global_shortcuts),
                    _ => None,
                };
                match flag {
                    Some(true) => "On".into(),
                    Some(false) => "Off".into(),
                    #[cfg(target_os = "macos")]
                    None if i == 11 => match self.login {
                        0 => "Off",
                        1 => "On",
                        2 => "Needs approval",
                        _ => "Unavailable",
                    }
                    .into(),
                    None if i == 10 => "Configure...".into(),
                    None if i == 4 => format!("{scale}x"),
                    None => ["Browse...", "Reset", "Import...", "Export..."][i - 5].into(),
                }
            };
            p.button(340, y, 150, &status);
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.describe_last(format!("{name}, {status}"));
            }
        }
        p.label(
            16,
            441,
            396,
            if cfg!(target_os = "macos") {
                "Tab to select, Enter to change, F1–F2, F4, F6–F12."
            } else {
                "Tab to select, Enter to change, F1–F2, F7–F8."
            },
            INK,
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
    pub(super) fn select_page(&mut self, page: usize) {
        #[cfg(target_os = "macos")]
        if page == 0 && !self.smoke {
            self.setup.login = unsafe { desktop_login(false) }
        }
        self.setup.page = page;
        self.setup.dragging = false;
        self.setup.option = 0;
        #[cfg(target_os = "macos")]
        if page == 2 && !self.setup.radio.busy {
            self.load_stations(None);
        }
        self.setup.redraw();
    }
    pub(crate) fn setup_click(&mut self, x: usize, y: usize) {
        if x < SIDE {
            if (9..9 + PAGES.len() * 32).contains(&y) {
                self.select_page((y - 9) / 32);
            }
            return;
        }
        let x = x - SIDE;
        if (440..464).contains(&y) && (418..496).contains(&x) {
            self.setup.display = None;
            return;
        }
        if self.setup.page == 1 {
            return self.audio_click(x, y);
        }
        #[cfg(target_os = "macos")]
        if self.setup.page == 2 {
            return self.radio_click(x, y);
        }
        if y >= 70 && (y - 70) % STEP < 24 && (15..490).contains(&x) {
            let i = (y - 70) / STEP;
            if i < self.setup.options().len() {
                self.setup.option = i;
                self.apply_option();
            }
        }
    }
    pub(super) fn option_key(&mut self, key: Key<&str>, repeat: bool) {
        use NamedKey::*;
        let count = self.setup.options().len();
        if count == 0 {
            return;
        }
        match key {
            Key::Named(Tab | ArrowDown) => self.setup.option = (self.setup.option + 1) % count,
            Key::Named(ArrowUp) => self.setup.option = (self.setup.option + count - 1) % count,
            Key::Named(Enter | Space) if !repeat => self.apply_option(),
            _ => {}
        }
    }
    fn apply_option(&mut self) {
        let i = self.setup.option;
        match self.setup.page {
            #[cfg(target_os = "macos")]
            6..=9 => return self.advanced_option(i),
            DISPLAY => {
                *self.view.display.flag(i) ^= true;
                if i == 3 {
                    self.reset_cursors();
                }
                self.redraw();
                return;
            }
            PLAYBACK if i == 5 => {
                self.view.display.eq_linked ^= true;
                self.resize();
                return;
            }
            PLAYBACK if i == 6 => {
                self.view.display.single_click ^= true;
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
            0 | 1 | 7 | 8 => self.preference(match i {
                0 => "s",
                1 => "r",
                7 => "i",
                _ => "e",
            }),
            _ => {
                match i {
                    2 => self.view.remaining ^= true,
                    3 => self.pin(),
                    4 => self.zoom(),
                    5 => self.pick_skin(),
                    6 => self.change_skin(None),
                    #[cfg(target_os = "macos")]
                    10 => self.file_types(),
                    #[cfg(target_os = "macos")]
                    11 if !self.smoke => {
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
                    9 => {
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

#[cfg(target_os = "macos")]
fn number(
    initial: usize,
    range: std::ops::RangeInclusive<usize>,
    dialog: unsafe extern "C" fn(*const std::ffi::c_char) -> *mut std::ffi::c_char,
) -> Option<usize> {
    match crate::macos::prompt::<String>(&initial.to_string(), dialog) {
        Ok(Some(text)) => match text.trim().parse().ok().filter(|n| range.contains(n)) {
            Some(n) => Some(n),
            None => {
                profile::warn(format!(
                    "Enter a whole number from {} to {}.",
                    range.start(),
                    range.end()
                ));
                None
            }
        },
        Ok(None) => None,
        Err(e) => {
            profile::warn(e);
            None
        }
    }
}

#[cfg(target_os = "macos")]
impl App {
    fn advanced_option(&mut self, i: usize) {
        let l = &mut self.setup.library;
        let d = &mut self.view.display;
        match self.setup.page {
            6 => match i {
                0 => l.enqueue ^= true,
                1 => l.whole_query ^= true,
                2 => l.single_from_playlist ^= true,
                3 => l.remember ^= true,
                4 => l.rescan ^= true,
                5 => l.bolt_about ^= true,
                6 => {
                    l.compact ^= true;
                    self.library.compact = l.compact;
                    self.library.redraw()
                }
                7 => {
                    l.resize = (l.resize + 1) % 3;
                    self.library.column_mode = l.resize;
                    self.library.redraw();
                }
                8 => self.library.reset_columns(),
                9 | 10 => {
                    self.scan_library(i == 9);
                    if self.library.scanning() {
                        macos::dispatch(Message::Mac("library".into(), 0.))
                    }
                }
                _ => {}
            },
            7 => match i {
                0 => {
                    if let Some(n) = number(d.snap_distance as usize, 1..=32, desktop_snap) {
                        d.snap_distance = n as u8
                    }
                }
                1 => d.clutter ^= true,
                2 => {
                    d.tips ^= true;
                    self.main_hover(false)
                }
                3 => d.marquee ^= true,
                4 => d.zero ^= true,
                5 => d.extensions ^= true,
                6 => {
                    d.font = (d.font + 1) % 4;
                    self.canvas.load_title_font(d.font)
                }
                7 if d.font == 0 => {
                    profile::warn("Select a desktop title font to change its size.")
                }
                7 => d.font_size = 8 + (d.font_size - 7) % 4,
                8 => {
                    d.menu_bar ^= true;
                    if !d.menu_bar {
                        d.hide_dock = false
                    }
                    self.shell_visibility()
                }
                9 => {
                    d.hide_dock ^= true;
                    if d.hide_dock {
                        d.menu_bar = true
                    }
                    self.shell_visibility()
                }
                10 => {
                    if self.skin_path.is_none() && !d.random_skin {
                        profile::warn("Choose a local skin first. Only its folder will be used.")
                    } else {
                        d.random_skin ^= true
                    }
                }
                _ => {}
            },
            8 => {
                if i == 0 {
                    self.manage_bookmarks()
                } else if let Err(e) = self.bookmark(i == 2) {
                    profile::warn(e)
                }
            }
            9 => match i {
                0 => {
                    if let Some(n) = number(l.limit(), 10..=10000, desktop_limit) {
                        l.station_limit = Some(n)
                    }
                }
                1 => {
                    unsafe extern "C" {
                        fn desktop_languages(
                            input: *const std::ffi::c_char,
                        ) -> *mut std::ffi::c_char;
                    }
                    match crate::macos::prompt::<String>(&l.languages, desktop_languages) {
                        Ok(Some(text)) if text.len() <= 512 && !text.contains(char::is_control) => {
                            l.languages = text.trim().into()
                        }
                        Ok(Some(_)) => {
                            profile::warn("Use up to 512 bytes of comma-separated language names.")
                        }
                        Err(e) => profile::warn(e),
                        _ => {}
                    }
                }
                2..=4 => l.disabled_sources[i - 2] ^= true,
                _ => {}
            },
            _ => {}
        }
        self.redraw();
    }
}
