use super::*;
use render::{FOOT, SIDE, TOP};
use winit::event::Ime;
impl Browser {
    pub fn blink(&mut self, el: &ActiveEventLoop) {
        if let Some(d) = &self.display {
            self.caret
                .blink(d, el, self.caret.focused && !self.select_text);
        }
    }
    pub(super) fn can_clear(&self) -> bool {
        !self.filter.search.is_empty()
            || self.filter.artist.is_some()
            || self.filter.album.is_some()
    }
    fn focus_search(&mut self) {
        self.select_text = !self.filter.search.is_empty();
        self.caret.reset();
    }
    fn clear_search(&mut self) {
        self.filter.search.clear();
        self.filter.artist = None;
        self.filter.album = None;
        self.edit("");
    }
    pub fn side_len(&self) -> usize {
        self.plugin_sources.len()
            + self.data.folders.len()
            + self.data.views.len()
            + 3
            + self.data.playlists.len()
            + usize::from(!self.data.playlists.is_empty())
    }
    fn select(&mut self, n: usize, toggle: bool, extend: bool, rows: Option<usize>) {
        if n >= self.hits.len() {
            return;
        }
        self.focus = n;
        if self.job.is_none() {
            self.status.clear();
        }
        if !toggle {
            self.selected.clear()
        }
        if extend {
            self.selected
                .extend(n.min(self.anchor)..=n.max(self.anchor));
        } else {
            self.anchor = n;
            if !self.selected.insert(n) {
                self.selected.remove(&n);
            }
        }
        if let Some(rows) = rows {
            self.scroll.reveal(n, rows);
        }
        self.select_text = false;
        self.caret.focused = false;
    }
    fn edit(&mut self, text: &str) {
        if self.select_text {
            self.filter.search.clear();
        }
        self.select_text = false;
        self.caret.reset();
        let q = &mut self.filter.search;
        q.extend(
            text.chars()
                .filter(|c| !c.is_control())
                .take(512usize.saturating_sub(q.chars().count())),
        );
        if self.job.is_none() {
            self.status.clear()
        }
    }
}
impl App {
    pub fn open_library(&mut self, el: &ActiveEventLoop) {
        if let Some(d) = &self.library.display {
            d.window.set_minimized(false);
            d.window.focus_window();
            return;
        }
        if self.profile.is_none() {
            profile::warn("Media library requires a writable desktop profile.");
            return;
        }
        if self.library.font.is_none() {
            self.library.font = crate::controls::font();
        }
        if self.library.font.is_none() {
            profile::warn("No supported system font found.");
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("YarixAmp Media Library")
            .with_resizable(true);
        let d = self.panel(el, attrs, (920, 510), "library");
        d.window.set_ime_allowed(true);
        self.library.display = Some(d);
        self.library.compact = self.setup.library.compact;
        if self.smoke && self.files.len() == 1 && self.files[0].is_dir() {
            let folder = std::path::absolute(self.files.pop().unwrap()).unwrap();
            self.library_job(Job::Scan(vec![folder]));
        } else {
            self.library_job(Job::Open);
        }
    }
    pub(super) fn library_play(&mut self, replace: bool, all: bool) {
        self.play_from_library(replace, all, None)
    }
    pub(super) fn play_from_library(&mut self, replace: bool, all: bool, start: Option<usize>) {
        if self.view.editor.busy {
            profile::warn("Wait for the playlist import to finish.");
            return;
        }
        // Reuse an unchanged whole-query queue, including its stable shuffle IDs.
        if let Some(i) = start
            && self
                .library
                .queued_hits
                .upgrade()
                .is_some_and(|rows| Arc::ptr_eq(&rows, &self.view.editor.list.rows))
        {
            self.view.editor.list.select(i, false, false);
            self.reveal_focus();
            return self.play_row(i);
        }
        let tracks = self.library.tracks(all);
        #[cfg(target_os = "macos")]
        if tracks.iter().any(|r| {
            crate::plugins::decoder::lookup(&r.track.path).is_some_and(|d| d.tool.is_some())
        }) {
            self.view.editor.busy = true;
            self.redraw();
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                let (rows, start) =
                    match crate::plugins::decoder::expand(tracks, start, &crate::offline::helper())
                    {
                        Ok((rows, idx)) => (Ok(rows), idx),
                        Err(e) => (Err(e.to_string()), None),
                    };
                let _ = proxy.send_event(Message::Loaded(rows, replace, start));
            });
            return;
        }
        if !tracks.is_empty() {
            let index = start.or_else(|| (replace && tracks.len() == 1).then_some(0));
            self.insert_tracks(tracks, replace, index);
            if all && replace {
                self.library.queued_hits = Arc::downgrade(&self.view.editor.list.rows);
            }
        }
    }
    fn forget(&mut self) {
        let b = &self.library;
        let (job, msg) = if let Some(f) = &b.filter.folder {
            (
                Job::Forget(f.clone()),
                format!(
                    "Remove {f} from the library? Audio files and the playback queue will stay unchanged."
                ),
            )
        } else if let Some(id) = &b.filter.playlist {
            (
                Job::DeletePlaylist(id.clone()),
                "Remove this library playlist? Audio files will stay unchanged.".into(),
            )
        } else if let Some(v) = b.filter.active(&b.data) {
            (
                Job::Delete(v.id.clone()),
                format!(
                    "Delete the smart view “{}”? Media files will stay unchanged.",
                    v.name
                ),
            )
        } else {
            return;
        };
        if rfd::MessageDialog::new()
            .set_title("YarixAmp Media Library")
            .set_description(msg)
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show()
            == rfd::MessageDialogResult::Ok
        {
            self.library_job(job);
        }
    }

    #[cfg(target_os = "macos")]
    pub fn access_library(&mut self, x: usize, y: usize) {
        let Some(d) = &self.library.display else {
            return;
        };
        let size = d.window.inner_size().to_logical::<u32>(d.panel_dpi());
        let (w, h) = (size.width.max(640) as usize, size.height.max(200) as usize);
        self.library.last = None;
        self.library_click(x, y, w, h, (h - TOP - FOOT) / self.library.row_height());
    }
    fn paint_library_selection(&mut self) {
        if self.stacked {
            self.library.redraw();
        } else {
            self.library.present(&self.canvas);
        }
    }
    fn library_click(&mut self, x: usize, y: usize, w: usize, h: usize, rows: usize) {
        if (8..32).contains(&y) && (w - 153..w - 73).contains(&x) {
            #[cfg(target_os = "macos")]
            return self.open_servers();
            #[cfg(not(target_os = "macos"))]
            return self.library_info();
        }
        let b = &mut self.library;
        b.select_text = false;
        b.caret.focused = false;
        if (TOP..h - FOOT).contains(&y) && x >= SIDE {
            if x >= w - 12 {
                b.drag_scroll = true;
                b.scroll
                    .set((y - TOP) * b.hits.len().saturating_sub(rows) / (h - FOOT - TOP - 1));
                return b.redraw();
            }
            let n = b.scroll.at(y - TOP, b.row_height());
            if n >= b.hits.len() {
                return b.redraw();
            }
            let double = b
                .last
                .is_some_and(|(j, t)| n == j && t.elapsed().as_millis() < 400);
            let ctrl = b.mods.control_key() || b.mods.super_key();
            let shift = b.mods.shift_key();
            if double && !ctrl && !shift && b.selected.len() == 1 && b.selected.contains(&n) {
                b.last = None;
                return self.activate_library(false);
            }
            b.select(n, ctrl, shift, None);
            b.last = (!double).then(|| (n, std::time::Instant::now()));
            self.paint_library_selection();
            if double {
                self.activate_library(false);
            }
            return;
        }
        b.redraw();
        let rect = render::search_rect(w);
        if (8..32).contains(&y) {
            if (7..95).contains(&x) && b.job.is_none() {
                self.scan_library(true)
            } else if (99..171).contains(&x) {
                if let Some(cancel) = &b.job {
                    cancel.store(true, Ordering::Relaxed);
                    b.dropped.clear();
                } else {
                    self.library_job(Job::Scan(vec![]))
                }
            } else if (rect[0]..rect[0] + rect[2]).contains(&x) {
                if b.can_clear() && x >= controls::clear_rect(rect)[0] {
                    b.clear_search();
                    self.search();
                } else {
                    b.focus_search();
                }
            } else if (w - 68..w - 7).contains(&x) && b.job.is_none() {
                let mut q = b.filter.search.clone();
                if q.is_empty()
                    && let Some(view) = b.filter.active(&b.data)
                {
                    q = view.query.clone();
                }
                let view = SavedView {
                    id: String::new(),
                    name: q.clone(),
                    query: q,
                    artist_album_browser: false,
                };
                #[cfg(target_os = "macos")]
                self.edit_view(view);
                #[cfg(not(target_os = "macos"))]
                self.library_job(Job::Save(view));
            }
        } else if (h - FOOT + 6..h - FOOT + 30).contains(&y) {
            #[cfg(target_os = "macos")]
            if w >= 700 && (w - 109..w - 9).contains(&x) {
                return macos::dispatch(Message::Mac("library-settings".into(), 0.));
            }
            if x < SIDE && b.job.is_none() {
                #[cfg(target_os = "macos")]
                if let Some(view) = b.filter.active(&b.data) {
                    if view.built_in() {
                        if view.artist_album_browser && (7..171).contains(&x) {
                            return self.browse_view();
                        }
                        return;
                    }
                    if (7..53).contains(&x) {
                        let view = view.clone();
                        return self.edit_view(view);
                    }
                    if (55..120).contains(&x) && view.artist_album_browser {
                        return self.browse_view();
                    }
                    if !(122..172).contains(&x) {
                        return;
                    }
                }
                self.forget()
            } else if (SIDE..SIDE + 408).contains(&x) {
                let i = (x - SIDE) / 102;
                self.library_play(i.is_multiple_of(2), i >= 2);
            }
        } else if (42..h - FOOT).contains(&y) && x < SIDE {
            let i = b.sidebar.at(y - 42, b.row_height());
            let first = b.side_len() - b.plugin_sources.len();
            if i >= first {
                #[cfg(target_os = "macos")]
                if let Some((token, title)) = b.plugin_sources.get(i - first).cloned() {
                    self.plugin_source(token, title)
                }
                return;
            }
            let n = b.data.folders.len();
            let end = n + 3 + b.data.views.len();
            let mut view = None;
            let mut playlist = None;
            if i == 0 {
                b.filter.folder = None;
                b.filter.search.clear();
            } else if (2..n + 2).contains(&i) {
                b.filter.folder = Some(b.data.folders[i - 2].clone());
                b.filter.search.clear();
            } else if i >= n + 3 && i < end {
                view = Some(b.data.views[i - n - 3].id.clone());
                b.filter.search.clear();
                b.filter.folder = None;
            } else if i > end && i < b.side_len() {
                playlist = Some(b.data.playlists[i - end - 1].id.clone());
                b.filter.folder = None;
                b.filter.search.clear();
            } else {
                return;
            }
            b.filter.view = view;
            b.filter.artist = None;
            b.filter.album = None;
            b.filter.playlist = playlist;
            if b.job.is_none() {
                b.status = b.filter.folder.clone().unwrap_or_default();
            }
            self.search()
        } else if (42..TOP).contains(&y)
            && let Some(i) = b
                .columns(w)
                .windows(2)
                .position(|v| (v[0]..v[1]).contains(&x))
        {
            let edges = b.columns(w);
            if cfg!(target_os = "macos")
                && let Some(edge) = (1..6).find(|&k| edges[k].abs_diff(x) <= 5)
            {
                b.resize = Some((edge, edges));
                return;
            }
            b.filter.reverse = b.filter.column == i && !b.filter.reverse;
            b.filter.column = i;
            self.search()
        }
    }

    pub fn library_event(&mut self, event: WindowEvent) {
        let b = &mut self.library;
        let row_height = b.row_height();
        let d = b.display.as_mut().unwrap();
        let dpi = d.panel_dpi();
        let size = d.window.inner_size().to_logical::<u32>(dpi);
        let (w, h) = (size.width.max(640) as usize, size.height.max(200) as usize);
        let rows = (h - TOP - FOOT) / row_height;
        let pos = d.cursor.to_logical::<f64>(dpi);
        let (x, y) = (pos.x as usize, pos.y as usize);
        let ctrl = b.mods.control_key() || b.mods.super_key();
        match event {
            WindowEvent::Occluded(hidden) => d.hidden = hidden,
            WindowEvent::RedrawRequested => return b.present(&self.canvas),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                b.scroll.limit(b.hits.len().saturating_sub(rows));
                b.sidebar
                    .limit(b.side_len().saturating_sub((h - 42 - FOOT) / row_height));
            }
            WindowEvent::CloseRequested => {
                b.display = None;
                b.mods = Default::default();
                b.last = None;
                b.resize = None;
                b.drag_scroll = false;
                if !self.setup.library.remember {
                    b.filter = Filter::default();
                }
            }
            WindowEvent::Focused(false) => {
                b.resize = None;
                b.mods = Default::default();
                b.drag_scroll = false;
            }
            WindowEvent::ModifiersChanged(m) => b.mods = m.state(),
            WindowEvent::CursorMoved { position, .. } => {
                d.cursor = position;
                if let Some((edge, cols)) = b.resize {
                    b.resize_column(
                        edge,
                        cols,
                        position.to_logical::<f64>(dpi).x as usize,
                        self.setup.library.resize,
                    );
                    return b.redraw();
                }
                if !b.drag_scroll {
                    return;
                }
                let offset = (position.to_logical::<f64>(dpi).y as usize).saturating_sub(TOP);
                let range = h - FOOT - TOP - 1;
                b.scroll
                    .set(offset.min(range) * b.hits.len().saturating_sub(rows) / range);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let moved = if x < SIDE {
                    let max = b.side_len().saturating_sub((h - 42 - FOOT) / row_height);
                    b.sidebar.wheel(delta, dpi, row_height, 3, max)
                } else {
                    b.scroll
                        .wheel(delta, dpi, row_height, 3, b.hits.len().saturating_sub(rows))
                };
                if !moved {
                    return;
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => return self.library_click(x, y, w, h, rows),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                b.drag_scroll = false;
                b.resize = None;
                return;
            }
            WindowEvent::DroppedFile(path) => b.dropped.push(path),
            WindowEvent::Ime(Ime::Commit(text)) => {
                b.edit(&text);
                self.search()
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                use NamedKey::*;
                let last = b.hits.len().saturating_sub(1);
                match event.logical_key.as_ref() {
                    Key::Named(Escape) if b.filter.search.is_empty() => {
                        return self.library_event(WindowEvent::CloseRequested);
                    }
                    Key::Named(Escape | Backspace | Delete) => {
                        if b.select_text || event.logical_key != Key::Named(Backspace) {
                            b.filter.search.clear();
                        } else {
                            b.filter.search.pop();
                        }
                        b.edit("");
                        self.search()
                    }
                    Key::Named(Enter) if !event.repeat => self.activate_library(ctrl),
                    Key::Named(F2) if !event.repeat => self.library_info(),
                    Key::Named(F5) if !event.repeat => self.library_job(Job::Scan(vec![])),
                    Key::Named(k @ (ArrowUp | ArrowDown | Home | End | PageUp | PageDown)) => {
                        let n = match k {
                            ArrowUp => b.focus.saturating_sub(1),
                            ArrowDown => b.focus + 1,
                            PageUp => b.focus.saturating_sub(rows),
                            PageDown => b.focus + rows,
                            Home => 0,
                            _ => last,
                        };
                        b.last = None;
                        b.select(n.min(last), false, b.mods.shift_key(), Some(rows));
                        return self.paint_library_selection();
                    }
                    Key::Character("a" | "A") if ctrl => {
                        b.selected.extend(0..b.hits.len());
                    }
                    Key::Character("f" | "F") if ctrl => b.focus_search(),
                    Key::Character("w" | "W") if ctrl => {
                        return self.library_event(WindowEvent::CloseRequested);
                    }
                    Key::Character(s) if !ctrl => {
                        b.edit(s);
                        self.search()
                    }
                    Key::Named(Space) if !ctrl => {
                        b.edit(" ");
                        self.search()
                    }
                    _ => return,
                }
            }
            _ => return,
        }
        self.library.redraw()
    }
}

#[test]
fn selection_keyboard_and_search_replacement() {
    let mut browser = Browser {
        hits: (0..20).collect(),
        ..Default::default()
    };
    browser.select(2, false, false, Some(5));
    browser.select(8, false, true, Some(5));
    browser.select(4, true, false, Some(5));
    assert_eq!(browser.selected, BTreeSet::from([2, 3, 5, 6, 7, 8]));
    assert_eq!(browser.scroll.row(), 4);
    browser.edit("first");
    browser.focus_search();
    browser.edit("Новый запрос");
    assert_eq!(browser.filter.search, "Новый запрос");
    browser.filter.search.clear();
    browser.filter.album = Some("Album".into());
    assert!(browser.can_clear());
    browser.clear_search();
    assert!(!browser.can_clear() && browser.caret.focused && !browser.select_text);
}
