//! Native desktop preview. All input coordinates are logical skin pixels.
mod audio;
mod controls;
mod cursor;
mod editor;
mod layout;
mod library;
mod list;
mod profile;
mod setup;
mod shape;
mod view;
mod windows;
use audio::{Command, State};
use std::{error::Error, path::PathBuf, rc::Rc, sync::mpsc::Sender};
use view::{BANDS, BUTTONS, Canvas, PANELS, Panel, View};
use windows::Display;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};
use yarixamp_core::{player::Status, skin};

#[derive(Clone, Copy)]
enum Drag {
    Volume,
    Balance,
    Seek,
    Gain(usize),
    Scroll,
    Resize,
    Rows(usize, i32),
    Move(layout::Frames, PhysicalPosition<f64>),
}
enum Message {
    Outputs(Result<Vec<(String, String)>, String>),
    Library(library::Update),
    Player(Box<State>),
    Loaded(Result<Vec<std::sync::Arc<list::Row>>, String>, bool),
}
struct App {
    setup: setup::Setup,
    library: library::Browser,
    profile: Option<profile::Profile>,
    origins: [Option<(i32, i32)>; 3],
    skin_path: Option<PathBuf>,
    proxy: winit::event_loop::EventLoopProxy<Message>,
    displays: [Option<Display>; 3],
    cursors: cursor::Cursors,
    canvas: Canvas,
    view: View,
    state: State,
    tx: Sender<Command>,
    source: Panel,
    drag: Option<Drag>,
    scale: usize,
    files: Vec<PathBuf>,
    smoke: bool,
    check_audio: bool,
    monitors: Vec<layout::Rect>,
    check_monitors: bool,
}

