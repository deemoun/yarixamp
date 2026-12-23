use super::*;

const PAGES: &[&str] = &[
    "General",
    "Audio",
    "Import from Swift",
    #[cfg(target_os = "macos")]
    "Radio directory",
    #[cfg(target_os = "macos")]
    "Video",
    "Display",
    "Playback",
];
pub(super) const DISPLAY: usize = if cfg!(target_os = "macos") { 5 } else { 3 };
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
];
const PLAY: &[&str] = &[
    "Shuffle",
    "Repeat playlist",
    "Manual playlist advance",
    "Enable equalizer",
    "Load EQ preset by genre",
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
];
const IMPORT: &[&str] = &[
    "Bookmarks",
    "Playlist",
    "Player settings",
    "EQ presets",
    #[cfg(target_os = "macos")]
    "Radio bookmarks",
];

impl Setup {
    fn options(&self) -> &'static [&'static str] {
        match self.page {
            0 => GENERAL,
            2 => IMPORT,
            DISPLAY => LOOK,
            PLAYBACK => PLAY,
            #[cfg(target_os = "macos")]
            4 => VIDEO,
            _ => &[],
        }
    }
    pub(super) fn render(&self, p: &mut Paint, state: &State, view: &View, scale: usize) {
        p.pixels.fill(FACE);
        p.rect(7, 7, SIDE - 10, HEIGHT - 14, WHITE);
        for (i, name) in PAGES.iter().enumerate() {
            let y = 9 + i * 32;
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
        let p = &mut Paint {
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
        if self.page == 3 {
            return self.radio.render(p);
        }
        p.label(
            16,
            36,
            470,
            match self.page {
                2 => "Choose what to copy. Your Swift profile stays unchanged.",
                PLAYBACK => "Manual advance stops at the end of each track.",
                #[cfg(target_os = "macos")]
                4 => "Use the Video menu for size, audio tracks and subtitles.",
                _ => "Changes apply immediately and are saved on quit.",
            },
            INK,
        );
        for (i, name) in self.options().iter().enumerate() {
            let y = 70 + i * 35;
            if self.option == i {
                p.rect(10, y, 3, 24, BLUE);
            }
            p.label(20, y, 310, name, INK);
            let status = if self.page != 0 && self.page != 2 {
                let on = match self.page {
                    DISPLAY => *{ view.display }.flag(i),
                    PLAYBACK => [
                        state.shuffle,
                        state.repeat,
                        state.manual,
                        state.eq,
                        state.auto_eq,
                    ][i],
                    #[cfg(target_os = "macos")]
                    4 => *{ view.video }.flag(i),
                    _ => false,
                };
                if on {
                    "On".to_owned()
                } else {
                    "Off".to_owned()
                }
            } else if self.page == 2 {
                "Import...".to_owned()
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
                    None if i == 4 => format!("{scale}x"),
                    None => ["Browse...", "Reset", "Import...", "Export..."][i - 5].into(),
                }
            };
            p.button(340, y, 150, &status);
        }
        p.label(
            16,
            441,
            396,
            if cfg!(target_os = "macos") {
                "Tab to select, Enter to change, F1–F4, F6–F8."
            } else {
                "Tab to select, Enter to change, F1–F3, F7–F8."
            },
            INK,
        );
    }
}

impl App {
    pub(super) fn select_page(&mut self, page: usize) {
        self.setup.page = page;
        self.setup.dragging = false;
        self.setup.option = 0;
        #[cfg(target_os = "macos")]
        if page == 3 && !self.setup.radio.busy {
            self.load_stations(None);
        }
        self.setup.redraw();
    }
    pub(super) fn setup_click(&mut self, x: usize, y: usize) {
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
        if self.setup.page == 3 {
            return self.radio_click(x, y);
        }
        if y >= 70 && (y - 70) % 35 < 24 && (15..490).contains(&x) {
            let i = (y - 70) / 35;
            if i < self.setup.options().len() {
                self.setup.option = i;
                self.apply_option();
            }
        }
    }
    pub(super) fn option_key(&mut self, key: Key<&str>, repeat: bool) {
        use NamedKey::*;
        let count = self.setup.options().len();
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
            DISPLAY => {
                *self.view.display.flag(i) ^= true;
                if i == 3 {
                    self.reset_cursors();
                }
                self.redraw();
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
            4 => {
                *self.view.video.flag(i) ^= true;
                self.refresh_movie_options(i);
                return;
            }
            _ => {}
        }
        let result = if self.setup.page == 2 {
            if i == 3 {
                return self.select_preset(presets::IMPORT);
            }
            self.import_swift(["bookmarks", "playlist", "settings", "", "stations"][i])
        } else {
            match i {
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
                        9 => {
                            self.view.global_shortcuts ^= true;
                            self.register_shortcuts();
                        }
                        _ => {}
                    }
                    Ok(())
                }
            }
        };
        if let Err(e) = result {
            profile::warn(e);
        }
        self.redraw();
    }
}
