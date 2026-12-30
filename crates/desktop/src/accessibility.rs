// One logical layout for keyboard navigation and AppKit accessibility.
use super::*;
use std::ffi::{CString, c_char, c_void};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[derive(serde::Serialize, PartialEq, Default)]
pub struct Tree {
    width: usize,
    height: usize,
    controls: Vec<Control>,
    #[serde(skip)]
    pub offset: usize,
    #[serde(skip)]
    pub settings: bool,
    #[serde(skip)]
    pub museum: bool,
}
#[derive(serde::Serialize, PartialEq)]
struct Control {
    label: String,
    action: String,
    rect: [usize; 4],
    range: [f64; 4],
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    checked: Option<bool>,
}
impl Tree {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            ..Default::default()
        }
    }
    pub fn add(&mut self, label: &str, action: &str, rect: [usize; 4]) {
        self.controls.push(Control {
            checked: None,
            label: label.into(),
            action: action.into(),
            rect,
            range: [0.; 4],
            description: String::new(),
        });
    }
    pub fn fit(&mut self, fit: &windows::PanelFit, size: winit::dpi::PhysicalSize<u32>) {
        self.width = size.width as usize;
        self.height = size.height as usize;
        let px = |v: usize| (v as f32 * fit.dpi).round() as usize;
        for control in &mut self.controls {
            let [x, y, w, h] = control.rect;
            control.rect = [fit.left + px(x), fit.top + px(y), px(w), px(h)];
        }
    }
    pub fn describe_last(&mut self, label: String) {
        if let Some(control) = self.controls.last_mut() {
            control.label = label;
        }
    }
    pub fn click(&mut self, label: &str, rect: [usize; 4]) {
        let [x, y, w, h] = rect;
        let x = x + self.offset;
        let kind = if self.museum {
            "museum"
        } else if self.settings {
            "setup"
        } else {
            "library"
        };
        self.add(
            label,
            &format!("ax-{kind}-{}-{}", x + w / 2, y + h / 2),
            [x, y, w, h],
        );
    }
    pub fn checkbox(&mut self, label: &str, checked: bool, rect: [usize; 4]) {
        self.click(label, rect);
        self.controls.last_mut().unwrap().checked = Some(checked);
    }
    fn slider(&mut self, label: &str, action: &str, rect: [usize; 4], range: [f64; 4], unit: &str) {
        self.controls.push(Control {
            checked: None,
            label: label.into(),
            action: action.into(),
            rect,
            range,
            description: format!("{:.0} {unit}", range[0]),
        });
    }
    pub fn skin(p: Panel, s: &State, v: &View) -> Self {
        let (w, h) = v.size(p);
        let mut t = Self::new(w, h);
        if v.menu == Some(p) {
            let text = match v.menu_kind {
                Menu::Main => v.context.spoken(v),
                Menu::Presets(i) => format!("Preset {}. Use arrows and Return", i + 1),
                _ => format!("Preset name {}", v.edit_name),
            };
            t.add(&text, "ax-dismiss", [0, 0, w, h]);
            return t;
        }
        if p == Panel::Playlist
            && let Some(editor::Dialog::Jump(query)) = &v.editor.dialog
        {
            let list = &v.editor.list;
            let result = list
                .find(query, list.focus, false)
                .map(|i| list.rows[i].label())
                .unwrap_or_else(|| "No match".into());
            t.add(
                &format!("Jump to track, {query}, {result}"),
                "",
                [30, 26, 215, 30],
            );
            t.add("Previous match", "ax-jump-previous", [30, 56, 34, 13]);
            t.add("Next match", "ax-jump-next", [64, 56, 36, 13]);
            t.add("Play match", "ax-jump-play", [100, 56, 83, 13]);
            t.add("Cancel", "ax-jump-cancel", [183, 56, 68, 13]);
            return t;
        }
        let short = v.shade[p as usize];
        let rect = |classic, modern| if v.modern { modern } else { classic };
        if p == Panel::Main {
            t.add(
                &format!("{:?}, {}", s.status, s.title),
                "",
                [
                    8,
                    if short {
                        0
                    } else if v.modern {
                        83
                    } else {
                        19
                    },
                    if short { 120 } else { 251 },
                    14,
                ],
            );
            for (i, (_, x, y)) in BUTTONS.iter().copied().enumerate() {
                let label = [
                    "Previous",
                    "Play",
                    "Pause or resume",
                    "Stop",
                    "Next",
                    "Open files",
                ][i];
                t.add(
                    label,
                    &format!("ax-transport-{i}"),
                    if v.modern {
                        let (x, y, w, h) = if short {
                            view::modern::SHADE[i]
                        } else {
                            view::modern::NORMAL[i]
                        };
                        [x, y, w, h]
                    } else if short {
                        [167 + 9 * i, 1, 9, 12]
                    } else {
                        [x, y, 23, 18]
                    },
                );
            }
            if !short {
                if s.duration > 0. && s.status != Status::Stopped {
                    t.slider(
                        "Playback position",
                        "seek",
                        rect([16, 72, 248, 10], [6, 110, 254, 13]),
                        [v.position(s).floor(), 0., s.duration, 5.],
                        "seconds",
                    );
                }
                for (name, action, on, rect) in [
                    (
                        "Shuffle",
                        "shuffle",
                        s.shuffle,
                        rect([164, 89, 46, 15], [310, 76, 40, 23]),
                    ),
                    (
                        if s.repeat_one {
                            "Repeat one track"
                        } else {
                            "Repeat playlist"
                        },
                        "repeat",
                        s.repeat,
                        rect([210, 89, 28, 15], [310, 53, 40, 23]),
                    ),
                    (
                        "Equalizer",
                        "eq",
                        v.visible[1],
                        rect([219, 58, 23, 12], [274, 139, 41, 25]),
                    ),
                    (
                        "Playlist",
                        "playlist",
                        v.visible[2],
                        rect([242, 58, 23, 12], [294, 110, 22, 13]),
                    ),
                ] {
                    t.add(
                        &format!("{name}, {}", if on { "on" } else { "off" }),
                        action,
                        rect,
                    );
                }
            }
        }
        if v.modern && p == Panel::Main {
            t.add(
                "Mute",
                "ax-mute",
                if short {
                    [148, 8, 13, 13]
                } else {
                    [164, 139, 15, 15]
                },
            );
            t.add(
                "Media library",
                "library",
                if short {
                    [267, 10, 15, 9]
                } else {
                    [320, 110, 22, 13]
                },
            );
        }
        let classic_volume =
            !v.modern && ((p == Panel::Main && !short) || (p == Panel::Eq && short));
        if classic_volume || (v.modern && p == Panel::Main) {
            t.slider(
                "Volume",
                "ax-volume",
                if v.modern {
                    if short {
                        [164, 12, 56, 11]
                    } else {
                        [183, 145, 86, 13]
                    }
                } else if short {
                    [61, 1, 97, 12]
                } else {
                    [107, 57, 68, 13]
                },
                [(s.volume * 100.).round() as f64, 0., 100., 5.],
                "percent",
            );
        }
        if v.modern && p == Panel::Eq && !short {
            for (i, (name, x, width)) in [
                ("Equalizer", 18, 82),
                ("Options", 102, 65),
                ("Color themes", 169, 91),
            ]
            .into_iter()
            .enumerate()
            {
                t.add(name, &format!("ax-tab-{i}"), [x, 96, width, 17]);
            }
            t.add("Close drawer", "eq", [274, 99, 41, 16]);
            if v.drawer_tab != 0 {
                return t;
            }
        }
        if classic_volume || (v.modern && p == Panel::Eq && !short) {
            t.slider(
                "Balance",
                "ax-balance",
                if v.modern {
                    [18, 13, 77, 13]
                } else if short {
                    [164, 1, 42, 12]
                } else {
                    [177, 57, 38, 13]
                },
                [(s.balance * 100.).round() as f64, -100., 100., 5.],
                "percent",
            );
        }
        if p == Panel::Eq && !short {
            t.add(
                if s.eq {
                    "Equalizer on"
                } else {
                    "Equalizer off"
                },
                "ax-eq",
                rect([14, 18, 26, 13], [28, 31, 27, 13]),
            );
            t.add(
                if s.auto_eq {
                    "Automatic presets on"
                } else {
                    "Automatic presets off"
                },
                "ax-auto",
                rect([40, 18, 32, 12], [28, 51, 38, 13]),
            );
            t.add(
                "Presets",
                "ax-presets",
                rect([217, 18, 45, 13], [28, 74, 53, 13]),
            );
            for (i, x) in BANDS.iter().enumerate() {
                let label = if i == 0 {
                    "Preamp".into()
                } else {
                    format!("{} Hz", yarixamp_core::audio::dsp::BANDS[i - 1])
                };
                t.slider(
                    &label,
                    &format!("ax-gain-{i}"),
                    rect([*x, 38, 14, 63], [view::modern::BANDS[i], 5, 13, 80]),
                    [s.gains[i] as f64, -12., 12., 1.],
                    "dB",
                );
            }
        }
        if p == Panel::Playlist && !short && s.station.is_some() {
            let height = v.display.playlist_size;
            for (n, _, clip) in v
                .stream_scroll
                .visible(v.playlist_area(), height, s.streams.len())
            {
                t.add(
                    &s.streams[n],
                    &format!("ax-stream-{n}"),
                    [13, clip.start, w - 34, clip.len()],
                );
            }
            if s.can_set_stream_speed() {
                t.add(
                    &format!("Playback speed {} percent", s.sound.speed_percent),
                    "ax-speed",
                    [39, h - 30, 84, 20],
                );
            }
            for (x, label, action) in [
                (10, "Open stream", "ax-stream-add"),
                (w - 47, "Stop and return to local playlist", "ax-local"),
            ] {
                t.add(label, action, [x, h - 30, 26, 20]);
            }
        } else if p == Panel::Playlist && !short {
            let list = &v.editor.list;
            let height = v.display.playlist_size;
            for (n, y, clip) in v.scroll.visible(v.playlist_area(), height, list.rows.len()) {
                let row = &list.rows[n];
                let top = clip.start;
                let bottom = (y + height - 1).min(clip.end);
                if top >= bottom {
                    continue;
                }
                t.add(
                    &format!(
                        "{}. {}{}",
                        n + 1,
                        row.label(),
                        if list.selected[n] != 0 {
                            ", selected"
                        } else {
                            ""
                        }
                    ),
                    &format!("ax-row-{}", row.id),
                    [13, top, w - 34, bottom - top],
                );
            }
            t.add(
                "Add files",
                "ax-add",
                rect([12, h - 31, 26, 18], [5, h - 23, 46, 21]),
            );
        }
        if v.modern && p == Panel::Eq && !short {
            return t;
        }
        t.add(
            if short {
                "Expand window"
            } else {
                "Windowshade"
            },
            &format!("ax-shade-{}", p as usize),
            rect([w - 21, 2, 10, 11], [w - 29, 4, 11, 10]),
        );
        t.add(
            "Close window",
            &format!("ax-close-{}", p as usize),
            rect([w - 11, 2, 10, 11], [w - 17, 4, 11, 10]),
        );
        if p == Panel::Main && v.visual_height() > 0 {
            for c in &mut t.controls {
                if c.rect[1] >= 35 {
                    c.rect[1] += v.visual_height();
                }
            }
        }
        t
    }
}
pub(super) fn view(window: &Window) -> Option<*mut c_void> {
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    Some(handle.ns_view.as_ptr())
}
unsafe extern "C" {
    fn desktop_access(view: *mut c_void, json: *const c_char);
    fn desktop_access_check(view: *mut c_void) -> bool;
}
impl Display {
    pub fn accessible(&mut self, tree: Tree) {
        if tree == self.access {
            return;
        }
        if let Some(ptr) = view(&self.window) {
            let json = CString::new(serde_json::to_vec(&tree).unwrap()).unwrap();
            unsafe { desktop_access(ptr, json.as_ptr()) };
            self.access = tree;
        }
    }
    pub fn verify_access(&self) {
        assert!(
            view(&self.window).is_some_and(|ptr| unsafe { desktop_access_check(ptr) }),
            "Missing accessibility elements"
        );
    }
}