fn is_skin(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wsz") || ext.eq_ignore_ascii_case("msz"))
}
impl App {
    fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }
    fn zoom(&mut self) {
        self.scale = self.scale % 4 + 1;
        self.resize();
    }
    fn shade(&mut self, p: Panel) {
        if p == Panel::Playlist {
            self.view.editor.dialog = None;
        }
        self.view.shade[p as usize] ^= true;
        self.resize();
    }
    fn change_skin(&mut self, path: Option<&std::path::Path>) {
        if self.canvas.select(path) {
            self.skin_path = path.map(PathBuf::from);
        } else {
            assert!(!self.smoke, "Failed to load test skin");
            rfd::MessageDialog::new()
                .set_title("YarixAmp Desktop")
                .set_description("Invalid skin. Choose a WSZ or MSZ with a complete main bitmap.")
                .show();
        }
        self.library.redraw();
        self.cursors = Default::default();
        for d in self.displays.iter_mut().flatten() {
            d.window.set_cursor(winit::window::CursorIcon::Default);
            d.painted = false;
            d.mask_key = None;
        }
        self.redraw();
    }
    fn transport(&mut self, i: usize) {
        match i {
            0 => self.send(Command::Step(true)),
            1 if self.view.editor.list.rows.is_empty() => self.open(),
            1 => self.send(Command::Play),
            2 => self.send(Command::Pause),
            3 => self.send(Command::Stop),
            4 => self.send(Command::Step(false)),
            5 => self.open(),
            _ => {}
        }
    }
    fn slide(&mut self, p: Panel, release: bool) {
        let (x, y) = self.point(p);
        let shade = self.view.shade[p as usize];
        match self.drag {
            Some(Drag::Rows(i, start)) => self.drag_rows(i, start, y, release),
            Some(Drag::Move(start, cursor)) if !release => self.move_group(p, start, cursor),
            Some(Drag::Resize) => {
                let (w, h) = self.view.size(p);
                let extra = (
                    ((x + 7 - 275).clamp(0, 500) as usize + 12) / 25 * 25,
                    ((y + 7 - 116).clamp(0, 580) as usize + 14) / 29 * 29,
                );
                if (w, h) != (275 + extra.0, 116 + extra.1) {
                    self.view.extra = extra;
                    self.resize();
                }
            }
            Some(Drag::Scroll) => {
                let max = self
                    .view
                    .editor
                    .list
                    .rows
                    .len()
                    .saturating_sub(self.view.rows());
                let track = self.view.size(p).1 - 76;
                self.view.scroll = (y - 29).clamp(0, track as i32) as usize * max / track;
                self.redraw();
            }
            Some(Drag::Volume) => self.send(Command::Volume(if shade {
                (x - 62) as f32 / 94.
            } else {
                (x - 114) as f32 / 54.
            })),
            Some(Drag::Balance) => self.send(Command::Balance(if shade {
                (x - 185) as f32 / 19.5
            } else {
                (x - 196) as f32 / 12.
            })),
            Some(Drag::Seek) if release => self.send(Command::Seek((x - 30) as f64 / 219.)),
            Some(Drag::Gain(i)) => self.send(Command::Gain(i, (69 - y) as f32 * 12. / 26.)),
            _ => {}
        }
    }
    fn press(&mut self, p: Panel, el: &ActiveEventLoop) {
        let (x, y) = self.point(p);
        let (w, h) = self.view.size(p);
        let right = w as i32 - x;
        let bottom = h as i32 - y;
        if p == Panel::Playlist && self.view.menu.is_none() && self.playlist_click(x, y) {
            return;
        }
        if let Some(menu) = self.view.menu {
            if menu == p && (62..213).contains(&x) && (6..105).contains(&y) {
                let i = ((y - 6) / 9) as usize;
                if self.view.preferences && i == 5 {
                    self.view.menu = None;
                    self.open_setup(el);
                } else if self.view.preferences {
                    if let Err(e) = self.preference(["", "s", "r", "i", "e"].get(i).unwrap_or(&""))
                    {
                        profile::warn(e);
                    }
                } else {
                    self.view.menu = None;
                    let key = ["o", "k", "0", "e", "p", "d", "w", "a", "m", "u", ","][i];
                    self.key(p, Key::Character(key.into()), el);
                }
            } else {
                self.view.menu = None;
            }
            self.redraw();
            return;
        }
        self.view.preferences = false;
        if y < 14 {
            match (p, right) {
                (_, 1..=11) => self.close(p, el),
                (_, 12..=21) => self.shade(p),
                (Panel::Main, 22..=31) => self.win(p).set_minimized(true),
                (Panel::Main, _) if (4..=15).contains(&x) && h != 14 => self.view.menu = Some(p),
                (Panel::Main, _) if h == 14 && (167..=226).contains(&x) => {
                    self.transport(((x - 167) / 9).min(5) as usize)
                }
                (Panel::Eq, _) if h == 14 && (61..158).contains(&x) => {
                    self.drag = Some(Drag::Volume)
                }
                (Panel::Eq, _) if h == 14 && (164..206).contains(&x) => {
                    self.drag = Some(Drag::Balance)
                }
                _ => self.begin_move(p),
            }
        } else {
            match p {
                Panel::Main => match (x, y) {
                    (24..=99, 43..=58) => self.send(Command::CycleVisual),
                    (10..=18, 47..=54) => self.zoom(),
                    (39..=99, 26..=39) => self.view.remaining = !self.view.remaining,
                    (107..=174, 57..=69) => self.drag = Some(Drag::Volume),
                    (177..=214, 57..=69) => self.drag = Some(Drag::Balance),
                    (16..=263, 72..=81) => self.drag = Some(Drag::Seek),
                    (219..=241, 58..=69) => self.toggle(Panel::Eq),
                    (242..=264, 58..=69) => self.toggle(Panel::Playlist),
                    (164..=209, 89..=103) => self.send(Command::Shuffle),
                    (210..=237, 89..=103) => self.send(Command::Repeat),

                    _ => self.view.pressed = button(x, y),
                },
                Panel::Eq => match (x, y) {
                    (14..=39, 18..=30) => self.send(Command::Eq),
                    (217..=261, 18..=30) => {
                        for i in 0..11 {
                            self.send(Command::Gain(i, 0.));
                        }
                    }
                    (_, 38..=100) => {
                        self.drag = BANDS
                            .iter()
                            .position(|&left| (left..left + 14).contains(&(x as usize)))
                            .map(Drag::Gain)
                    }
                    _ => {}
                },
                Panel::Playlist => match (x, bottom) {
                    (_, 1..=14) if right <= 14 => self.drag = Some(Drag::Resize),

                    (_, 7..=17) if (91..=146).contains(&right) => {
                        self.transport(((146 - right) / 9).min(5) as usize)
                    }
                    (_, 25..=37) if (5..=15).contains(&right) => {
                        self.scroll(if bottom >= 32 { -1 } else { 1 })
                    }
                    (_, 39..) if right <= 19 => self.drag = Some(Drag::Scroll),
                    _ => {}
                },
            }
        }
        self.slide(p, false);
        self.redraw();
    }
    fn scroll(&mut self, delta: isize) {
        self.view.scroll = self.view.scroll.saturating_add_signed(delta).min(
            self.view
                .editor
                .list
                .rows
                .len()
                .saturating_sub(self.view.rows()),
        );
        self.redraw();
    }
    fn close(&mut self, p: Panel, el: &ActiveEventLoop) {
        if p == Panel::Main {
            el.exit()
        } else {
            self.toggle(p)
        }
    }
    fn key(&mut self, p: Panel, key: Key, el: &ActiveEventLoop) {
        if self.view.preferences && self.view.menu == Some(p) {
            match key.as_ref() {
                Key::Character("u" | "U") => {
                    self.view.menu = None;
                    self.redraw();
                    self.open_setup(el);
                }
                Key::Character(c) => {
                    if let Err(e) = self.preference(&c.to_ascii_lowercase()) {
                        profile::warn(e);
                    }
                }
                Key::Named(NamedKey::Escape | NamedKey::Enter) => {
                    self.view.menu = None;
                    self.redraw();
                }
                _ => {}
            }
            return;
        }
        if self.playlist_key(p, &key) {
            return;
        }
        match key.as_ref() {
            Key::Named(NamedKey::Space) => {
                self.transport(if self.state.status == Status::Stopped {
                    1
                } else {
                    2
                })
            }
            Key::Named(NamedKey::Escape) => {
                if self.view.menu.take().is_none() && p != Panel::Main {
                    self.toggle(p);
                }
                self.redraw();
            }
            Key::Named(NamedKey::ArrowUp) => self.send(Command::Volume(self.state.volume + 0.05)),
            Key::Named(NamedKey::ArrowDown) => self.send(Command::Volume(self.state.volume - 0.05)),
            Key::Named(k @ (NamedKey::ArrowLeft | NamedKey::ArrowRight))
                if self.state.duration > 0. =>
            {
                let secs = if k == NamedKey::ArrowLeft { -5. } else { 5. };
                self.send(Command::Seek(
                    (self.state.position + secs) / self.state.duration,
                ));
            }
            Key::Character(c) => match c.to_ascii_lowercase().as_str() {
                "," => {
                    if self.view.shade[p as usize] {
                        self.shade(p);
                    }
                    self.view.preferences = true;
                    self.view.menu = Some(p);
                    self.redraw();
                }
                "u" => self.open_setup(el),
                "m" => self.open_library(el),
                "z" => self.transport(0),
                "x" => self.transport(1),
                "c" => self.transport(2),
                "v" => self.transport(3),
                "b" => self.transport(4),
                "o" | "l" => self.open(),
                "k" => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Classic skins", &["wsz", "msz"])
                        .pick_file()
                    {
                        self.change_skin(Some(&path));
                    }
                }
                "0" => self.change_skin(None),
                "a" => self.pin(),
                "w" => self.shade(p),
                "d" => self.zoom(),
                "1" | "2" | "3" | "4" => {
                    self.scale = c.parse().unwrap();
                    self.resize();
                }
                "p" => self.toggle(Panel::Playlist),
                "e" => self.toggle(Panel::Eq),
                "s" => self.send(Command::Shuffle),
                "r" => self.send(Command::Repeat),
                "q" => el.exit(),
                _ => {}
            },
            _ => {}
        }
    }
}
fn button(x: i32, y: i32) -> Option<usize> {
    BUTTONS.iter().position(|&(_, left, top)| {
        (left..left + 23).contains(&(x as usize)) && (top..top + 18).contains(&(y as usize))
    })
}

