use super::*;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn desktop_login(toggle: bool) -> i32;
    fn desktop_login_settings();
}
pub(super) const STEP: usize = 28;
const PAGES: &[(&str, NamedKey)] = &[
    ("General", NamedKey::F1),
    ("Audio", NamedKey::F2),
    #[cfg(target_os = "macos")]
    ("Radio directory", NamedKey::F4),
    #[cfg(target_os = "macos")]
    ("Video", NamedKey::F6),
    ("Display", NamedKey::F7),
    ("Playback", NamedKey::F8),
    #[cfg(target_os = "macos")]
    ("Library", NamedKey::F9),
    #[cfg(target_os = "macos")]
    ("Interface", NamedKey::F10),
    #[cfg(target_os = "macos")]
    ("Bookmarks", NamedKey::F11),
    #[cfg(target_os = "macos")]
    ("Radio filters", NamedKey::F12),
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
    "Player skin",
    "Skin Museum",
    "Automatic update checks",
    "Import settings (.toml)...",
    "Export settings (.toml)...",
    #[cfg(target_os = "macos")]
    "Global shortcuts",
    #[cfg(target_os = "macos")]
    "File types and document icons",
    #[cfg(target_os = "macos")]
    "Open at login",
];
fn checkbox(p: &mut Paint, y: usize, _name: &str, checked: bool) {
    let x = 468;
    let t = p.theme;
    p.rect(x, y + 2, 20, 20, t.edge);
    p.rect(x + 2, y + 4, 16, 16, t.bg);
    if checked {
        p.rect(x + 2, y + 4, 16, 16, t.accent);
        for i in 0..11 {
            let dy = if i < 4 { 10 + i } else { 17 - i };
            p.rect(x + 4 + i, y + dy, 2, 3, t.button_text(true));
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(tree) = p.access.as_deref_mut() {
        tree.checkbox(_name, checked, [15, y, 475, 24]);
    }
}

impl Setup {
    fn toggle_state(&self, i: usize, state: &State, view: &View) -> Option<bool> {
        let d = view.display;
        Some(match (self.page, i) {
            (0, 0) => view.restore_session,
            (0, 1) => view.resume_position,
            (0, 2) => view.remaining,
            (0, 3) => view.pinned,
            (0, 10) => view.global_shortcuts,
            #[cfg(target_os = "macos")]
            (0, 12) if matches!(self.login, 0 | 1) => self.login == 1,
            (DISPLAY, _) => *{ d }.flag(i),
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
            (7, 8..=10) => [d.menu_bar, !d.hide_dock, d.random_skin][i - 8],
            #[cfg(target_os = "macos")]
            (9, 2..=4) => !self.library.disabled_sources[i - 2],
            _ => return None,
        })
    }

    pub(super) fn page_key(&self, key: NamedKey) -> Option<usize> {
        if self.mods.control_key()
            && matches!(key, NamedKey::Tab | NamedKey::PageUp | NamedKey::PageDown)
        {
            let count = PAGES.len();
            let back = key == NamedKey::PageUp || (key == NamedKey::Tab && self.mods.shift_key());
            let step = if back { count - 1 } else { 1 };
            return Some((self.page + step) % count);
        }
        PAGES.iter().position(|&(_, shortcut)| shortcut == key)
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
        p.pixels.fill(p.theme.face);
        p.rect(7, 7, SIDE - 10, HEIGHT - 14, p.theme.bg);
        for (i, &(name, _)) in PAGES.iter().enumerate() {
            let y = 9 + i * 32;
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click(name, [9, y, SIDE - 14, 30]);
                if self.page == i {
                    tree.describe_last(format!("{name}, selected"));
                }
            }
            if i == self.page {
                p.rect(9, y, SIDE - 14, 30, p.theme.selected);
                p.rect(9, y, 3, 30, p.theme.accent);
            }
            p.label(
                15,
                y + 4,
                SIDE - 24,
                name,
                if i == self.page {
                    p.theme.selected_text
                } else {
                    p.theme.ink
                },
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
            p.theme.ink,
        );
        p.label(
            15,
            372,
            SIDE - 26,
            &format!("Page {} of {}", self.page + 1, PAGES.len()),
            p.theme.ink,
        );
        p.label(15, 400, SIDE - 26, "Ctrl+Tab cycles", p.theme.ink);
        p.label(15, 420, SIDE - 26, "Esc to close", p.theme.ink);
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
    fn render_page(&self, p: &mut Paint, state: &State, view: &View, scale: usize) {
        if self.page == 1 {
            return self.audio(p, state);
        }
        p.section(7, PAGES[self.page].0);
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
                8 => "Shift or Command selects files. Radio opens separately.",
                #[cfg(target_os = "macos")]
                9 => "Filters use the local cache. Downloads are always manual.",
                PLAYBACK => "Manual advance stops at the end of each track.",
                #[cfg(target_os = "macos")]
                3 => "Use the Video menu for size, audio tracks and subtitles.",
                _ => "Changes apply immediately and are saved on quit.",
            },
            p.theme.label,
        );
        for (i, name) in self.options().iter().enumerate() {
            let y = 70 + i * STEP;
            if self.focus == i {
                p.rect(10, y, 3, 24, p.theme.accent);
            }
            p.label(20, y, 310, name, p.theme.label);
            if let Some((labels, index)) = self.preset(i, state, view, scale) {
                choices::field(p, self.page, i, name, labels[index]);
                continue;
            }
            if self.page == 0 && matches!(i, 5 | 7) {
                let v = if i == 5 {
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
                (0, 6) => "Browse skins...".into(),
                (0, 8) => "Import...".into(),
                (0, 9) => "Export...".into(),
                #[cfg(target_os = "macos")]
                (0, 11) => "Configure...".into(),
                #[cfg(target_os = "macos")]
                (0, 12) => if self.login == 2 {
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
                #[cfg(target_os = "macos")]
                (7, 7) => {
                    p.label(217, y, 270, "Fixed by bitmap font", p.theme.label);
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
            441,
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
    pub(super) fn select_page(&mut self, page: usize) {
        #[cfg(target_os = "macos")]
        if page == 0 && !self.smoke {
            self.setup.login = unsafe { desktop_login(false) }
        }
        self.setup.dropdown = None;
        self.setup.page = page;
        self.setup.dragging = false;
        self.setup.focus = 0;
        #[cfg(target_os = "macos")]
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
            if (9..9 + PAGES.len() * 32).contains(&y) {
                self.select_page((y - 9) / 32);
            }
            return;
        }
        let x = x - SIDE;
        if (440..464).contains(&y) && (418..496).contains(&x) {
            self.setup.close();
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
            0 | 1 | 8 | 9 => self.preference(match i {
                0 => "s",
                1 => "r",
                8 => "i",
                _ => "e",
            }),
            _ => {
                match i {
                    2 => self.view.remaining ^= true,
                    3 => self.pin(),
                    5 | 7 => self.open_dropdown(i),
                    6 => {
                        let _ = self.proxy.send_event(Message::OpenMuseum);
                    }
                    #[cfg(target_os = "macos")]
                    11 => self.file_types(),
                    #[cfg(target_os = "macos")]
                    12 if !self.smoke => {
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
                    10 => {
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
    for (i, &(_, key)) in PAGES.iter().enumerate() {
        assert_eq!(settings.page_key(key), Some(i));
    }
    assert_eq!(settings.page_key(F5), None);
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