impl App {
    pub fn access_key(&mut self, p: Panel, key: &Key, el: &ActiveEventLoop) -> bool {
        if p == Panel::Playlist || self.view.menu.is_some() {
            return false;
        }
        let tree = &self.displays[p as usize].as_ref().unwrap().access;
        let items: Vec<_> = tree
            .controls
            .iter()
            .filter(|c| !c.action.is_empty())
            .collect();
        if items.is_empty() {
            return false;
        }
        let focus = self
            .view
            .access_focus
            .filter(|f| f.0 == p)
            .and_then(|f| items.iter().position(|item| item.rect == f.1));
        if *key == Key::Named(NamedKey::Tab) {
            let n = items.len();
            let i = if self.view.editor.mods.shift_key() {
                (focus.unwrap_or(0) + n - 1) % n
            } else {
                focus.map_or(0, |i| (i + 1) % n)
            };
            self.view.access_focus = Some((p, items[i].rect));
            self.win(p).request_redraw();
            return true;
        }
        let Some(ctrl) = focus.and_then(|i| items.get(i)) else {
            return false;
        };
        let [value, min, max, step] = ctrl.range;
        let next = match key {
            Key::Named(NamedKey::Escape) => {
                self.view.access_focus = None;
                self.redraw();
                return true;
            }
            Key::Named(NamedKey::Space | NamedKey::Enter) if step == 0. => 0.,
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowRight) if step > 0. => {
                (value + step).min(max)
            }
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowLeft) if step > 0. => {
                (value - step).max(min)
            }
            _ => return false,
        };
        let action = ctrl.action.clone();
        self.mac_action(&action, next, el);
        true
    }
    pub fn access_action(&mut self, key: &str, value: f64, el: &ActiveEventLoop) {
        let index = key
            .rsplit_once('-')
            .and_then(|(_, v)| v.parse::<usize>().ok());
        match key {
            "ax-mute" => self.send(Command::Mute),
            "ax-tab-0" | "ax-tab-1" | "ax-tab-2" => self.view.drawer_tab = index.unwrap(),
            "ax-volume" => self.send(Command::Volume(value as f32 / 100.)),
            "ax-balance" => self.send(Command::Balance(value as f32 / 100.)),
            "ax-eq" => self.send(Command::Eq),
            "ax-auto" => self.send(Command::AutoEq),
            "ax-presets" => self.open_presets(),
            "ax-add" => self.action(editor::Action::Add),
            _ if key.starts_with("ax-jump-")
                && matches!(self.view.editor.dialog, Some(editor::Dialog::Jump(_))) =>
            {
                let button = match key {
                    "ax-jump-previous" => NamedKey::ArrowUp,
                    "ax-jump-next" => NamedKey::ArrowDown,
                    "ax-jump-play" => NamedKey::Enter,
                    "ax-jump-cancel" => NamedKey::Escape,
                    _ => return,
                };
                self.playlist_key(Panel::Playlist, &Key::Named(button));
            }
            "ax-dismiss" => self.view.menu = None,
            _ if key.starts_with("ax-gain-") => {
                if let Some(i) = index {
                    self.send(Command::Gain(i, value as f32))
                }
            }
            "ax-stream-add" => self.open_radio(""),
            "ax-speed" => self.open_speed_menu(),
            "ax-local" => self.send(Command::Stop),
            _ if key.starts_with("ax-stream-") => {
                if let Some(i) = index {
                    self.send(if i == self.state.stream_index {
                        Command::Toggle
                    } else {
                        Command::StreamRow(i)
                    });
                }
            }
            _ if key.starts_with("ax-row-") => {
                if let Some(i) = self
                    .view
                    .editor
                    .list
                    .rows
                    .iter()
                    .position(|r| Some(r.id as usize) == index)
                {
                    self.view.editor.list.select(i, false, false);
                    self.play_row(i);
                }
            }
            _ if key.starts_with("ax-transport-") => {
                if let Some(i) = index {
                    self.transport(i)
                }
            }
            _ if key.starts_with("ax-shade-") || key.starts_with("ax-close-") => {
                if let Some(&p) = index.and_then(|i| PANELS.get(i)) {
                    if key.starts_with("ax-close-") {
                        self.close(p, el)
                    } else {
                        self.shade(p)
                    }
                }
            }
            _ => {
                if let Some(y) = index
                    && let Some(x) = key.split('-').nth(2).and_then(|x| x.parse().ok())
                {
                    if key.starts_with("ax-setup-") && self.setup.display.is_some() {
                        self.setup_click(x, y);
                        self.setup.redraw();
                    }
                    if key.starts_with("ax-museum-") {
                        self.museum_click(x, y);
                    }
                    if key.starts_with("ax-library-") {
                        self.access_library(x, y);
                    }
                }
            }
        }
        self.redraw();
    }
}

