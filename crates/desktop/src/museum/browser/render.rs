use super::*;
impl State {
    pub(super) fn render(&self, p: &mut Paint, active: Option<&Path>, busy: bool) {
        let t = p.theme;
        p.pixels.fill(t.face);
        let [x, y, w, h] = self.bounds(self.focus);
        p.rect(x - 2, y - 2, w + 4, h + 4, t.highlight);
        self.caret.draw(
            p,
            rect(0),
            ["Search skins", "Search skins by name or keyword"],
            &self.input,
            self.selected,
            self.visible(CLEAR),
        );
        for (i, title, primary) in [
            (SEARCH, "Classic online", matches!(self.mode, Mode::Classic)),
            (MODERN, "WAL online", matches!(self.mode, Mode::Modern(_))),
            (INSTALLED, "Installed", !self.mode.online()),
            (PREV, "Previous", false),
            (NEXT, "Next", false),
        ] {
            let [x, y, w, _] = rect(i);
            if !self.visible(i) {
                continue;
            }
            p.action(x, y, w, title, primary);
        }
        let hint = if matches!(self.mode, Mode::Modern(_)) {
            "WAL   /   Adapted previews from unrated archives. Custom layouts and scripts are disabled."
        } else if self.mode.online() {
            "Online   /   Click a preview to enlarge it. Choose Installed to return offline."
        } else {
            "Offline   /   Classic sends your search. WAL downloads unrated archives for previews."
        };
        p.label(13, 44, W - 26, hint, t.label);
        for (i, e) in self.entries.iter().enumerate() {
            if !self.visible(i + FIRST) {
                continue;
            }
            let [x, y, w, h] = self.bounds(i + FIRST);
            let current = e.path.as_deref() == active;
            p.rect(x, y, w, h, t.bg);
            if current {
                p.rect(x, y, w, 3, t.accent);
            }
            p.label(
                x + 8,
                y + 3,
                w - 16,
                &e.name,
                if current { t.accent } else { t.ink },
            );
            match &self.images[i] {
                Some(Some(img)) => {
                    let (width, height) = if self.zoom.is_some() {
                        (330, 418)
                    } else {
                        (140, 178)
                    };
                    thumbnail(p, x + (w - width) / 2, y + 24, width, height, img);
                    #[cfg(target_os = "macos")]
                    if let Some(tree) = p.access.as_deref_mut() {
                        tree.click(&format!("Toggle preview of {}", e.name), [x, y, w, h - 30]);
                    }
                }
                Some(None) => p.label(x + 55, y + 102, 160, "Preview unavailable", t.ink),
                None => p.label(x + 72, y + 102, 160, "Loading…", t.ink),
            }
            let action =
                if e.wal.is_some() && !e.installed() && !matches!(self.images[i], Some(Some(_))) {
                    if self.images[i].is_none() {
                        "Loading…"
                    } else {
                        "Unavailable"
                    }
                } else if current {
                    "Active"
                } else if e.installed() {
                    "Apply"
                } else {
                    "Install & apply"
                };
            let remove = e.removable();
            p.action(
                x + 6,
                y + h - 29,
                if remove { w - 94 } else { w - 12 },
                action,
                current,
            );
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.describe_last(format!("{action} {}", e.name));
            }
            if remove {
                p.button(x + w - 82, y + h - 29, 76, "Delete");
                #[cfg(target_os = "macos")]
                if let Some(tree) = p.access.as_deref_mut() {
                    tree.describe_last(format!("Delete {}", e.name));
                }
            }
        }
        if !self.mode.online()
            && self.entries.len() == 1
            && self.query.is_empty()
            && self.offset == 0
        {
            p.sized_label(20., 275, 134, 430, "Discover Winamp skins", t.accent);
            p.label(
                275,
                171,
                430,
                "Choose Classic online or WAL online to browse.",
                t.label,
            );
            p.label(
                275,
                194,
                430,
                "You can also type a name or style before connecting.",
                t.label,
            );
            p.label(
                275,
                228,
                430,
                "Installed skins stay available offline.",
                t.label,
            );
        }
        if self.entries.is_empty() {
            let hint = self.error.as_deref().unwrap_or(if self.loading {
                "Loading skins…"
            } else {
                "No matching skins. Try a different search."
            });
            p.rect(12, 76, W - 24, 480, t.bg);
            p.sized_label(18., 36, 267, W - 72, hint, t.ink);
        }
        let status = if busy {
            "Installing skin…".to_owned()
        } else if self.zoom.is_some() {
            "Click the preview or press Esc to return".into()
        } else if self.loading {
            "Loading…".into()
        } else {
            format!(
                "Page {}   ·   {}   ·   Enter to search, Tab to navigate",
                self.offset / PAGE + 1,
                if self.mode.online() {
                    "Online"
                } else {
                    "Offline"
                }
            )
        };
        p.label(145, 567, 452, &status, t.label);
    }
}
fn thumbnail(p: &mut Paint, x: usize, y: usize, width: usize, height: usize, img: &RgbImage) {
    let (w, h) = (p.px(width), p.px(height));
    let (left, top) = (p.px(x), p.px(y));
    for dy in 0..h.min((p.pixels.len() / p.width).saturating_sub(top)) {
        for dx in 0..w.min(p.width.saturating_sub(left)) {
            let [r, g, b] = img
                .get_pixel(
                    (dx * img.width() as usize / w) as u32,
                    (dy * img.height() as usize / h) as u32,
                )
                .0;
            p.pixels[(top + dy) * p.width + left + dx] = u32::from_be_bytes([0, r, g, b]);
        }
    }
}

