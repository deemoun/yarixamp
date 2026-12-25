//! Classic two-column menu in skin coordinates.
use super::*;
use crate::{App, Command, editor::Action, profile};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape, Space};

#[derive(Clone, Copy, PartialEq)]
enum Item {
    Key(&'static str),
    Edit(Action),
    Toggle,
    EqOn,
    Auto,
    Presets,
    Clock,
    Visual,
    Add,
    Selected,
    More,
    Previous,
    Mark(usize),
    Play,
    Enqueue,
    Rename,
    Remove,
    Back,
    Minimize,
    About,
    Updates,
    Support,
    Classic,
    Museum,
    Radio,
    #[cfg(target_os = "macos")]
    Art,
    #[cfg(target_os = "macos")]
    ExportAudio,
}
use Item::*;
const BOOKS: usize = 2;
const PAGE: usize = 6;
type Entry<'a> = (&'a str, Item);
const GROUPS: &[(&str, &[Entry])] = &[
    (
        "Play",
        &[
            ("Open files...         O", Key("o")),
            ("Open radio stream...", Radio),
            ("Add files...", Edit(Action::Add)),
            ("Add folder...", Edit(Action::Folder)),
            ("Jump to track...      J", Key("j")),
        ],
    ),
    (
        "Playback",
        &[
            ("Previous              Z", Key("z")),
            ("Play                  X", Key("x")),
            ("Play / pause      Space", Toggle),
            ("Stop                  V", Key("v")),
            ("Next                  B", Key("b")),
            ("Shuffle               S", Key("s")),
            ("Repeat                R", Key("r")),
        ],
    ),
    (
        "Bookmarks",
        &[("Bookmark current", Add), ("Bookmark selection", Selected)],
    ),
    (
        "Playlist",
        &[
            ("Show playlist         P", Key("p")),
            #[cfg(target_os = "macos")]
            ("File info...", Edit(Action::Tags)),
            #[cfg(target_os = "macos")]
            ("Disk Writer...", ExportAudio),
            ("Save playlist...", Edit(Action::Save)),
            ("Select all", Edit(Action::All)),
            ("Sort by title", Edit(Action::Sort)),
            ("Reverse", Edit(Action::Reverse)),
            ("Remove duplicates", Edit(Action::Unique)),
        ],
    ),
    (
        "Sound",
        &[
            ("Equalizer window      E", Key("e")),
            ("EQ enabled", EqOn),
            ("Auto by genre", Auto),
            ("EQ presets...", Presets),
            ("Audio settings...     U", Key("u")),
        ],
    ),
    (
        "Windows",
        &[
            ("Media library         M", Key("m")),
            #[cfg(target_os = "macos")]
            ("Album art", Art),
            ("Always on top         A", Key("a")),
            ("Windowshade           W", Key("w")),
            ("Cycle size            D", Key("d")),
            ("Minimize", Minimize),
            ("About YarixAmp...", About),
            ("Check for Updates...", Updates),
            ("Support YarixAmp", Support),
        ],
    ),
    (
        "Skins",
        &[
            ("Skin Museum...", Museum),
            ("Load skin...          K", Key("k")),
            ("Afterglow             9", Key("9")),
            ("Get Classic (Museum)", Classic),
        ],
    ),
    (
        "Options",
        &[
            ("Settings...           ,", Key(",")),
            ("Remaining time", Clock),
            ("Cycle visualization", Visual),
        ],
    ),
    ("Exit", &[("Exit YarixAmp         Q", Key("q"))]),
];

#[derive(Default, Clone, Copy, PartialEq)]
pub struct Context {
    group: usize,
    row: Option<usize>,
    page: usize,
    mark: Option<usize>,
}

impl Context {
    #[cfg(target_os = "macos")]
    pub fn spoken(self, v: &View) -> String {
        let entries = self.entries(v);
        let choice = self.row.and_then(|i| entries.get(i)).map_or("", |e| e.0);
        format!("{} menu {choice}", GROUPS[self.group].0)
    }
    fn entries(self, v: &View) -> Vec<Entry<'_>> {
        if let Some(i) = self.mark {
            if !v.bookmarks[i].url.starts_with("file:") {
                return vec![
                    ("Connect...", Play),
                    ("Rename...", Rename),
                    ("Remove...", Remove),
                    ("Back", Back),
                ];
            }
            return vec![
                ("Play", Play),
                ("Enqueue", Enqueue),
                ("Rename...", Rename),
                ("Remove...", Remove),
                ("Back", Back),
            ];
        }
        let mut rows = GROUPS[self.group].1.to_vec();
        if self.group == BOOKS {
            let first = self.page * PAGE;
            rows.extend(
                v.bookmarks
                    .iter()
                    .enumerate()
                    .skip(first)
                    .take(PAGE)
                    .map(|(i, b)| (b.title.as_str(), Mark(i))),
            );
            if self.page > 0 {
                rows.push(("Previous page", Previous));
            }
            if first + PAGE < v.bookmarks.len() {
                rows.push(("Next page", More));
            }
        }
        rows
    }

    fn offset(self, count: usize) -> usize {
        self.group.min(GROUPS.len().saturating_sub(count))
    }

    fn hit(&mut self, x: i32, y: i32, count: usize) -> bool {
        if !(8..108).contains(&y) {
            return false;
        }
        let i = ((y - 8) / 10) as usize;
        match x {
            5..=110 if i < GROUPS.len() => {
                if self.group != i {
                    *self = Self {
                        group: i,
                        ..Default::default()
                    };
                }
                self.row = None;
            }
            111..=269 => {
                let top = self.offset(count);
                if !(top..top + count).contains(&i) {
                    return false;
                }
                self.row = Some(i - top);
            }
            _ => return false,
        }
        true
    }
}