#[test]
fn skin_controls_follow_layout_and_transport() {
    let mut v = View::default();
    let mut s = State::default();
    assert!(
        !Tree::skin(Panel::Main, &s, &v)
            .controls
            .iter()
            .any(|c| c.action == "seek")
    );
    s.duration = 45.;
    s.status = Status::Playing;
    assert!(
        Tree::skin(Panel::Main, &s, &v)
            .controls
            .iter()
            .any(|c| c.action == "seek")
    );
    assert_eq!(
        Tree::skin(Panel::Eq, &s, &v)
            .controls
            .iter()
            .filter(|c| c.range[3] > 0.)
            .count(),
        11
    );
    v.editor.dialog = Some(editor::Dialog::Jump("jazz".into()));
    let dialog = Tree::skin(Panel::Playlist, &s, &v);
    assert!(dialog.controls[0].label.contains("No match"));
    assert!(
        dialog
            .controls
            .iter()
            .any(|c| c.action == "ax-jump-previous")
    );
    assert!(!dialog.controls.iter().any(|c| c.action == "ax-add"));
    v.editor.dialog = None;
    v.editor.list.insert(
        crate::list::load(vec!["One.flac".into(), "Two.flac".into()]).unwrap(),
        true,
    );
    for size in [11, 15, 18] {
        v.display.playlist_size = size;
        let tree = Tree::skin(Panel::Playlist, &s, &v);
        let rows: Vec<_> = tree
            .controls
            .iter()
            .filter(|c| c.action.starts_with("ax-row-"))
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].rect[1], 22 + size);
        assert_eq!(rows[1].rect[3], size - 1);
    }
    for shade in [false, true] {
        v.shade = [shade; 3];
        for panel in PANELS {
            let tree = Tree::skin(panel, &s, &v);
            assert!(!tree.controls.is_empty());
            for c in tree.controls {
                let [x, y, w, h] = c.rect;
                assert!(
                    !c.label.is_empty()
                        && w > 0
                        && h > 0
                        && x + w <= tree.width
                        && y + h <= tree.height,
                    "{} {:?}",
                    c.action,
                    c.rect
                );
            }
        }
    }
}
