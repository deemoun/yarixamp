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
const PAGE: usize = 5;
const ROW: usize = 18;
const TOP: usize = 3;
const SPLIT: usize = 99;
type Entry<'a> = (&'a str, Item);
const GROUPS: &[(&str, &[Entry])] = &[
    (
        "Play",
        &[
            ("Open files...\tO", Key("o")),
            ("Open radio stream...", Radio),
            ("Add files...", Edit(Action::Add)),
            ("Add folder...", Edit(Action::Folder)),
            ("Jump to track...\tJ", Key("j")),
        ],
    ),
    (
        "Playback",
        &[
            ("Previous\tZ", Key("z")),
            ("Play\tX", Key("x")),
            ("Play / pause\tSpace", Toggle),
            ("Stop\tV", Key("v")),
            ("Next\tB", Key("b")),
            ("Shuffle\tS", Key("s")),
            ("Repeat\tR", Key("r")),
        ],
    ),
    (
        "Bookmarks",
        &[("Bookmark current", Add), ("Bookmark selection", Selected)],
    ),
    (
        "Playlist",
        &[
            ("Show playlist\tP", Key("p")),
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
            ("Equalizer window\tE", Key("e")),
            ("EQ enabled", EqOn),
            ("Auto by genre", Auto),
            ("EQ presets...", Presets),
            ("Audio settings...\tU", Key("u")),
        ],
    ),
    (
        "Windows",
        &[
            ("Media library\tM", Key("m")),
            #[cfg(target_os = "macos")]
            ("Album art", Art),
            ("Always on top\tA", Key("a")),
            ("Windowshade\tW", Key("w")),
            ("Cycle size\tD", Key("d")),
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
            ("Load skin...\tK", Key("k")),
            ("Afterglow\t9", Key("9")),
            ("Get Classic (Museum)", Classic),
        ],
    ),
    (
        "Options",
        &[
            ("Settings...\t,", Key(",")),
            ("Remaining time", Clock),
            ("Cycle visualization", Visual),
        ],
    ),
    ("Exit", &[("Exit YarixAmp\tQ", Key("q"))]),
];

#[derive(Default, Clone, Copy, PartialEq)]
pub struct Context {
    group: usize,
    pub(crate) row: Option<usize>,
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

    pub(super) fn hit(&mut self, x: i32, y: i32, count: usize) -> bool {
        if y < TOP as i32 || !(5..WIDTH as i32 - 5).contains(&x) {
            return false;
        }
        let i = (y as usize - TOP) / ROW;
        if i >= GROUPS.len() {
            return false;
        }
        if x < SPLIT as i32 {
            if self.group != i {
                *self = Self {
                    group: i,
                    ..Default::default()
                };
            }
            self.row = None;
        } else {
            let top = self.offset(count);
            if !(top..top + count).contains(&i) {
                return false;
            }
            self.row = Some(i - top);
        }
        true
    }
}

pub(super) struct MenuLabel<'a> {
    bounds: [usize; 3],
    title: &'a str,
    shortcut: &'a str,
    color: u32,
}

pub(super) fn draw_labels(
    labels: Vec<MenuLabel<'_>>,
    pixels: &mut [u32],
    width: usize,
    dpi: f32,
    theme: crate::controls::Palette,
) {
    if labels.is_empty() {
        return;
    }
    let Some(font) = crate::controls::music_font(0) else {
        return;
    };
    let mut paint = crate::controls::Paint {
        pixels,
        width,
        dpi,
        theme,
        font,
        #[cfg(target_os = "macos")]
        access: None,
    };
    let line = crate::controls::TextLine::music(font, 12, ROW);
    let scaled = font.as_scaled(line.size);
    for MenuLabel {
        bounds: [x, y, w],
        title,
        shortcut,
        color,
    } in labels
    {
        let key_width = shortcut
            .chars()
            .map(|c| scaled.h_advance(scaled.glyph_id(c)))
            .sum::<f32>()
            .ceil() as usize;
        let space = if key_width > 0 {
            paint.clipped_label(
                line,
                [x + w - key_width - 1, y, key_width + 1],
                shortcut,
                color,
                y..y + ROW,
            );
            key_width + 6
        } else {
            0
        };
        paint.clipped_label(line, [x, y, w - space], title, color, y..y + ROW);
    }
}