impl Canvas {
    pub(super) fn context(&mut self, v: &View, s: &State, p: Panel) {
        let c = v.context;
        let entries = c.entries(v);
        let offset = c.offset(entries.len());
        let t = self.theme;
        let normal = (t.face, t.label);
        let highlight = (t.accent, t.button_text(true));
        for (x, w, n, top) in [(3, 108, GROUPS.len(), 0), (111, 161, entries.len(), offset)] {
            let y = 6 + top * 10;
            let h = n * 10 + 4;
            self.rect(x, y, w, h, t.bg);
            self.rect(x, y, w - 1, h - 1, t.edge);
            self.rect(x + 1, y + 1, w - 3, h - 3, normal.0);
        }
        let classic = self
            .selection()
            .is_some_and(|p| p.ends_with(crate::museum::FILE));
        let afterglow = self.afterglow();
        let mut line = |x, w, i: usize, text: &str, active: bool, checked: bool, arrow: bool| {
            let y = 8 + i * 10;
            let colors = if active { highlight } else { normal };
            self.rect(x, y, w, 10, colors.0);
            if active {
                self.rect(x, y, 2, 10, t.highlight);
            }
            if checked {
                for (dx, dy) in [4, 5, 6, 5, 4, 3].into_iter().enumerate() {
                    self.rect(x + 2 + dx, y + dy, 1, 2, colors.1);
                }
            }
            self.label(text, x + 10, y + 2, (w - 20) / 5, colors);
            if arrow {
                for j in 0..3 {
                    self.rect(x + w - 7 + j, y + 2 + j, 1, 5 - 2 * j, colors.1);
                }
            }
        };
        for (i, (title, _)) in GROUPS.iter().enumerate() {
            line(5, 104, i, title, c.group == i, false, true);
        }
        for (i, (title, cmd)) in entries.into_iter().enumerate() {
            let title = if cmd == Add && s.station.is_some() {
                "Bookmark station"
            } else {
                title
            };
            let checked = match cmd {
                Classic => classic,
                Key("9") => afterglow,
                Key("p") => v.visible[2],
                Key("e") => v.visible[1],
                Key("a") => v.pinned,
                Key("w") => v.shade[p as usize],
                Key("s") => s.shuffle,
                Key("r") => s.repeat,
                Clock => v.remaining,
                EqOn => s.eq,
                Auto => s.auto_eq,
                _ => false,
            };
            line(
                113,
                157,
                i + offset,
                title,
                c.row == Some(i),
                checked,
                matches!(cmd, Mark(_)),
            );
        }
    }
}

impl App {
    pub fn open_context(&mut self, p: Panel, books: bool) {
        if self.view.shade[p as usize] {
            self.shade(p);
        }
        self.view.editor.dialog = None;
        self.view.menu = Some(p);
        self.view.menu_kind = Menu::Main;
        self.view.context = Context {
            group: if books { BOOKS } else { 0 },
            ..Default::default()
        };
        self.redraw();
    }

    pub fn context_mouse(&mut self, p: Panel, click: bool, el: &ActiveEventLoop) {
        let (x, y) = self.point(p);
        let old = self.view.context;
        let count = old.entries(&self.view).len();
        let hit = self.view.context.hit(x, y, count);
        if click && !hit {
            self.view.menu = None;
        } else if click && self.view.context.row.is_some() {
            self.context_activate(p, el);
        }
        if click || old != self.view.context {
            self.redraw();
        }
    }

