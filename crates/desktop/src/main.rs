//! Native desktop preview. All input coordinates are logical skin pixels.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[cfg(target_os = "macos")]
mod accessibility;
mod audio;
mod controls;
mod cursor;
#[cfg(target_os = "macos")]
mod disk;
mod download;
mod editor;
#[cfg(target_os = "macos")]
mod file_info;
#[cfg(target_os = "macos")]
mod file_types;
mod layout;
mod library;
mod list;
#[cfg(target_os = "macos")]
mod macos;
mod museum;
#[cfg(target_os = "macos")]
mod offline;
#[cfg(target_os = "macos")]
mod plugins;
mod presets;
mod profile;
#[cfg(target_os = "macos")]
mod remote;
mod scroll;
mod setup;
mod shape;
#[cfg(target_os = "macos")]
mod studio;
mod support;
mod updates;
#[cfg(target_os = "macos")]
mod video;
mod view;
mod windows;
use audio::{Command, State};
use std::{error::Error, path::PathBuf, rc::Rc, sync::mpsc::Sender};
use view::{BANDS, BUTTONS, Canvas, Menu, PANELS, Panel, View};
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
    Seek(SeekDrag),
    Gain(usize),
    Scroll,
    Resize,
    Rows(usize, i32),
    Move(layout::Frames, PhysicalPosition<f64>),
}
#[derive(Clone, Copy)]
struct SeekDrag {
    grab: f64,
    last: Option<f64>,
    pending: bool,
    next: std::time::Instant,
}

impl SeekDrag {
    fn new(grab: f64) -> Self {
        Self {
            grab,
            last: None,
            pending: false,
            next: std::time::Instant::now(),
        }
    }

    // Sample the latest pointer position on playback ticks, with one seek in flight.
    fn sample(
        &mut self,
        state: &State,
        target: f64,
        ack: Option<f64>,
        now: std::time::Instant,
    ) -> bool {
        if ack == self.last {
            self.pending = false;
        }
        // Avoid advancing the queue before the user releases the thumb.
        let ahead = target * state.duration + 0.15;
        if self.pending
            || now < self.next
            || state.status != Status::Playing
            || self.last == Some(target)
            || ahead >= state.duration
            || (!state.manual
                && yarixamp_core::audio::mixer::crossfade_due(
                    state.duration,
                    ahead,
                    state.sound.crossfade,
                ))
        {
            return false;
        }
        self.last = Some(target);
        self.pending = true;
        self.next = now + std::time::Duration::from_millis(65);
        true
    }
}

#[test]
fn drag_samples_only_the_latest_target_after_acknowledgement() {
    use std::time::Duration;
    let mut seek = SeekDrag::new(14.);
    let mut state = State {
        duration: 180.,
        status: Status::Playing,
        ..Default::default()
    };
    let start = seek.next;
    let later = start + Duration::from_millis(100);
    assert!(seek.sample(&state, 0.1, None, start));
    assert!(!seek.sample(&state, 0.2, None, later));
    assert!(!seek.sample(&state, 0.3, Some(0.2), later));
    assert!(seek.sample(&state, 0.4, Some(0.1), later));
    assert!(!seek.sample(&state, 0.5, Some(0.4), later + Duration::from_millis(10)));
    let end = later + Duration::from_millis(100);
    assert!(!seek.sample(&state, 0.4, None, end));
    assert!(!seek.sample(&state, 1., None, end));
    state.status = Status::Paused;
    assert!(!seek.sample(&state, 0.6, None, end));
    state.status = Status::Playing;
    assert!(seek.sample(&state, 0.7, None, end));
}

