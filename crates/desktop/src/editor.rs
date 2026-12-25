use super::*;
use crate::list::{self, List};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::keyboard::ModifiersState;
use yarixamp_core::queue::Edit;

enum Jump {
    First,
    Previous,
    Next,
}

pub enum Dialog {
    Menu(usize),
    Jump(String),
    #[cfg(not(target_os = "macos"))]
    Tags {
        index: usize,
        title: String,
        artist: String,
        field: usize,
        replace: bool,
    },
}
#[derive(Default)]
pub struct Editor {
    pub list: List,
    pub dialog: Option<Dialog>,
    pub marker: Option<usize>,
    pub track_menu: bool,
    pub busy: bool,
    pub append_drop: bool,
    pub mods: ModifiersState,
    last: Option<(u64, Instant)>,
    pub opening: Option<(u64, String)>,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    #[cfg(target_os = "macos")]
    PluginMenu,
    Bookmark,
    Add,
    Folder,
    Remove,
    Crop,
    Clear,
    All,
    None,
    Invert,
    Up,
    Down,
    Sort,
    Reverse,
    Unique,
    Jump,
    Tags,
    Open,
    Save,
}
pub const MENUS: [&[(&str, Action)]; 5] = [
    &[("ADD FILES", Action::Add), ("ADD FOLDER", Action::Folder)],
    &[
        ("REMOVE SELECTED", Action::Remove),
        ("KEEP SELECTED", Action::Crop),
        ("REMOVE DUPLICATES", Action::Unique),
        ("CLEAR LIST", Action::Clear),
    ],
    &[
        ("SELECT ALL", Action::All),
        ("SELECT NONE", Action::None),
        ("INVERT SELECTION", Action::Invert),
    ],
    &[
        ("JUMP TO TRACK", Action::Jump),
        #[cfg(target_os = "macos")]
        ("FILE INFO / TAGS", Action::Tags),
        #[cfg(not(target_os = "macos"))]
        ("EDIT TITLE / ARTIST", Action::Tags),
        ("BOOKMARK SELECTED", Action::Bookmark),
        ("MOVE UP", Action::Up),
        ("MOVE DOWN", Action::Down),
        ("SORT BY TITLE", Action::Sort),
        ("REVERSE LIST", Action::Reverse),
        #[cfg(target_os = "macos")]
        ("PLUG-IN ACTIONS...", Action::PluginMenu),
    ],
    &[
        ("OPEN PLAYLIST", Action::Open),
        ("SAVE PLAYLIST", Action::Save),
    ],
];
pub fn menu_rect(n: usize, w: usize, h: usize) -> (usize, usize) {
    (
        if n == 4 { w - 134 } else { 10 + n * 29 },
        h.saturating_sub(34 + MENUS[n].len() * 12).max(2),
    )
}
fn alert(msg: impl ToString) {
    rfd::MessageDialog::new()
        .set_title("YarixAmp Playlist")
        .set_description(msg.to_string())
        .show();
}
impl App {
    pub fn open(&mut self) {
        self.pick_files(true)
    }
    fn pick_files(&mut self, replace: bool) {
        if let Some(paths) = rfd::FileDialog::new()
            .set_title("Open media or playlist")
            .add_filter(
                "Media and playlists",
                &crate::list::extensions()
                    .into_iter()
                    .chain(["m3u", "m3u8", "pls", "cue", "xspf"].map(String::from))
                    .collect::<Vec<_>>(),
            )
            .pick_files()
        {
            self.import(paths, replace);
        }
    }
    pub fn import(&mut self, mut paths: Vec<PathBuf>, replace: bool) {
        if self.view.editor.busy {
            alert("Wait for the current import to finish.");
            return;
        }
        self.view.editor.busy = true;
        self.redraw();
        let proxy = self.proxy.clone();
        let sort = self.view.display.sort;
        std::thread::spawn(move || {
            if sort {
                paths.sort_by_cached_key(|path| path.to_string_lossy().to_lowercase());
            }
            let rows = list::load(paths).map_err(|e| e.to_string());
            let _ = proxy.send_event(Message::Loaded(rows, replace, None));
        });
    }
    pub fn imported(&mut self, result: Result<Vec<Arc<list::Row>>, String>, replace: bool) {
        self.view.editor.busy = false;
        match result {
            Ok(rows) => self.insert_tracks(rows, replace, None),
            Err(e) if self.smoke => panic!("{e}"),
            Err(e) => alert(e),
        }
        self.redraw();
    }
    pub(crate) fn insert_tracks(
        &mut self,
        rows: Vec<Arc<list::Row>>,
        replace: bool,
        start: Option<usize>,
    ) {
        self.finish_drag();
        let ed = &mut self.view.editor;
        ed.dialog = None;
        ed.marker = None;
        ed.last = None;
        self.view.pressed = None;
        ed.list.insert(rows, replace);
        if let Some(index) = start {
            ed.list.select(index, false, false);
            self.view.editor.opening = None;
            self.reveal_focus();
            self.request_row(index, Some(self.view.editor.list.rows.clone()));
        } else {
            self.changed(replace);
        }
    }
    pub(crate) fn changed(&mut self, replace: bool) {
        self.view.editor.opening = None;
        self.send(Command::List(self.view.editor.list.rows.clone(), replace));
        self.reveal_focus();
    }
    pub fn reveal_focus(&mut self) {
        let rows = self.view.rows();
        let list = &self.view.editor.list;
        self.view.scroll.reveal(list.focus, rows);
        self.view.scroll.limit(self.view.max_scroll());
        self.redraw();
    }
    pub fn action(&mut self, a: Action) {
        let ed = &mut self.view.editor;
        ed.dialog = None;
        let l = &mut ed.list;
        match a {
            Action::Bookmark => {
                if let Err(e) = self.bookmark(true) {
                    alert(e)
                }
            }
            Action::Add => self.pick_files(false),
            Action::Open => self.pick_files(true),
            Action::Folder => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.import(vec![path], false)
                }
            }
            Action::Save => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("Playlist.m3u8")
                    .add_filter("Playlists", &["m3u", "m3u8", "pls"])
                    .save_file()
                    && let Err(e) = list::export(&l.rows, &path, self.view.display.relative)
                {
                    alert(e)
                }
            }
            Action::All => l.selected.fill(1),
            Action::None => l.selected.fill(0),
            Action::Invert => l.selected.iter_mut().for_each(|s| *s ^= 1),
            Action::Jump => ed.dialog = Some(Dialog::Jump(String::new())),
            #[cfg(target_os = "macos")]
            Action::PluginMenu => self.plugin_popup(),
            Action::Tags => {
                if let Some(row) = l.rows.get(l.focus) {
                    #[cfg(target_os = "macos")]
                    {
                        let row = row.clone();
                        return self.file_info(row.track.path.clone(), Some(row));
                    }
                    #[cfg(not(target_os = "macos"))]
                    {
                        ed.dialog = Some(Dialog::Tags {
                            index: l.focus,
                            title: row.track.title.clone(),
                            artist: row.track.artist.clone(),
                            field: 0,
                            replace: true,
                        });
                    }
                }
            }
            _ => {
                match a {
                    Action::Remove => l.edit(Edit::Remove),
                    Action::Crop => l.edit(Edit::Crop),
                    Action::Clear => *l = List::default(),
                    Action::Up => l.edit(Edit::Up),
                    Action::Down => l.edit(Edit::Down),
                    Action::Sort => l.sort(),
                    Action::Unique => l.dedup(self.state.current),
                    Action::Reverse => l.apply((0..l.rows.len()).rev().collect()),
                    _ => unreachable!(),
                }
                self.changed(false);
            }
        }
        self.redraw();
    }
    #[cfg(not(target_os = "macos"))]
    fn save_tags(&mut self, disk: bool) {
        let ed = &mut self.view.editor;
        let Some(Dialog::Tags {
            index,
            title,
            artist,
            ..
        }) = &ed.dialog
        else {
            return;
        };
        if title.trim().is_empty() {
            alert("Enter a title.");
            return;
        }
        let mut row = (*ed.list.rows[*index]).clone();
        row.track.title = title.trim().to_owned();
        row.track.artist = artist.trim().to_owned();
        if disk {
            if row.segment() {
                alert("A segment shares a file. Use LIST ONLY.");
                return;
            }
            let confirm = rfd::MessageDialog::new()
                .set_title("Write audio tags?")
                .set_description(format!(
                    "Replace the title and artist in {}?",
                    row.track.path.display()
                ))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if confirm != rfd::MessageDialogResult::Yes {
                return;
            }
            if let Err(e) = list::write_tags(&row) {
                alert(e);
                return;
            }
        }
        Arc::make_mut(&mut ed.list.rows)[*index] = Arc::new(row);
        ed.dialog = None;
        self.changed(false);
    }
    fn jump(&mut self, direction: Jump) {
        let ed = &mut self.view.editor;
        let Some(Dialog::Jump(text)) = &ed.dialog else {
            return;
        };
        let (start, reverse) = match direction {
            Jump::Previous => (ed.list.focus, true),
            Jump::Next => (ed.list.focus + 1, false),
            Jump::First => (0, false),
        };
        if let Some(i) = ed.list.find(text, start, reverse) {
            ed.list.select(i, false, false);
            self.reveal_focus();
        } else {
            self.redraw();
        }
    }
    fn paint_selection(&mut self) {
        // Present the click before queued playback events can delay the next redraw.
        if self.view.visible[2]
            && self.displays[self.display_index(Panel::Playlist)]
                .as_ref()
                .is_some_and(|d| !d.hidden)
        {
            self.paint_panel(Panel::Playlist);
        }
    }
    pub(crate) fn play_row(&mut self, i: usize) {
        self.request_row(i, None);
    }
    fn request_row(&mut self, i: usize, rows: Option<list::Rows>) {
        if let Some(row) = self.view.editor.list.rows.get(i)
            && self.dispatch(Command::Select(i, rows))
        {
            // Preview the request without publishing a false playback state to plug-ins.
            self.view.editor.opening = Some((row.id, format!("{}. {}", i + 1, row.label())));
            self.paint_selection();
            if let Some(display) = &self.displays[Panel::Main as usize] {
                display.window.request_redraw();
            }
        }
    }
    fn play_focus(&mut self) {
        let ed = &mut self.view.editor;
        let i = if let Some(Dialog::Jump(query)) = &ed.dialog {
            let Some(index) = ed.list.find(query, ed.list.focus, false) else {
                return;
            };
            index
        } else {
            ed.list.focus
        };
        ed.dialog = None;
        self.play_row(i);
        self.redraw();
    }
    pub fn playlist_key(&mut self, p: Panel, key: &Key) -> bool {
        let k = key.as_ref();
        let ed = &mut self.view.editor;
        let ctrl = ed.mods.control_key() || ed.mods.super_key();
        if p == Panel::Playlist
            && let Some(dialog) = ed.dialog.as_mut()
        {
            if k == Key::Named(NamedKey::Escape) || matches!(dialog, Dialog::Menu(_)) {
                ed.dialog = None;
                self.redraw();
                return true;
            }
            let text = match dialog {
                Dialog::Jump(text) => {
                    match k {
                        Key::Named(NamedKey::Enter) => {
                            self.play_focus();
                            return true;
                        }
                        Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::Tab) => {
                            let back = k == Key::Named(NamedKey::ArrowUp)
                                || (k == Key::Named(NamedKey::Tab) && ed.mods.shift_key());
                            self.jump(if back { Jump::Previous } else { Jump::Next });
                            return true;
                        }
                        _ => {}
                    }
                    text
                }
                #[cfg(not(target_os = "macos"))]
                Dialog::Tags {
                    title,
                    artist,
                    field,
                    replace,
                    ..
                } => {
                    match k {
                        Key::Named(NamedKey::Enter) => {
                            self.save_tags(ctrl);
                            return true;
                        }
                        Key::Named(NamedKey::Tab | NamedKey::ArrowDown | NamedKey::ArrowUp) => {
                            *field ^= 1;
                            *replace = true;
                            self.redraw();
                            return true;
                        }
                        Key::Character("a") if ctrl => {
                            *replace = true;
                            return true;
                        }
                        _ => {}
                    }
                    let text = if *field == 0 { title } else { artist };
                    if *replace
                        && !ctrl
                        && matches!(
                            k,
                            Key::Character(_) | Key::Named(NamedKey::Space | NamedKey::Backspace)
                        )
                    {
                        text.clear();
                        *replace = false;
                    }
                    text
                }
                _ => unreachable!(),
            };
            match k {
                Key::Named(NamedKey::Backspace) => {
                    text.pop();
                }
                Key::Named(NamedKey::Space) if text.len() < 1024 => text.push(' '),
                Key::Character(s)
                    if !ctrl && text.len() < 1024 && !s.contains(char::is_control) =>
                {
                    text.push_str(s)
                }
                _ => {}
            }
            self.jump(Jump::First);
            self.redraw();
            return true;
        }
        if matches!(k, Key::Character("j" | "J")) {
            if !self.view.visible[2] {
                self.toggle(Panel::Playlist)
            }
            if self.view.shade[2] {
                self.shade(Panel::Playlist)
            }
            if let Some(d) = &self.displays[self.display_index(Panel::Playlist)] {
                d.window.focus_window();
            }
            self.action(Action::Jump);
            return true;
        }
        if p != Panel::Playlist {
            return false;
        }
        if self.view.shade[2] {
            return false;
        }
        let a = match k {
            Key::Named(NamedKey::Enter) => {
                self.play_focus();
                return true;
            }
            Key::Named(NamedKey::Delete | NamedKey::Backspace) => Action::Remove,
            Key::Named(NamedKey::F2) => Action::Tags,
            Key::Named(NamedKey::ArrowUp) if ctrl => Action::Up,
            Key::Named(NamedKey::ArrowDown) if ctrl => Action::Down,
            Key::Named(
                n @ (NamedKey::ArrowUp
                | NamedKey::ArrowDown
                | NamedKey::Home
                | NamedKey::End
                | NamedKey::PageUp
                | NamedKey::PageDown),
            ) => {
                let count = ed.list.rows.len();
                let pos = ed.list.focus;
                let shift = ed.mods.shift_key();
                let page = self.view.rows();
                let i = match n {
                    NamedKey::ArrowUp => pos.saturating_sub(1),
                    NamedKey::ArrowDown => pos + 1,
                    NamedKey::Home => 0,
                    NamedKey::End => count,
                    NamedKey::PageUp => pos.saturating_sub(page),
                    _ => pos + page,
                };
                self.view
                    .editor
                    .list
                    .select(i.min(count.saturating_sub(1)), shift, false);
                self.reveal_focus();
                return true;
            }
            Key::Character(s) if ctrl => match s.to_ascii_lowercase().as_str() {
                "a" => Action::All,
                "s" => Action::Save,
                "i" => Action::Tags,
                "o" => Action::Open,
                "l" => Action::Add,
                "d" => Action::Unique,
                "r" => Action::Reverse,
                "t" => Action::Sort,
                _ => return false,
            },
            _ => return false,
        };
        self.action(a);
        true
    }
}
impl App {
    pub fn row_menu(&mut self) -> bool {
        let (x, y) = self.point(Panel::Playlist);
        let (w, h) = self.view.size(Panel::Playlist);
        if h == 14
            || !(12..w as i32 - 19).contains(&x)
            || !self.view.playlist_area().contains(&(y as usize))
        {
            return false;
        }
        let i = self.view.scroll.at(y as usize - 22, 11);
        let ed = &mut self.view.editor;
        if i >= ed.list.rows.len() {
            return false;
        }
        if ed.list.selected[i] == 0 {
            ed.list.select(i, false, false);
        } else {
            ed.list.focus = i;
        }
        ed.dialog = Some(Dialog::Menu(3));
        self.view.menu = None;
        self.redraw();
        true
    }
    pub fn playlist_click(&mut self, x: i32, y: i32) -> bool {
        let area = self.view.playlist_area();
        let (w, h) = self.view.size(Panel::Playlist);
        let ed = &mut self.view.editor;
        if let Some(dialog) = &mut ed.dialog {
            match dialog {
                Dialog::Menu(n) => {
                    let (a, b) = menu_rect(*n, w, h);
                    if (a..a + 126).contains(&(x as usize))
                        && y >= b as i32
                        && let Some((_, action)) = MENUS[*n].get((y as usize - b) / 12)
                    {
                        self.action(*action);
                    } else {
                        ed.dialog = None;
                    }
                }
                Dialog::Jump(_) => {
                    if (56..69).contains(&y) && (24..251).contains(&x) {
                        if x < 64 {
                            self.jump(Jump::Previous)
                        } else if x < 100 {
                            self.jump(Jump::Next)
                        } else if x < 183 {
                            self.play_focus()
                        } else {
                            ed.dialog = None;
                        }
                    }
                }
                #[cfg(not(target_os = "macos"))]
                Dialog::Tags { field, replace, .. } => {
                    if (39..69).contains(&y) {
                        *field = usize::from(y >= 54);
                        *replace = true;
                    }
                    if (76..91).contains(&y) {
                        if x < 107 {
                            self.save_tags(false)
                        } else if x < 195 {
                            self.save_tags(true)
                        } else {
                            ed.dialog = None;
                        }
                    }
                }
            }
            self.redraw();
            return true;
        }
        if h == 14 {
            return false;
        }
        if (11..=30).contains(&(h as i32 - y)) {
            let n = match x {
                10..=36 => Some(0),
                39..=65 => Some(1),
                68..=94 => Some(2),
                97..=123 => Some(3),
                _ if (21..=47).contains(&(w as i32 - x)) => Some(4),
                _ => None,
            };
            if let Some(n) = n {
                ed.track_menu = !self.view.display.single_click;
                ed.dialog = Some(Dialog::Menu(n));
                self.redraw();
                return true;
            }
        }
        if (12..w as i32 - 19).contains(&x) && area.contains(&(y as usize)) {
            let i = self.view.scroll.at(y as usize - 22, 11);
            let Some(row) = ed.list.rows.get(i) else {
                return true;
            };
            let id = row.id;
            let ctrl = ed.mods.control_key() || ed.mods.super_key();
            let shift = ed.mods.shift_key();
            if !ctrl
                && !shift
                && ed.last.is_some_and(|(last, time)| {
                    last == id && time.elapsed() < Duration::from_millis(400)
                })
            {
                ed.last = None;
                self.play_row(i);
            } else {
                ed.last = (!ctrl && !shift).then(|| (id, Instant::now()));
                if ctrl || shift || ed.list.selected[i] == 0 {
                    ed.list.select(i, shift, ctrl);
                } else {
                    // Preserve the group until release so it can still be dragged.
                    ed.list.focus = i;
                }
                if !ctrl && !shift {
                    self.drag = Some(Drag::Rows(i, y));
                }
                self.paint_selection();
            }
            return true;
        }
        false
    }
    pub fn finish_playlist_menu(&mut self) {
        if let Some(Dialog::Menu(n)) = self.view.editor.dialog {
            let (x, y) = self.point(Panel::Playlist);
            let (w, h) = self.view.size(Panel::Playlist);
            let (a, b) = menu_rect(n, w, h);
            if (a..a + 126).contains(&(x as usize))
                && (b..b + MENUS[n].len() * 12).contains(&(y as usize))
            {
                self.playlist_click(x, y);
            }
        }
    }
    pub fn drag_rows(&mut self, i: usize, start: i32, y: i32, release: bool) {
        let h = self.view.size(Panel::Playlist).1 as i32;
        if !release && y < 21 {
            self.scroll(-1)
        }
        if !release && y > h - 39 {
            self.scroll(1)
        }
        let ed = &mut self.view.editor;
        if (start - y).abs() >= 4 || ed.marker.is_some() {
            ed.last = None;
            ed.marker = Some(
                self.view
                    .scroll
                    .at((y - 16).max(0) as usize, 11)
                    .min(ed.list.rows.len()),
            );
        }
        if release {
            if let Some(dest) = ed.marker.take() {
                ed.list.edit(Edit::Move(dest));
                self.changed(false);
            } else {
                ed.list.select(i, false, false);
            }
        }
        self.win(Panel::Playlist).request_redraw();
    }
}