    pub fn context_key(&mut self, p: Panel, key: &winit::keyboard::Key, el: &ActiveEventLoop) {
        let mut c = self.view.context;
        match key.as_ref() {
            winit::keyboard::Key::Named(Escape | ArrowLeft) if c.mark.is_some() => {
                c.row = Some(2 + c.mark.take().unwrap() % PAGE);
            }
            winit::keyboard::Key::Named(ArrowLeft) if c.row.is_some() => c.row = None,
            winit::keyboard::Key::Named(k @ (ArrowUp | ArrowDown)) => {
                let step = if k == ArrowUp { -1 } else { 1 };
                if let Some(row) = c.row {
                    c.row = Some(
                        (row as isize + step).rem_euclid(c.entries(&self.view).len() as isize)
                            as usize,
                    );
                } else {
                    c.group = (c.group as isize + step).rem_euclid(GROUPS.len() as isize) as usize;
                    c.page = 0;
                }
            }
            winit::keyboard::Key::Named(ArrowRight | Enter) if c.row.is_none() => c.row = Some(0),
            winit::keyboard::Key::Named(ArrowRight)
                if !matches!(c.entries(&self.view)[c.row.unwrap()].1, Mark(_)) =>
            {
                return;
            }
            winit::keyboard::Key::Named(Enter | ArrowRight) => {
                self.context_activate(p, el);
                self.redraw();
                return;
            }
            winit::keyboard::Key::Named(Escape | ArrowLeft) => self.view.menu = None,
            _ => return,
        }
        self.view.context = c;
        self.redraw();
    }

    fn context_activate(&mut self, p: Panel, el: &ActiveEventLoop) {
        let c = self.view.context;
        let Some((_, item)) = c.row.and_then(|i| c.entries(&self.view).get(i).copied()) else {
            return;
        };
        self.view.menu = None;
        let result = match item {
            Key(k) => return self.key(p, winit::keyboard::Key::Character(k.into()), el),
            #[cfg(target_os = "macos")]
            Edit(Action::Tags) if p != Panel::Playlist => return self.current_info(),
            Edit(a) => return self.action(a),
            Toggle => return self.key(p, winit::keyboard::Key::Named(Space), el),
            EqOn => return self.send(Command::Eq),
            Auto => return self.send(Command::AutoEq),
            Presets => {
                if !self.view.visible[1] {
                    self.toggle(Panel::Eq);
                }
                self.sync_windows(el);
                self.win(Panel::Eq).focus_window();
                return self.open_presets();
            }
            Clock => {
                self.view.remaining ^= true;
                return;
            }
            Visual => return self.send(Command::CycleVisual),
            #[cfg(target_os = "macos")]
            Art => return self.album_art(true),
            #[cfg(target_os = "macos")]
            ExportAudio => return self.disk_writer(),
            Minimize => return self.minimize(),
            About => return self.show_dialog(el, crate::support::Kind::About),
            Updates => return self.check_updates(),
            Support => return crate::open_browser(crate::support::URL),
            Classic => return self.classic(true),
            Museum => return self.open_museum(el),
            #[cfg(target_os = "macos")]
            Radio => return self.open_radio(""),
            #[cfg(not(target_os = "macos"))]
            Radio => return self.open_settings(el, 2),
            Add | Selected => self.bookmark(item == Selected),
            More | Previous | Mark(_) | Back => {
                self.view.menu = Some(p);
                let c = &mut self.view.context;
                c.row = Some(0);
                match item {
                    Mark(i) => c.mark = Some(i),
                    Back => c.row = Some(2 + c.mark.take().unwrap() % PAGE),
                    More => c.page += 1,
                    _ => c.page -= 1,
                }
                return;
            }
            Play | Enqueue => self.play_mark(c.mark.unwrap(), item == Play),
            Rename => {
                let index = c.mark.unwrap();
                self.view.menu = Some(p);
                self.view.menu_kind = Menu::Rename(index);
                self.view.edit_name = self.view.bookmarks[index].title.clone();
                return;
            }
            Remove => self.remove_mark(c.mark.unwrap()),
        };
        if let Err(e) = result {
            profile::warn(e);
        }
    }
}

#[test]
fn menu_rows_and_bookmark_pages() {
    let v = View {
        bookmarks: (0..14)
            .map(|i| yarixamp_core::bookmarks::Bookmark {
                id: i.to_string(),
                url: String::new(),
                title: format!("Item {i}"),
            })
            .collect(),
        ..Default::default()
    };
    let mut c = Context::default();
    assert!(!c.hit(0, 0, 0));
    for group in 0..GROUPS.len() {
        assert!(c.hit(10, 8 + group as i32 * 10, 0));
        let count = c.entries(&v).len();
        assert!(count <= 10);
        assert!(c.hit(115, 7 + (c.offset(count) + count) as i32 * 10, count));
        assert_eq!(c.row, Some(count - 1));
    }
    assert!(c.hit(10, 28, 0));
    c.page = 1;
    assert!(matches!(c.entries(&v)[2].1, Mark(6)));
    assert!(matches!(c.entries(&v)[9].1, More));
    c.page = 2;
    assert!(matches!(c.entries(&v)[4].1, Previous));
}