enum Message {
    Release(Result<semver::Version, String>),
    SkinDownload(Result<PathBuf, String>),
    Museum(museum::Update),
    OpenMuseum,
    #[cfg(target_os = "macos")]
    ServerAction(remote::Action),
    #[cfg(target_os = "macos")]
    ServerUpdate(remote::Update),
    #[cfg(target_os = "macos")]
    Mounted(PathBuf),
    #[cfg(target_os = "macos")]
    Disc(Box<disk::cd::Disc>, Option<String>),
    #[cfg(target_os = "macos")]
    Ripped(Vec<PathBuf>, Option<String>),
    #[cfg(target_os = "macos")]
    Writer(disk::Update),
    #[cfg(target_os = "macos")]
    WriteFrom(usize),
    #[cfg(target_os = "macos")]
    Info(file_info::Update),
    #[cfg(target_os = "macos")]
    Plugin(uuid::Uuid, plugins::Event),
    #[cfg(target_os = "macos")]
    TagResults(uuid::Uuid, Vec<bool>),
    #[cfg(target_os = "macos")]
    PluginRequest(plugins::Request),
    #[cfg(target_os = "macos")]
    PluginArt(std::sync::Arc<remote::Media>),
    #[cfg(target_os = "macos")]
    Prepare(plugins::gain::Prepare),
    #[cfg(target_os = "macos")]
    Mac(String, f64),
    #[cfg(target_os = "macos")]
    Finder(PathBuf, Option<bool>),
    #[cfg(target_os = "macos")]
    TypesChanged(String),
    #[cfg(target_os = "macos")]
    Stations(Result<Vec<yarixamp_core::library::Station>, String>),
    Outputs(Result<Vec<(String, String)>, String>),
    Library(library::Update),
    Player(Box<State>, Option<f64>),
    Loaded(
        Result<Vec<std::sync::Arc<list::Row>>, String>,
        bool,
        Option<usize>,
    ),
}
struct App {
    #[cfg(target_os = "macos")]
    plugins: plugins::Manager,
    #[cfg(target_os = "macos")]
    studio: Option<studio::Studio>,
    #[cfg(target_os = "macos")]
    servers: remote::Browser,
    #[cfg(target_os = "macos")]
    writer: disk::Writer,
    #[cfg(target_os = "macos")]
    art_generation: u64,
    #[cfg(target_os = "macos")]
    video: video::Screen,
    #[cfg(target_os = "macos")]
    probe: Option<video::probe::Probe>,
    setup: setup::Setup,
    library: library::Browser,
    #[cfg(target_os = "macos")]
    finder_enqueue: bool,
    profile: Option<profile::Profile>,
    origins: [Option<(i32, i32)>; 3],
    proxy: winit::event_loop::EventLoopProxy<Message>,
    displays: [Option<Display>; 3],
    cursors: cursor::Cursors,
    canvas: Canvas,
    dialog: Option<support::Dialog>,
    support_pending: bool,
    checking_release: Option<updates::Check>,
    // While downloading, a newer skin choice cancels application but keeps the cache.
    apply_download: Option<bool>,
    museum: Option<museum::Browser>,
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
    path.extension().is_some_and(|ext| {
        ["wsz", "msz", "wal"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    })
}
// A built-in selection is independent of the bundle location and portable root.
const AFTERGLOW: &str = "builtin:Afterglow";

impl App {
    fn send(&self, c: Command) {
        #[cfg(target_os = "macos")]
        if self.writer.route(&c, self) {
            return;
        }
        let _ = self.tx.send(c);
    }
    fn zoom(&mut self) {
        self.set_zoom(self.scale % 4 + 1);
    }
    fn set_zoom(&mut self, scale: usize) {
        self.scale = scale;
        self.scale_panels();
        #[cfg(target_os = "macos")]
        self.plugin_colors(true);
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
            if let Some(apply) = &mut self.apply_download {
                *apply = false;
            }
            #[cfg(target_os = "macos")]
            self.canvas.movie_skin();
            #[cfg(target_os = "macos")]
            self.plugin_colors(true);
            if self.canvas.selection().is_none() {
                self.view.display.random_skin = false
            }
        } else {
            assert!(!self.smoke, "Failed to load test skin");
            rfd::MessageDialog::new()
                .set_title("YarixAmp")
                .set_description(
                    "Unsupported or damaged skin. Choose a compatible WSZ, MSZ or WAL file.",
                )
                .show();
        }
        self.reset_cursors();
    }
    fn reset_cursors(&mut self) {
        self.setup.skin_name = self.canvas.selection().map(museum::skin_name);
        self.refresh_museum();
        #[cfg(target_os = "macos")]
        self.canvas.theme.apply_native();
        for d in [&mut self.library.display, &mut self.setup.display]
            .into_iter()
            .flatten()
        {
            d.painted = false;
            d.window.request_redraw();
        }
        if let Some(d) = &self.dialog {
            d.display.window.request_redraw();
        }
        self.cursors = Default::default();
        for d in self.displays.iter_mut().flatten() {
            d.window.set_cursor(winit::window::CursorIcon::Default);
            d.painted = false;
            d.mask_key = None;
            // Even a covered panel needs its first frame with the new skin.
            d.window.request_redraw();
        }
    }
    fn transport(&mut self, i: usize) {
        match i {
            0 => self.send(Command::Step(true)),
            1 if self.state.station.is_none() && self.view.editor.list.rows.is_empty() => {
                self.open()
            }
            1 => self.send(Command::Play),
            2 => self.send(Command::Pause),
            3 => self.send(Command::Stop),
            4 => self.send(Command::Step(false)),
            5 => self.open(),
            _ => {}
        }
    }
    fn seek_x(&self) -> f64 {
        let d = self.displays[Panel::Main as usize].as_ref().unwrap();
        d.cursor.x * view::WIDTH as f64 / d.window.inner_size().width.max(1) as f64
    }
    fn slide(&mut self, p: Panel, release: bool) {
        if let Some(Drag::Seek(seek)) = self.drag {
            let fraction = self.view.preview_seek(self.seek_x(), seek.grab);
            if release {
                self.drag = None;
                if !seek.pending || seek.last != Some(fraction) {
                    self.send(Command::Scrub(self.state.current, fraction));
                }
            }
            return self.win(p).request_redraw();
        }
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
                self.view
                    .scroll
                    .set((y - 29).clamp(0, track as i32) as usize * max / track);
                self.win(p).request_redraw();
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
            if menu == p && self.view.menu_kind == Menu::Main {
                return self.context_mouse(p, true, el);
            }
            if menu == p && (62..213).contains(&x) && (6..105).contains(&y) {
                let i = ((y - 6) / 9) as usize;
                if matches!(self.view.menu_kind, Menu::NamePreset | Menu::Rename(_)) {
                    match i {
                        6 => self.name_key(&Key::Named(NamedKey::Enter)),
                        8 => self.view.menu = None,
                        _ => {}
                    }
                } else if let Menu::Presets(index) = self.view.menu_kind {
                    if i == 0 {
                        self.preset_key(
                            index,
                            &Key::Named(if x < 111 {
                                NamedKey::ArrowLeft
                            } else {
                                NamedKey::ArrowRight
                            }),
                        );
                    } else {
                        let row = index / presets::PAGE * presets::PAGE + i - 1;
                        if row >= presets::USERS && x >= 193 {
                            self.delete_preset(row);
                        } else {
                            self.select_preset(row);
                        }
                    }
                }
            } else {
                self.view.menu = None;
            }
            self.redraw();
            return;
        }
        self.view.menu_kind = Menu::Main;
        if y < 14 {
            match (p, right) {
                (_, 1..=11) => self.close(p, el),
                (_, 12..=21) => self.shade(p),
                (Panel::Main, 22..=31) => self.minimize(),
                (Panel::Main, _) if (4..=15).contains(&x) && h != 14 => self.open_context(p, false),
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
                    (253..=265, 91..=105) => {
                        if !self.setup.library.bolt_library {
                            self.show_dialog(el, support::Kind::About)
                        } else {
                            self.open_library(el)
                        }
                    }
                    (24..=99, 43..=58) => self.send(Command::CycleVisual),
                    (10..=18, 47..=54) => self.zoom(),
                    (39..=99, 26..=39) => self.view.remaining = !self.view.remaining,
                    (107..=174, 57..=69) => self.drag = Some(Drag::Volume),
                    (177..=214, 57..=69) => self.drag = Some(Drag::Balance),
                    (16..=263, 72..=81) => {
                        self.drag = self
                            .view
                            .seek_grab(&self.state, self.seek_x())
                            .map(|grab| Drag::Seek(SeekDrag::new(grab)));
                    }
                    (219..=241, 58..=69) => self.toggle(Panel::Eq),
                    (242..=264, 58..=69) => self.toggle(Panel::Playlist),
                    (164..=209, 89..=103) => self.send(Command::Shuffle),
                    (210..=237, 89..=103) => self.send(Command::Repeat),

                    _ => self.view.pressed = button(x, y),
                },
                Panel::Eq => match (x, y) {
                    (14..=39, 18..=30) => self.send(Command::Eq),
                    (40..=71, 18..=29) => self.send(Command::AutoEq),
                    (217..=261, 18..=30) => self.open_presets(),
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
        let row = self.view.scroll.row().saturating_add_signed(delta);
        self.view.scroll.set(row.min(self.view.max_scroll()));
        self.win(Panel::Playlist).request_redraw();
    }
    fn close(&mut self, p: Panel, el: &ActiveEventLoop) {
        if p == Panel::Main {
            el.exit()
        } else {
            self.toggle(p)
        }
    }
    fn minimize(&self) {
        #[cfg(target_os = "macos")]
        for d in self.displays[1..].iter().flatten() {
            d.window.set_visible(false);
        }
        self.win(Panel::Main).set_minimized(true);
    }
    fn pick_skin(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Winamp skins", &["wsz", "msz", "wal"])
            .pick_file()
        {
            self.change_skin(Some(&path));
        }
    }

    fn key(&mut self, p: Panel, key: Key, el: &ActiveEventLoop) {
        if self.view.menu == Some(p) && self.view.menu_kind == Menu::Main {
            return self.context_key(p, &key, el);
        }
        if self.view.menu == Some(p)
            && matches!(self.view.menu_kind, Menu::NamePreset | Menu::Rename(_))
        {
            self.name_key(&key);
            return;
        }
        if self.view.menu == Some(p)
            && let Menu::Presets(index) = self.view.menu_kind
        {
            self.preset_key(index, &key);
            return;
        }
        #[cfg(target_os = "macos")]
        if self.access_key(p, &key, el) {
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
                "," => self.show_settings(el),
                "f" if p == Panel::Eq => self.open_presets(),
                "g" if p == Panel::Eq => self.send(Command::AutoEq),
                "u" => self.open_setup(el),
                "m" => self.open_library(el),
                "n" => self.open_context(p, true),
                "h" => self.open_context(p, false),
                "z" => self.transport(0),
                "x" => self.transport(1),
                "c" => self.transport(2),
                "v" => self.transport(3),
                "b" => self.transport(4),
                "o" | "l" => self.open(),
                "k" => self.pick_skin(),
                "0" => self.classic(false),
                "9" => self.change_skin(None),
                "a" => self.pin(),
                "w" => self.shade(p),
                "d" => self.zoom(),
                "1" | "2" | "3" | "4" => self.set_zoom(c.parse().unwrap()),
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
        #[cfg(target_os = "macos")]
        self.servers.disconnect();
        #[cfg(target_os = "macos")]
        self.writer.shutdown();
        #[cfg(target_os = "macos")]
        {
            self.plugins = Default::default();
            self.studio = None;
        }
        if let Err(e) = self.save_profile() {
            assert!(!self.smoke, "Could not save test profile: {e}");
            profile::warn(format!("Could not save desktop profile: {e}"));
        }
    }
    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.sync_windows(el);
        self.scale_panels();
        #[cfg(target_os = "macos")]
        {
            self.canvas.theme.apply_native();
            self.mac_menu();
            self.plugin_colors(true);
            self.extension_menus();
        }
        if self.smoke {
            self.open_library(el);
            self.open_setup(el);
            if std::env::var_os("YARIXAMP_TEST_UPGRADE").is_some() {
                self.open_museum(el);
            }
        }
    }
    fn user_event(&mut self, _el: &ActiveEventLoop, message: Message) {
        let state = match message {
            Message::Release(result) => return self.release_result(result),
            Message::OpenMuseum => return self.open_museum(_el),
            Message::SkinDownload(result) => return self.finish_skin_download(result),
            Message::Museum(update) => {
                if let Some(browser) = &mut self.museum {
                    browser.update(update);
                }
                return;
            }
            #[cfg(target_os = "macos")]
            Message::ServerAction(action) => return self.server_action(action),
            #[cfg(target_os = "macos")]
            Message::ServerUpdate(update) => return self.servers.update(update),
            #[cfg(target_os = "macos")]
            Message::Prepare(request) => return self.plugins.prepare(request),
            #[cfg(target_os = "macos")]
            Message::PluginArt(media) => {
                if self
                    .state
                    .playing_row
                    .as_ref()
                    .and_then(|(_, r)| r.remote.as_ref())
                    .is_some_and(|m| std::sync::Arc::ptr_eq(m, &media))
                {
                    self.album_art(false)
                }
                return;
            }
            #[cfg(target_os = "macos")]
            Message::PluginRequest(req) => return self.plugins.request(req),
            #[cfg(target_os = "macos")]
            Message::Plugin(id, event) => return self.plugin_event(id, event),
            #[cfg(target_os = "macos")]
            Message::TagResults(id, results) => return self.tag_results(id, results),
            #[cfg(target_os = "macos")]
            Message::Mac(name, value) => return self.mac_action(&name, value, _el),
            #[cfg(target_os = "macos")]
            Message::TypesChanged(status) => {
                profile::warn(status);
                return;
            }
            #[cfg(target_os = "macos")]
            Message::Finder(path, enqueue) => {
                self.check_audio |= self.smoke && !is_skin(&path);
                self.mac_action("front", 0., _el);
                self.files.push(path);
                self.view.editor.append_drop = enqueue.unwrap_or(self.finder_enqueue)
                    && !self.view.editor.list.rows.is_empty();
                return;
            }
            #[cfg(target_os = "macos")]
            Message::Stations(rows) => {
                self.setup.radio.loaded(rows);
                self.setup.redraw();
                return;
            }
            Message::Outputs(outputs) => {
                self.setup.outputs(outputs, &self.state);
                #[cfg(target_os = "macos")]
                macos::output_menu(&self.setup.devices, self.state.output.as_deref());
                if std::mem::take(&mut self.setup.refresh_again) {
                    self.refresh_outputs();
                }
                return;
            }
            #[cfg(target_os = "macos")]
            Message::Info(update) => return self.info_update(update),
            Message::Library(update) => {
                self.library_update(update);
                return;
            }
            #[cfg(target_os = "macos")]
            Message::Mounted(path) => return self.open_cd(Some(path)),
            #[cfg(target_os = "macos")]
            Message::Disc(cd, error) => {
                if let Some(e) = error {
                    profile::warn(e);
                }
                return self.show_cd(*cd);
            }
            #[cfg(target_os = "macos")]
            Message::Ripped(files, name) => return self.add_ripped(files, name),
            #[cfg(target_os = "macos")]
            Message::Writer(update) => return self.writer.update(update),
            #[cfg(target_os = "macos")]
            Message::WriteFrom(index) => return self.write_on_play(index),
            Message::Player(s, scrubbed) => {
                // Keep the preview through queued playback ticks until this seek completes.
                if s.current != self.state.current
                    || s.status == Status::Stopped
                    || s.station.is_some()
                {
                    if matches!(self.drag, Some(Drag::Seek(_))) {
                        self.drag = None;
                    }
                    self.view.seek_preview = None;
                } else if let Some(Drag::Seek(seek)) = &mut self.drag {
                    if let Some(target) = self.view.seek_preview
                        && seek.sample(&s, target, scrubbed, std::time::Instant::now())
                    {
                        self.send(Command::Scrub(s.current, target));
                    }
                } else if scrubbed.is_some() && self.view.seek_preview == scrubbed {
                    self.view.seek_preview = None;
                }
                *s
            }
            Message::Loaded(rows, replace, start) => {
                self.view.editor.busy = false;
                match (rows, start) {
                    (Ok(rows), Some(i)) => {
                        self.insert_tracks(rows, replace, Some(i));
                        self.redraw();
                    }
                    (rows, _) => self.imported(rows, replace),
                }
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
            self.view.scroll.set(
                i.saturating_sub(self.view.rows() / 2)
                    .min(self.view.max_scroll()),
            );
        }
        let old = &self.state;
        #[cfg(target_os = "macos")]
        if old.output != state.output {
            self.setup.active_output(&state);
            macos::output_menu(&self.setup.devices, state.output.as_deref());
        }
        if old.sound != state.sound
            || old.output != state.output
            || old.error != state.error
            || old.shuffle != state.shuffle
            || old.repeat != state.repeat
            || old.auto_eq != state.auto_eq
            || old.eq != state.eq
            || old.manual != state.manual
        {
            self.setup.redraw();
        }
        let eq_changed = old.eq != state.eq
            || old.auto_eq != state.auto_eq
            || old.gains != state.gains
            || old.volume != state.volume
            || old.balance != state.balance;
        let seconds = |s: &State| {
            if self.view.remaining && s.station.is_none() {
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
        #[cfg(target_os = "macos")]
        if !self.smoke {
            macos::now_playing(&self.state, &state);
        }
        #[cfg(target_os = "macos")]
        let art_changed = changed || self.state.station.is_some() != state.station.is_some();
        #[cfg(target_os = "macos")]
        if self.view.display.random_skin
            && state.status == Status::Playing
            && state.station.is_none()
            && (changed || self.state.status == Status::Stopped)
            && let Some(current) = self.canvas.selection()
            && let Some(dir) = current.parent()
            && let Ok(files) = std::fs::read_dir(dir)
        {
            let candidates: Vec<_> = files
                .flatten()
                .filter(|f| {
                    is_skin(&f.path())
                        && f.path() != *current
                        && f.file_type().is_ok_and(|t| t.is_file())
                })
                .take(4096)
                .collect();
            if !candidates.is_empty() {
                let i = uuid::Uuid::new_v4().as_u128() as usize % candidates.len();
                let path = candidates[i].path();
                if self.canvas.select(Some(&path)) {
                    self.canvas.movie_skin();
                    self.reset_cursors();
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(s) = &mut self.studio
            && let Err(e) = s.tick(&state)
        {
            self.studio = None;
            profile::warn(e);
        }
        #[cfg(target_os = "macos")]
        self.plugins.publish(&self.state, &state);
        self.state = state;
        #[cfg(target_os = "macos")]
        if art_changed {
            self.album_art(false);
        }
        #[cfg(target_os = "macos")]
        self.update_video();
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if el.exiting() {
            return;
        }
        self.sync_windows(el);
        if std::mem::take(&mut self.check_monitors) {
            self.sync_monitors(el);
        }
        if self.support_pending
            && self.dialog.is_none()
            && self.displays[0].as_ref().is_some_and(|d| d.painted)
        {
            self.support_pending = false;
            if let Some(profile) = &self.profile {
                if self.setup.updates.frequency.is_none() {
                    self.show_dialog(el, support::Kind::Updates);
                    self.support_pending = self.dialog.is_some();
                } else if support::first_offer(&profile.dir) {
                    self.show_dialog(el, support::Kind::Invite);
                }
            }
        }
        self.animate_cursor(el);
        if let Some(browser) = &mut self.museum {
            browser.blink(el);
        }
        self.library.blink(el);
        #[cfg(target_os = "macos")]
        self.setup.blink_radio(el);
        self.scheduled_updates(el);
        #[cfg(target_os = "macos")]
        self.refresh_paused_frame(el);
        #[cfg(target_os = "macos")]
        self.plugin_selection();
        self.scan_dropped_folders();
        if self.smoke
            && self.museum.as_ref().is_none_or(museum::Browser::ready)
            && self.library.ready()
            && self.setup.ready()
            && self.files.is_empty()
            && self
                .displays
                .iter()
                .all(|d| d.as_ref().is_some_and(|d| d.painted))
            && (!self.check_audio || self.state.position > 0. || self.state.error.is_some())
        {
            #[cfg(target_os = "macos")]
            {
                if self.probe.is_some() {
                    assert!(
                        self.state.clip.is_some() && self.state.status != Status::Stopped,
                        "Expected video playback: {:?} {:?} {} {}",
                        self.state.status,
                        self.state.error,
                        self.state.position,
                        self.state.title
                    );
                    assert!(
                        self.video.ready
                            || self.state.position < 8.
                            || self.probe.as_ref().unwrap().tested_tracks,
                        "Video presentation failed"
                    );
                    if self.video.ready {
                        self.probe_tracks();
                    }
                    return;
                }
                if self.state.clip.is_some() && !self.video.ready {
                    assert!(
                        self.state.status != Status::Stopped && self.state.position < 8.,
                        "Movie never presented a frame"
                    );
                    return;
                }
                if self.video.ready {
                    if self.state.status == Status::Playing {
                        self.send(Command::RemotePause);
                        return;
                    }
                    assert_eq!(self.state.status, Status::Paused);
                    println!("Video frame ready at {:.3} s", self.state.position);
                }
                self.verify_window_moves();
                if std::env::var_os("YARIXAMP_TEST_UPGRADE").is_some() {
                    let browser = self.museum.as_ref().expect("Offline Skin Museum");
                    browser.display.verify_access();
                    self.museum_click(100, 150);
                    self.museum_event(WindowEvent::RedrawRequested);
                    self.museum.as_ref().unwrap().display.verify_access();
                    self.museum_event(WindowEvent::CloseRequested);
                    self.verify_dialogs(el);
                    self.verify_dropdowns();
                }
                if std::env::var_os("YARIXAMP_TEST_STUDIO").is_some() {
                    self.verify_studio();
                }
            }
            #[cfg(target_os = "macos")]
            {
                for d in self
                    .displays
                    .iter()
                    .flatten()
                    .chain(self.setup.display.iter())
                    .chain(self.library.display.iter())
                {
                    d.verify_access();
                }
                eprintln!("Accessibility checks passed for five windows");
            }
            if self.check_audio && self.state.position > 0. && self.view.bookmarks.is_empty() {
                self.open_context(Panel::Main, true);
                self.key(Panel::Main, Key::Named(NamedKey::ArrowRight), el);
                self.key(Panel::Main, Key::Named(NamedKey::Enter), el);
                assert_eq!(self.view.bookmarks.len(), 1);
            }
            el.exit();
        }

        if !self.files.is_empty() && !self.view.editor.busy {
            let files = std::mem::take(&mut self.files);
            #[cfg(target_os = "macos")]
            let files = files
                .into_iter()
                .filter(|p| {
                    if plugins::is_package(p) {
                        self.install_plugin(p);
                        false
                    } else {
                        true
                    }
                })
                .collect::<Vec<_>>();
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
        if self
            .museum
            .as_ref()
            .is_some_and(|b| b.display.window.id() == id)
        {
            return self.museum_event(event);
        }
        if self
            .dialog
            .as_ref()
            .is_some_and(|d| d.display.window.id() == id)
        {
            return self.dialog_event(event);
        }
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
        if !(cfg!(target_os = "macos")
            && matches!(self.drag, Some(Drag::Move(..)))
            && matches!(event, WindowEvent::Moved(_)))
            && matches!(
                event,
                WindowEvent::Moved(_)
                    | WindowEvent::Resized(_)
                    | WindowEvent::ScaleFactorChanged { .. }
                    | WindowEvent::Focused(true)
            )
        {
            self.check_monitors = true;
        }
        #[cfg(target_os = "macos")]
        if matches!(
            event,
            WindowEvent::Focused(false)
                | WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    ..
                }
        ) && self.view.access_focus.is_some_and(|f| f.0 == p)
        {
            self.view.access_focus = None;
            self.win(p).request_redraw();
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
                if self.view.menu == Some(p) {
                    self.view.menu = None;
                } else {
                    self.open_context(p, false);
                }
                self.redraw();
            }
            WindowEvent::Focused(false) => {
                self.view.editor.track_menu = false;
                self.view.editor.mods = Default::default();
                if self.source == p {
                    self.finish_drag();
                    self.view.editor.marker = None;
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
            WindowEvent::CursorLeft { .. } => {
                #[cfg(target_os = "macos")]
                if p == Panel::Main {
                    self.main_hover(false)
                }
                self.cursors.leave(p)
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.displays[i].as_mut().unwrap().cursor = position;
                if self.source == p && matches!(self.drag, Some(Drag::Seek(_))) {
                    return self.slide(p, false);
                }
                #[cfg(target_os = "macos")]
                if p == Panel::Main {
                    self.main_hover(true)
                }
                if self.view.menu == Some(p) && self.view.menu_kind == Menu::Main {
                    return self.context_mouse(p, false, el);
                }
                if matches!(self.drag, Some(Drag::Move(..))) {
                    if self.source == p {
                        self.slide(p, false);
                    }
                    return;
                }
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
                #[cfg(target_os = "macos")]
                self.stack_panels(p);
                self.source = p;
                self.press(p, el);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            } => {
                if std::mem::take(&mut self.view.editor.track_menu) && p == Panel::Playlist {
                    self.finish_playlist_menu();
                }
                if self.drag.is_some() && self.source == p {
                    self.slide(p, true);
                }
                self.finish_drag();
                if let Some(i) = self.view.pressed.take() {
                    let (x, y) = self.point(p);
                    if button(x, y) == Some(i) {
                        self.transport(i);
                    }
                    self.redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if p == Panel::Playlist {
                    let scale =
                        self.win(p).inner_size().height.max(1) as f64 / self.view.size(p).1 as f64;
                    let lines = if self.view.display.reverse_scroll {
                        -1
                    } else {
                        1
                    };
                    let max = self.view.max_scroll();
                    if self.view.scroll.wheel(delta, scale, 11, lines, max) {
                        self.win(p).request_redraw();
                    }
                } else {
                    let dy = match delta {
                        MouseScrollDelta::LineDelta(_, v) => v,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 10.,
                    };
                    let dy = if self.view.display.reverse_volume {
                        -dy
                    } else {
                        dy
                    };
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
                #[cfg(target_os = "macos")]
                if let Some(key) = self.mac_key(p, event) {
                    self.key(p, key, el);
                }
                #[cfg(not(target_os = "macos"))]
                self.key(p, event.logical_key, el)
            }
            #[cfg(target_os = "macos")]
            WindowEvent::Focused(true) => {
                if p == Panel::Main
                    && self.displays[1..]
                        .iter()
                        .flatten()
                        .any(|d| d.window.is_visible() == Some(false))
                {
                    for d in self.displays[1..].iter().flatten() {
                        d.window.set_visible(true);
                    }
                    self.win(Panel::Main).focus_window();
                }
                self.stack_panels(p);
            }
            WindowEvent::Occluded(hidden) => {
                #[cfg(feature = "benchmark")]
                if p == Panel::Main {
                    eprintln!("OCCLUDED {hidden} {}", self.state.position);
                }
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
                if let Err(error) = self.draw(p) {
                    assert!(!self.smoke, "Could not draw player window: {error}");
                    eprintln!("Could not draw player window: {error}");
                }
            }
            _ => {}
        }
    }
}

fn open_browser(url: &'static str) {
    #[cfg(target_os = "macos")]
    if !std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .is_ok_and(|s| s.success())
    {
        profile::warn(format!("Could not open the browser. Visit {url}"));
    }
    #[cfg(not(target_os = "macos"))]
    std::thread::spawn(move || {
        #[cfg(windows)]
        let opened = {
            use std::ptr::{null, null_mut};
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            let wide = url.encode_utf16().chain([0]).collect::<Vec<_>>();
            unsafe {
                ShellExecuteW(null_mut(), null(), wide.as_ptr(), null(), null(), 1) as isize > 32
            }
        };
        #[cfg(not(windows))]
        let opened = std::process::Command::new("xdg-open")
            .arg(url)
            .status()
            .is_ok_and(|s| s.success());
        if !opened {
            rfd::MessageDialog::new()
                .set_title("Could not open browser")
                .set_description(url)
                .show();
        }
    });
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1).peekable();
    // Windows batch files forward %* unchanged even after SHIFT.
    args.next_if(|arg| arg == "--gui");
    if args.next_if(|arg| arg == "--version").is_some() {
        println!("YarixAmp Desktop {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    #[cfg(target_os = "linux")]
    let exe = profile::appimage_exe(
        exe,
        std::env::var_os("APPDIR").map(PathBuf::from),
        std::env::var_os("APPIMAGE").map(PathBuf::from),
    );
    let skin = skin::load_wsz(include_bytes!("../../../resources/Afterglow.wsz"))
        .ok_or("Invalid built-in Afterglow skin")?;
    let smoke = args.next_if(|arg| arg == "--smoke-test").is_some();
    #[cfg(target_os = "macos")]
    let probe = (smoke && args.next_if(|arg| arg == "--video-sync").is_some())
        .then(video::probe::Probe::new);
    let portable = args.next_if(|arg| arg == "--portable").is_some();
    let files: Vec<_> = args.map(PathBuf::from).collect();
    let el = EventLoop::<Message>::with_user_event().build()?;
    #[cfg(target_os = "macos")]
    macos::install(el.create_proxy());
    let mut app = App {
        #[cfg(target_os = "macos")]
        plugins: Default::default(),
        #[cfg(target_os = "macos")]
        studio: None,
        #[cfg(target_os = "macos")]
        video: Default::default(),
        #[cfg(target_os = "macos")]
        probe,
        setup: Default::default(),
        #[cfg(target_os = "macos")]
        art_generation: 0,
        #[cfg(target_os = "macos")]
        servers: Default::default(),
        #[cfg(target_os = "macos")]
        writer: Default::default(),
        library: Default::default(),
        #[cfg(target_os = "macos")]
        finder_enqueue: false,
        profile: None,
        origins: [None; 3],
        proxy: el.create_proxy(),
        monitors: vec![],
        check_monitors: true,
        displays: [None, None, None],
        cursors: Default::default(),
        canvas: Canvas::new(skin),
        dialog: None,
        support_pending: !smoke && !cfg!(feature = "benchmark"),
        checking_release: None,
        apply_download: None,
        museum: None,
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
        scale: 1,
        check_audio: smoke && files.iter().any(|p| !is_skin(p)),
        files,
        smoke,
    };
    let scratch = smoke.then(tempfile::tempdir).transpose()?;
    if let Some(dir) = &scratch {
        let exe = dir.path().join("player");
        let recovery = std::env::var_os("YARIXAMP_TEST_RECOVERY").is_some();
        if recovery {
            let profile = profile::Profile::open(&exe, true)?;
            std::fs::write(profile.dir.join("session.json"), b"{")?;
            std::fs::write(profile.dir.join("settings.toml"), b"[broken")?;
        } else if std::env::var_os("YARIXAMP_TEST_UPGRADE").is_some() {
            let profile = profile::Profile::open(&exe, true)?;
            std::fs::write(
                profile.dir.join("settings.toml"),
                include_str!("../tests/settings-v1.toml"),
            )?;
        }
        app.restore(&exe, true)?;
        #[cfg(target_os = "macos")]
        if let Some(source) = std::env::var_os("YARIXAMP_TEST_PLUGINS") {
            plugins::Manager::smoke(
                &app.profile.as_ref().unwrap().dir,
                std::path::Path::new(&source),
            )?;
        }
        if recovery {
            app.view.display.reverse_volume = true;
        }
    } else if let Err(e) = app.restore(&exe, portable) {
        profile::warn(format!(
            "Profile unavailable. Changes will not be saved.\n{e}"
        ));
    }
    if let Some(profile) = &app.profile {
        app.setup.updates = updates::Schedule::read(&profile.dir);
    }
    #[cfg(feature = "benchmark")]
    if let Ok(scale) = std::env::var("YARIXAMP_BENCH_SCALE") {
        if let Some(path) = std::env::var_os("YARIXAMP_BENCH_SKIN") {
            assert!(app.canvas.select(Some(path.as_ref())));
        }
        app.scale = scale.parse()?;
        assert!((1..=4).contains(&app.scale));
        // A covered window stops drawing even while the audio worker advances.
        app.view.pinned = true;
        app.send(Command::Volume(0.));
    }
    #[cfg(target_os = "macos")]
    if !smoke {
        app.plugin_gain_mode();
        app.load_file_types();
        app.startup_scan();
    }
    el.run_app(&mut app)?;
    if let Some(dir) = scratch {
        app.profile = None;
        app.verify_saved(&dir.path().join("player"))?;
        println!(
            "Smoke test passed with {} tracks",
            app.view.editor.list.rows.len()
        );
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