#[test]
fn installed_preview() {
    let Some(font) = controls::font() else { return };
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join("Museum - Test - 0123456789abcdef0123456789abcdef.wsz");
    std::fs::write(
        path,
        include_bytes!("../../../../../resources/Afterglow.wsz"),
    )
    .unwrap();
    let entries = catalog::installed(dir.path()).unwrap();
    let state = State {
        images: std::array::from_fn(|i| entries.get(i).map(Entry::preview)),
        entries,
        ..Default::default()
    };
    controls::panel_preview("museum", crate::Canvas::preview().theme, &font, W, H, |p| {
        state.render(p, None, false)
    });
}

#[test]
fn search_caret_and_clear() {
    let Some(font) = controls::font() else { return };
    let mut state = State::default();
    let now = std::time::Instant::now();
    assert!(!state.visible(CLEAR));
    state.type_text("WWWW Широкий поиск синего скина WWWWWWWW Я");
    let next = state.caret.tick(now, true).unwrap();
    assert!(state.caret.visible && state.visible(CLEAR));
    let [x, _, w, _] = state.bounds(0);
    assert_eq!(x + w, rect(CLEAR)[0]);
    controls::panel_preview(
        "museum-search",
        crate::Canvas::preview().theme,
        &font,
        W,
        H,
        |p| {
            state.render(p, None, false);
            let (tail, advance) = p.visible_query(&state.input, w - 16);
            assert!(tail.len() < state.input.len() && tail.ends_with(" Я"));
            let caret = x + 7 + advance;
            assert!(caret + 2 < rect(CLEAR)[0]);
            assert_eq!(p.pixels[p.px(24) * p.width + p.px(caret)], p.theme.accent);
        },
    );
    state.caret.tick(next, true);
    assert!(!state.caret.visible);
    state.type_text("!");
    state.caret.tick(next, true);
    assert!(state.caret.visible);
    assert_eq!(state.caret.tick(next, false), None);
    assert!(!state.caret.visible);
    state.focus = CLEAR;
    state.clear_search();
    assert!(state.input.is_empty() && !state.visible(CLEAR));
    assert_eq!(state.focus, 0);
}
