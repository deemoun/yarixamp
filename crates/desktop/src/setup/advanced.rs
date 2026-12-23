use super::*;

unsafe extern "C" {
    fn desktop_snap(input: *const std::ffi::c_char) -> *mut std::ffi::c_char;
    fn desktop_limit(input: *const std::ffi::c_char) -> *mut std::ffi::c_char;
}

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

impl App {
    pub(super) fn advanced_choice(&mut self, row: usize, index: usize) {
        match (self.setup.page, row) {
            (6, 0) => self.setup.library.enqueue = index == 1,
            (6, 5) => self.setup.library.bolt_library = index == 1,
            (6, 7) => {
                self.setup.library.resize = index as u8;
                self.library.column_mode = self.setup.library.resize;
                self.library.redraw();
            }
            (7, 6) => {
                self.view.display.font = index as u8;
                self.canvas.load_title_font(self.view.display.font);
            }
            (7, 7) => self.view.display.font_size = 8 + index as u8,
            _ => unreachable!(),
        }
        self.redraw();
    }

    pub(super) fn advanced_option(&mut self, i: usize) {
        let l = &mut self.setup.library;
        let d = &mut self.view.display;
        match self.setup.page {
            6 => match i {
                1 => l.whole_query ^= true,
                2 => l.single_from_playlist ^= true,
                3 => l.remember ^= true,
                4 => l.rescan ^= true,
                6 => {
                    l.compact ^= true;
                    self.library.compact = l.compact;
                    self.library.redraw()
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
                    if self.canvas.selection().is_none() && !d.random_skin {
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