impl Canvas {
    pub(super) fn menu_label<'a>(
        &mut self,
        labels: &mut Vec<MenuLabel<'a>>,
        bounds: [usize; 3],
        (title, shortcut): (&'a str, &'a str),
        colors: (u32, u32),
    ) {
        if crate::controls::music_font(0).is_some() {
            labels.push(MenuLabel {
                bounds,
                title,
                shortcut,
                color: colors.1,
            });
        } else {
            let [x, y, w] = bounds;
            let key = shortcut;
            self.label(title, x, y + 6, w / 5 - key.len(), colors);
            if !key.is_empty() {
                self.label(key, x + w - 5 * key.len(), y + 6, key.len(), colors);
            }
        }
    }

    pub(super) fn context<'a>(
        &mut self,
        v: &'a View,
        s: &State,
        p: Panel,
        labels: &mut Vec<MenuLabel<'a>>,
    ) {
        let c = v.context;
        let entries = c.entries(v);
        let offset = c.offset(entries.len());
        let t = self.theme;
        let normal = (t.face, t.label);
        let highlight = (t.accent, t.button_text(true));
        self.rect(1, 1, WIDTH - 2, GROUPS.len() * ROW + 4, t.face);
        self.rect(SPLIT, TOP, 1, GROUPS.len() * ROW, t.edge);
        let classic = self
            .selection()
            .is_some_and(|p| p.ends_with(crate::museum::FILE));
        let afterglow = self.afterglow();
        let mut line = |x, w, i: usize, text: &'a str, active: bool, checked: bool, arrow: bool| {
            let y = TOP + i * ROW;
            let colors = if active { highlight } else { normal };
            self.rect(x, y, w, ROW, colors.0);
            if active {
                self.rect(x, y, 2, ROW, t.highlight);
            }
            if checked {
                for (dx, dy) in [4, 5, 6, 5, 4, 3].into_iter().enumerate() {
                    self.rect(x + 2 + dx, y + dy + 4, 1, 2, colors.1);
                }
            }
            self.menu_label(
                labels,
                [x + 11, y, w - if arrow { 22 } else { 16 }],
                if arrow {
                    (text, "")
                } else {
                    text.split_once('\t').unwrap_or((text, ""))
                },
                colors,
            );
            if arrow {
                for j in 0..3 {
                    self.rect(x + w - 7 + j, y + 6 + j, 1, 5 - 2 * j, colors.1);
                }
            }
        };
        for (i, (title, _)) in GROUPS.iter().enumerate() {
            line(5, SPLIT - 7, i, title, c.group == i, false, true);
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
                SPLIT + 2,
                WIDTH - SPLIT - 7,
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

    pub(crate) fn context_activate(&mut self, p: Panel, el: &ActiveEventLoop) {
        let c = self.view.context;
        let Some((_, item)) = c.row.and_then(|i| c.entries(&self.view).get(i).copied()) else {
            return;
        };
        if !matches!(item, More | Previous | Mark(_) | Back) {
            self.popup = None;
        }
        self.view.menu = None;
        let result = match item {
            Key(k) => return self.key(p, winit::keyboard::Key::Character(k.into()), el),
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
        assert!(c.hit(10, (TOP + group * ROW) as i32, 0));
        let count = c.entries(&v).len();
        assert!(count <= GROUPS.len());
        assert!(c.hit(
            115,
            (TOP + (c.offset(count) + count) * ROW - 1) as i32,
            count
        ));
        assert_eq!(c.row, Some(count - 1));
    }
    assert!(c.hit(10, (TOP + BOOKS * ROW) as i32, 0));
    c.page = 1;
    assert!(matches!(c.entries(&v)[2].1, Mark(5)));
    assert!(matches!(c.entries(&v)[8].1, More));
    c.page = 2;
    assert!(matches!(c.entries(&v)[6].1, Previous));
}

use crate::editor::{Dialog, MENUS};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PopupKind {
    Player(Panel),
    List(usize),
}

impl View {
    pub(crate) fn popup_kind(&self) -> Option<PopupKind> {
        if let Some(p) = self.menu {
            return (self.menu_kind == Menu::Main).then_some(PopupKind::Player(p));
        }
        match self.editor.dialog {
            Some(Dialog::Menu(n)) => Some(PopupKind::List(n)),
            _ => None,
        }
    }
}

impl PopupKind {
    pub(crate) fn size(self) -> (usize, usize) {
        match self {
            Self::Player(_) => (WIDTH, GROUPS.len() * ROW + 2 * TOP),
            Self::List(n) => (148, MENUS[n].len() * ROW + 2 * TOP),
        }
    }
    pub(crate) fn hover(self, v: &mut View, x: i32, y: i32) {
        match self {
            Self::Player(_) => {
                let count = v.context.entries(v).len();
                if !v.context.hit(x, y, count) {
                    v.context.row = None;
                }
            }
            Self::List(_) => {
                let (w, h) = self.size();
                v.context.row = ((TOP as i32..(h - TOP) as i32).contains(&y)
                    && (TOP as i32..(w - TOP) as i32).contains(&x))
                .then(|| (y as usize - TOP) / ROW);
            }
        }
    }
}

impl Canvas {
    pub(crate) fn draw_popup(
        &mut self,
        kind: PopupKind,
        v: &View,
        s: &State,
        pixels: &mut [u32],
        width: usize,
    ) {
        let (w, h) = kind.size();
        self.density = self.scale();
        self.stride = w * self.density;
        self.pixels.resize(self.stride * h * self.density, 0);
        let t = self.theme;
        self.pixels.fill(t.edge);
        let mut labels = Vec::new();
        match kind {
            PopupKind::Player(p) => self.context(v, s, p, &mut labels),
            PopupKind::List(n) => {
                self.rect(1, 1, w - 2, h - 2, t.face);
                for (i, (label, _)) in MENUS[n].iter().enumerate() {
                    let y = TOP + i * ROW;
                    let colors = if v.context.row == Some(i) {
                        self.rect(TOP, y, w - 2 * TOP, ROW, t.accent);
                        (t.accent, t.button_text(true))
                    } else {
                        (t.face, t.label)
                    };
                    self.menu_label(&mut labels, [10, y, w - 20], (label, ""), colors);
                }
            }
        }
        crate::windows::scale_pixels(&self.pixels, self.stride, pixels, width);
        draw_labels(labels, pixels, width, width as f32 / w as f32, t);
    }
}

#[test]
fn popup_targets_and_long_bookmarks_at_fractional_dpi() {
    let mut v = View {
        bookmarks: vec![yarixamp_core::bookmarks::Bookmark {
            id: "1".into(),
            url: String::new(),
            title: String::new(),
        }],
        ..Default::default()
    };
    for (n, items) in MENUS.iter().enumerate() {
        let kind = PopupKind::List(n);
        let (w, h) = kind.size();
        kind.hover(&mut v, w as i32 - 4, (h - TOP - 1) as i32);
        assert_eq!(v.context.row, Some(items.len() - 1));
        kind.hover(&mut v, -1, 10);
        assert_eq!(v.context.row, None);
    }
    let kind = PopupKind::Player(Panel::Main);
    kind.hover(&mut v, 10, (TOP + BOOKS * ROW) as i32);
    let y = TOP + (v.context.offset(3) + 2) * ROW;
    kind.hover(&mut v, 120, y as i32);
    assert_eq!(v.context.row, Some(2));
    let mut canvas = Canvas::preview();
    let state = State::default();
    let (w, h) = kind.size();
    for zoom in [1.35, 1.65, 2.0625, 2.475, 3.3, 4.5] {
        let width = (w as f32 * zoom).round() as usize;
        let height = (h as f32 * zoom).round() as usize;
        let mut before = vec![0; width * height];
        v.bookmarks[0].title = "A".into();
        canvas.draw_popup(kind, &v, &state, &mut before, width);
        v.bookmarks[0].title = "Йога\tДлинная закладка".repeat(30);
        let mut after = before.clone();
        canvas.draw_popup(kind, &v, &state, &mut after, width);
        assert!(before != after);
        for (i, (a, b)) in before.iter().zip(&after).enumerate() {
            if a != b {
                let x = (i % width) as f32 / zoom;
                let row = (i / width) as f32 / zoom;
                assert!(x > SPLIT as f32 && x < (WIDTH - 10) as f32);
                assert!(row >= y as f32 && row < (y + ROW) as f32);
            }
        }
    }
}