impl ApplicationHandler<Message> for App {
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Err(e) = self.save_profile() {
            assert!(!self.smoke, "Could not save test profile: {e}");
            profile::warn(format!("Could not save desktop profile: {e}"));
        }
    }
    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.sync_windows(el);
        if self.smoke {
            self.open_library(el);
            self.open_setup(el);
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, message: Message) {
        let state = match message {
            Message::Outputs(outputs) => {
                self.setup.outputs(outputs, &self.state);
                return;
            }
            Message::Library(update) => {
                self.library_update(update);
                return;
            }
            Message::Player(s) => *s,
            Message::Loaded(rows, replace) => {
                self.imported(rows, replace);
                return;
            }
        };
        let changed = state.current != self.state.current;
        if changed
            && self.view.editor.dialog.is_none()
            && self.drag.is_none()
            && let Some(i) = self
                .view
                .editor
                .list
                .rows
                .iter()
                .position(|r| r.id == state.current)
        {
            self.view.scroll = i.saturating_sub(self.view.rows() / 2).min(
                self.view
                    .editor
                    .list
                    .rows
                    .len()
                    .saturating_sub(self.view.rows()),
            );
        }
        let old = &self.state;
        if old.sound != state.sound || old.output != state.output || old.error != state.error {
            self.setup.redraw();
        }
        let eq_changed = old.eq != state.eq
            || old.gains != state.gains
            || old.volume != state.volume
            || old.balance != state.balance;
        let seconds = |s: &State| {
            if self.view.remaining {
                (s.duration - s.position) as usize
            } else {
                s.position as usize
            }
        };
        let playlist_changed = changed || seconds(old) != seconds(&state) || self.view.shade[2];
        for (d, dirty) in self
            .displays
            .iter()
            .zip([true, eq_changed, playlist_changed])
        {
            if dirty
                && let Some(d) = d
                && !d.hidden
            {
                d.window.request_redraw();
            }
        }
        self.state = state;
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.sync_windows(el);
        if std::mem::take(&mut self.check_monitors) {
            self.sync_monitors(el);
        }
        self.animate_cursor(el);
        self.scan_dropped_folders();
        if self.smoke
            && self.library.ready()
            && self.setup.ready()
            && self.files.is_empty()
            && self
                .displays
                .iter()
                .all(|d| d.as_ref().is_some_and(|d| d.painted))
            && (!self.check_audio || self.state.position > 0. || self.state.error.is_some())
        {
            el.exit();
        }

        if !self.files.is_empty() {
            let files = std::mem::take(&mut self.files);
            let (skins, audio): (Vec<_>, Vec<_>) =
                files.into_iter().partition(|path| is_skin(path));
            if let Some(skin) = skins.last() {
                self.change_skin(Some(skin));
            }
            if !audio.is_empty() {
                let replace = !self.view.editor.append_drop;
                self.import(audio, replace);
            }
            self.view.editor.append_drop = false;
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.setup.owns(id) {
            self.setup_event(event);
            return;
        }
        if self.library.owns(id) {
            self.library_event(event);
            return;
        }
        let Some(i) = self
            .displays
            .iter()
            .position(|d| d.as_ref().is_some_and(|d| d.window.id() == id))
        else {
            return;
        };
        let p = PANELS[i];
        if matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Focused(true)
        ) {
            self.check_monitors = true;
        }
        if let WindowEvent::Focused(focus) = event {
            self.view.inactive[i] = !focus;
            self.win(p).request_redraw();
        }
        if matches!(
            event,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } | WindowEvent::MouseWheel { .. }
        ) && !self.displays[i]
            .as_ref()
            .unwrap()
            .mask
            .contains(self.point(p))
        {
            return;
        }
        match event {
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                mut inner_size_writer,
            } => {
                let _ =
                    inner_size_writer.request_inner_size(self.size(p).to_physical(scale_factor));
                self.win(p).request_redraw();
            }
            WindowEvent::CloseRequested => self.close(p, el),
            WindowEvent::MouseInput {
                button: MouseButton::Right,
                state: ElementState::Pressed,
                ..
            } => {
                if p == Panel::Playlist {
                    self.view.editor.dialog = None;
                    if self.row_menu() {
                        return;
                    }
                }
                if self.view.shade[i] {
                    self.shade(p);
                }
                self.view.preferences = false;
                self.view.menu = if self.view.menu == Some(p) {
                    None
                } else {
                    Some(p)
                };
                self.redraw();
            }
            WindowEvent::Focused(false) => {
                if self.source == p {
                    self.drag = None;
                    self.view.editor.marker = None;
                    self.view.editor.mods = Default::default();
                    self.view.pressed = None;
                }
                if self.view.menu == Some(p) {
                    self.view.menu = None;
                }
                self.redraw();
            }
            WindowEvent::ModifiersChanged(m) => self.view.editor.mods = m.state(),
            WindowEvent::DroppedFile(path) => {
                self.view.editor.append_drop = p == Panel::Playlist;
                self.files.push(path);
            }
            WindowEvent::CursorLeft { .. } => self.cursors.leave(p),
            WindowEvent::CursorMoved { position, .. } => {
                self.displays[i].as_mut().unwrap().cursor = position;
                self.update_cursor(el, p);
                if self.source == p {
                    self.slide(p, false);
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                self.source = p;
                self.press(p, el);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            } => {
                if self.drag.is_some() && self.source == p {
                    self.slide(p, true);
                }
                self.drag = None;
                if let Some(i) = self.view.pressed.take() {
                    let (x, y) = self.point(p);
                    if button(x, y) == Some(i) {
                        self.transport(i);
                    }
                    self.redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, v) => v,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 10.,
                };
                if p == Panel::Playlist {
                    self.scroll(-dy.signum() as isize);
                } else {
                    self.send(Command::Volume(self.state.volume + dy * 0.04));
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && (!event.repeat
                        || (p == Panel::Playlist
                            && matches!(
                                event.logical_key,
                                Key::Named(
                                    NamedKey::Backspace | NamedKey::ArrowUp | NamedKey::ArrowDown
                                )
                            ))) =>
            {
                self.key(p, event.logical_key, el)
            }
            WindowEvent::Occluded(hidden) => {
                self.displays[i].as_mut().unwrap().hidden = hidden;
                if hidden {
                    self.cursors.leave(p);
                }
                if !hidden {
                    self.redraw();
                }
            }
            WindowEvent::Resized(_) => self.win(p).request_redraw(),
            WindowEvent::RedrawRequested => {
                self.draw(p).expect("present skin");
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--version")
    {
        println!("YarixAmp Desktop {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    let skin_path = if exe
        .parent()
        .is_some_and(|dir| dir.ends_with("Contents/MacOS"))
    {
        exe.with_file_name("../Resources/base-2.91.wsz")
    } else {
        PathBuf::from("YarixAmp/Resources/base-2.91.wsz")
    };
    let skin = skin::load(&skin_path).ok_or("Missing classic skin")?;
    let mut files: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let smoke = files.first().is_some_and(|p| p == "--smoke-test");
    if smoke {
        files.remove(0);
    }
    let portable = files.first().is_some_and(|p| p == "--portable");
    if portable {
        files.remove(0);
    }
    let el = EventLoop::<Message>::with_user_event().build()?;
    let mut app = App {
        setup: Default::default(),
        library: Default::default(),
        profile: None,
        origins: [None; 3],
        skin_path: None,
        proxy: el.create_proxy(),
        monitors: vec![],
        check_monitors: true,
        displays: [None, None, None],
        cursors: Default::default(),
        canvas: Canvas::new(skin),
        view: View {
            visible: [true, smoke, smoke],
            restore_session: true,
            resume_position: true,
            ..Default::default()
        },
        state: State::default(),
        tx: audio::spawn(el.create_proxy()),
        source: Panel::Main,
        drag: None,
        scale: 2,
        check_audio: smoke && files.iter().any(|p| !is_skin(p)),
        files,
        smoke,
    };
    let scratch = smoke.then(tempfile::tempdir).transpose()?;
    if let Some(dir) = &scratch {
        app.restore(&dir.path().join("player"), true)?;
    } else if let Err(e) = app.restore(&exe, portable) {
        profile::warn(format!(
            "Profile unavailable. Changes will not be saved.\n{e}"
        ));
    }
    #[cfg(feature = "benchmark")]
    if let Ok(scale) = std::env::var("YARIXAMP_BENCH_SCALE") {
        app.scale = scale.parse()?;
        assert!((1..=4).contains(&app.scale));
        app.send(Command::Volume(0.));
    }
    el.run_app(&mut app)?;
    if let Some(dir) = scratch {
        app.profile = None;
        app.verify_saved(&dir.path().join("player"))?;
    }
    if app.check_audio && app.state.position <= 0. {
        return Err(app
            .state
            .error
            .unwrap_or_else(|| "Playback did not start".into())
            .into());
    }
    Ok(())
}
