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
mod file_info;
#[cfg(target_os = "macos")]
mod file_types;
mod layout;
mod library;
mod list;
#[cfg(target_os = "macos")]
mod macos;
mod media;
#[cfg(any(not(target_os = "macos"), test))]
mod movie;
mod museum;
#[cfg(target_os = "macos")]
mod offline;
#[cfg(target_os = "macos")]
mod plugins;
#[cfg(any(windows, target_os = "linux"))]
mod portable_plugin;
#[cfg(all(test, target_os = "linux"))]
mod portal_test;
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
#[path = "video/tracks.rs"]
mod tracks;
#[cfg(any(windows, target_os = "linux"))]
mod tray;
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
    Resize(i32, i32),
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
    #[cfg(any(windows, target_os = "linux"))]
    PortablePlugin(uuid::Uuid, std::io::Result<serde_json::Value>),
    #[cfg(any(windows, target_os = "linux"))]
    Tray(tray::Action),
    #[cfg(any(windows, target_os = "linux"))]
    Media(media::Action),
    #[cfg(not(target_os = "macos"))]
    MovieTracks(WindowId, movie::Catalog),
    #[cfg(not(target_os = "macos"))]
    MovieCues(WindowId, Vec<(u32, yarixamp_core::video::Cue)>),
    #[cfg(not(target_os = "macos"))]
    Picture(WindowId, Result<Option<movie::Picture>, String>),
    #[cfg(any(windows, target_os = "linux"))]
    OpenFiles(Vec<PathBuf>),
    #[cfg(target_os = "linux")]
    Defaults(usize, Result<(), String>),
    Release(Result<updates::Update, String>),
    SkinDownload(Result<PathBuf, String>),
    Museum(museum::Update),
    #[cfg(feature = "wasm-plugins")]
    Wasm(Result<setup::wasm::Preview, String>),
    Catalog(Result<setup::catalog::Package, String>),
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
    Podcasts(Result<setup::podcasts::Update, &'static str>),
    Stations(Result<Vec<yarixamp_core::library::Station>, String>),
    Outputs(Result<Vec<(String, String)>, String>),
    Library(library::Update),
    Player(Box<State>, Option<f64>, Option<u64>),
    Loaded(
        Result<Vec<std::sync::Arc<list::Row>>, String>,
        bool,
        Option<usize>,
    ),
}
struct App {
    popup: Option<windows::popup::Popup>,
    #[cfg(any(windows, target_os = "linux"))]
    plugin: Option<portable_plugin::Running>,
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
    #[cfg(not(target_os = "macos"))]
    video: Option<movie::Screen>,
    #[cfg(target_os = "macos")]
    probe: Option<video::probe::Probe>,
    #[cfg(any(windows, target_os = "linux"))]
    controls: Option<media::Controls>,
    #[cfg(any(windows, target_os = "linux"))]
    tray: tray::Tray,
    setup: setup::Setup,
    library: library::Browser,
    #[cfg(target_os = "macos")]
    finder_enqueue: bool,
    profile: Option<profile::Profile>,
    geometry: windows::Geometry,
    origins: [Option<(i32, i32)>; 3],
    proxy: winit::event_loop::EventLoopProxy<Message>,
    displays: [Option<Display>; 3],
    cursors: cursor::Cursors,
    canvas: Canvas,
    #[cfg(not(target_os = "macos"))]
    tags: file_info::PanelState,
    dialog: Option<support::Dialog>,
    support_pending: bool,
    checking_release: Option<updates::Check>,
    // While downloading, a newer skin choice cancels application but keeps the cache.
    apply_download: Option<bool>,
    museum: Option<museum::Browser>,
    view: View,
    state: State,
    tx: Sender<Command>,
    stacked: bool,
    source: Panel,
    drag: Option<Drag>,
    scale: f64,
    files: Vec<PathBuf>,
    smoke: bool,
    check_audio: bool,
    monitors: Vec<layout::Rect>,
    #[cfg(target_os = "linux")]
    x11: Option<(x11rb::rust_connection::RustConnection, usize)>,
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

const INTERFACE_SCALES: [u16; 5] = [90, 100, 110, 125, 150];
const SCALES: [f64; 8] = [1., 1.25, 1.5, 1.75, 2., 2.5, 3., 4.];

impl App {
    fn send(&self, c: Command) {
        self.dispatch(c);
    }
    fn dispatch(&self, c: Command) -> bool {
        #[cfg(target_os = "macos")]
        if self.writer.route(&c, self) {
            return false;
        }
        self.tx.send(c).is_ok()
    }
    fn zoom(&mut self) {
        let next = SCALES.partition_point(|&value| value <= self.scale);
        self.set_zoom(SCALES[next % SCALES.len()]);
    }
    fn set_zoom(&mut self, scale: f64) {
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
        #[cfg(windows)]
        if self.displays[p as usize].is_some() {
            // Refresh the mask and newly exposed pixels in the same event as the resize.
            self.paint_panel(p);
        }
    }
    fn change_skin(&mut self, path: Option<&std::path::Path>) {
        if self.canvas.select(path) {
            if let Some(apply) = &mut self.apply_download {
                *apply = false;
            }
            #[cfg(target_os = "macos")]
            self.canvas.movie_skin();
            #[cfg(not(target_os = "macos"))]
            if let Some(screen) = &self.video {
                screen.display.window.request_redraw();
            }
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
        let modern = self.canvas.modern();
        if self.view.modern != modern {
            self.finish_drag();
            self.view.modern = modern;
            self.view.large_visual = false;
            self.view.drawer_tab = 0;
            if self.displays[0].is_some() {
                self.resize();
                if modern && self.view.visible[1] && !self.stacked {
                    let frames = self.frames();
                    self.place(layout::recover(
                        layout::drawer(frames, frames[1]),
                        &self.monitors,
                    ));
                }
            }
        }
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
        #[cfg(not(target_os = "macos"))]
        if let Some(d) = &self.tags.window {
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
    fn jump_seconds(&self, seconds: i32) {
        if let Some(target) = self.state.relative_seek(seconds) {
            self.send(Command::Seek(target));
        }
    }
    fn adjust_speed(&self, step: i16) {
        let mut sound = self.state.sound;
        sound.speed_percent = if step == 0 {
            100
        } else {
            sound
                .speed_percent
                .saturating_add_signed(step)
                .clamp(50, 300)
        };
        self.send(Command::Effects(sound));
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
        let p = self.source;
        let d = self.displays[self.display_index(p)].as_ref().unwrap();
        let width = self.view.size(p).0 as f64;
        let x = d.cursor.x * width / self.panel_rect(p).w.max(1) as f64;
        if p == Panel::Playlist && self.view.modern {
            24. + (x - 34.) * 218. / (width - 111.)
        } else {
            x
        }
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
            Some(Drag::Resize(right, bottom)) => {
                let (dx, dy) = if self.view.modern {
                    (354 - view::WIDTH as i32, 280 - view::HEIGHT as i32)
                } else {
                    (0, 0)
                };
                let extra = view::playlist_extra(
                    x.saturating_add(right).saturating_sub(dx),
                    y.saturating_add(bottom).saturating_sub(dy),
                );
                if self.view.extra != extra {
                    self.view.extra = extra;
                    self.resize();
                }
            }
            Some(Drag::Scroll) => {
                let (top, track) = if self.view.modern {
                    (50, self.view.size(p).1 - 85)
                } else {
                    (29, self.view.size(p).1 - 76)
                };
                let (scroll, max) = self.view.playlist_scroll(&self.state);
                scroll.set((y - top).clamp(0, track as i32) as usize * max / track);
                self.win(p).request_redraw();
            }
            Some(Drag::Volume) if self.view.modern => self.send(Command::Volume(if shade {
                (x - 172) as f32 / 40.
            } else {
                (x - 193) as f32 / 65.
            })),
            Some(Drag::Balance) if self.view.modern => {
                self.send(Command::Balance((x - 56) as f32 / 27.))
            }
            Some(Drag::Gain(i)) if self.view.modern => {
                self.send(Command::Gain(i, (45. - y as f32) * 24. / 57.))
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
    fn paint_panel(&mut self, p: Panel) {
        if let Err(error) = self.draw(p) {
            assert!(!self.smoke, "Could not draw player window: {error}");
            eprintln!("Could not draw player window: {error}");
        }
    }
    fn press(&mut self, p: Panel, el: &ActiveEventLoop) {
        let (x, y) = self.point(p);
        let (w, h) = self.view.size(p);
        let right = w as i32 - x;
        let bottom = h as i32 - y;
        if p == Panel::Playlist && self.view.menu.is_none() && self.playlist_click(x, y, el) {
            return;
        }
        if let Some(menu) = self.view.menu {
            if menu == p && (62..213).contains(&x) && (6..105).contains(&y) {
                let i = ((y - 6) / 9) as usize;
                if matches!(self.view.menu_kind, Menu::NamePreset | Menu::Rename(_)) {
                    match i {
                        6 => self.name_key(&Key::Named(NamedKey::Enter)),
                        8 => self.view.menu = None,
                        _ => {}
                    }
                }
            } else {
                self.view.menu = None;
            }
            self.redraw();
            return;
        }
        self.view.menu_kind = Menu::Main;
        if self.view.modern {
            use view::modern::Hit::*;
            match self.view.modern_hit(p, x, y) {
                Close => self.close(p, el),
                Shade => self.shade(p),
                Minimize => self.minimize(),
                Menu => self.open_context(p, false),
                Dropdown(view::modern::Heading::Sort, _) | List(_)
                    if self.state.station.is_some() => {}
                Dropdown(heading, left) => {
                    self.open_context(p, false);
                    self.view.context.dropdown = Some((heading, left));
                }
                Move => self.begin_move(p),
                About => self.show_dialog(el, support::Kind::About),
                Tab(i) => self.view.drawer_tab = i,
                Theme(i) => {
                    if i < self.canvas.skin().modern_themes.len() {
                        self.view.display.modern_theme = i
                    }
                }
                Option(i) => {
                    let d = &mut self.view.display;
                    let on = match i {
                        0 => &mut d.tips,
                        1 => &mut d.marquee,
                        2 => &mut d.peaks,
                        3 => &mut d.snap,
                        4 => &mut d.numbers,
                        _ => &mut self.view.remaining,
                    };
                    *on ^= true;
                }
                Transport(i) => self.view.pressed = Some(i),
                Volume => self.drag = Some(Drag::Volume),
                Balance => self.drag = Some(Drag::Balance),
                Seek => {
                    self.drag = self
                        .view
                        .seek_grab(&self.state, self.seek_x())
                        .map(|grab| Drag::Seek(SeekDrag::new(grab)))
                }
                Mute => self.send(Command::Mute),
                Shuffle => self.send(Command::Shuffle),
                Repeat => self.send(Command::CycleRepeat),
                Expand => {
                    self.view.large_visual ^= true;
                    self.resize();
                }
                Visual => self.send(Command::CycleVisual),
                Clock => self.view.remaining ^= true,
                Library => self.open_library(el),
                Playlist => self.toggle(Panel::Playlist),
                Drawer => self.toggle(Panel::Eq),
                Eq => self.send(Command::Eq),
                Auto => self.send(Command::AutoEq),
                Presets => self.open_presets(),
                Gain(i) => self.drag = Some(Drag::Gain(i)),
                List(i) => {
                    self.view.editor.track_menu = !self.view.display.single_click;
                    self.view.editor.dialog = Some(editor::Dialog::Menu(i));
                }
                Resize => self.drag = Some(Drag::Resize(right, bottom)),
                Scroll => self.drag = Some(Drag::Scroll),
                Blank => {}
            }
        } else if y < 14 {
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
                    (210..=237, 89..=103) => self.send(Command::CycleRepeat),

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
                    (_, 1..=14) if (1..=14).contains(&right) => {
                        self.drag = Some(Drag::Resize(right, bottom))
                    }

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
        let (scroll, max) = self.view.playlist_scroll(&self.state);
        scroll.set(scroll.row().saturating_add_signed(delta).min(max));
        self.win(Panel::Playlist).request_redraw();
    }
    fn close(&mut self, p: Panel, el: &ActiveEventLoop) {
        if p == Panel::Main {
            el.exit()
        } else {
            self.toggle(p)
        }
    }
    #[cfg(any(windows, target_os = "linux"))]
    fn minimize(&self) {
        let _ = self.proxy.send_event(Message::Tray(tray::Action::Hide));
    }
    #[cfg(not(any(windows, target_os = "linux")))]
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
                self.jump_seconds(self.state.arrow_seconds(k == NamedKey::ArrowLeft));
            }
            Key::Character(c) => match c.to_ascii_lowercase().as_str() {
                "[" => self.adjust_speed(-10),
                "]" => self.adjust_speed(10),
                "\\" => self.adjust_speed(0),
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
                "r" => self.send(Command::CycleRepeat),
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
        #[cfg(any(windows, target_os = "linux"))]
        {
            self.plugin = None;
            self.setup.manager.entries.clear();
        }
        self.capture_windows();
        #[cfg(target_os = "macos")]
        if self.profile.is_some() {
            macos::save_frames(&mut self.geometry);
        }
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
        #[cfg(any(windows, target_os = "linux"))]
        if self.tray.hidden {
            return;
        }
        if self.displays[0].is_none() {
            self.restore_positions(el);
        }
        self.sync_windows(el);
        #[cfg(any(windows, target_os = "linux"))]
        if !self.smoke && !cfg!(feature = "benchmark") && self.controls.is_none() {
            self.tray = tray::Tray::start(self.win(Panel::Main), self.proxy.clone());
            self.controls =
                media::Controls::start(self.win(Panel::Main), self.proxy.clone(), &self.state);
        }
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
            #[cfg(not(target_os = "macos"))]
            if let Some(path) = std::env::var_os("YARIXAMP_TEST_MOVIE") {
                self.open_movie(el, 0, path.into(), 0.);
            }
            if std::env::var_os("YARIXAMP_TEST_UPGRADE").is_some() {
                self.open_museum(el);
            }
        }
    }
    fn user_event(&mut self, _el: &ActiveEventLoop, message: Message) {
        let mut preview_finished = false;
        let state = match message {
            #[cfg(any(windows, target_os = "linux"))]
            Message::Tray(action) => return self.tray_action(_el, action),
            #[cfg(target_os = "linux")]
            Message::Defaults(page, result) => {
                self.setup.defaults_result(page, result);
                return;
            }
            #[cfg(any(windows, target_os = "linux"))]
            Message::PortablePlugin(token, event) => return self.portable_event(token, event),
            #[cfg(any(windows, target_os = "linux"))]
            Message::Media(action) => {
                if let Some(cmd) = action.command(&self.state) {
                    self.send(cmd);
                }
                return;
            }
            #[cfg(any(windows, target_os = "linux"))]
            Message::OpenFiles(files) => {
                self.files.extend(files);
                self.view.editor.append_drop = false;
                self.tray_action(_el, tray::Action::Show);
                return;
            }
            #[cfg(not(target_os = "macos"))]
            Message::MovieTracks(id, tracks) => return self.movie_tracks(id, tracks),
            #[cfg(not(target_os = "macos"))]
            Message::MovieCues(id, cues) => return self.movie_cues(id, cues),
            #[cfg(not(target_os = "macos"))]
            Message::Picture(id, frame) => return self.picture(id, frame),
            Message::Release(result) => return self.release_result(result),
            #[cfg(feature = "wasm-plugins")]
            Message::Wasm(result) => return self.wasm_ready(result),
            Message::Catalog(result) => return self.catalog_ready(result),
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
            Message::Podcasts(result) => return self.podcasts_ready(result),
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
            #[cfg(not(target_os = "macos"))]
            Message::Info(update) => return self.tag_update(_el, update),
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
            Message::Player(s, scrubbed, selected) => {
                #[cfg(not(target_os = "macos"))]
                if let Some(cmd) = self
                    .video
                    .as_mut()
                    .and_then(|screen| screen.scrub(&s, scrubbed))
                {
                    self.send(cmd)
                }
                if self
                    .view
                    .editor
                    .opening
                    .as_ref()
                    .is_some_and(|(id, _)| Some(*id) == selected)
                {
                    self.view.editor.opening = None;
                    preview_finished = true;
                }
                // Keep the preview through queued playback ticks until this seek completes.
                if s.current != self.state.current
                    || s.status == Status::Stopped
                    || s.station.as_ref().map(|v| &v.0) != self.state.station.as_ref().map(|v| &v.0)
                {
                    if matches!(self.drag, Some(Drag::Seek(_))) {
                        self.drag = None;
                    }
                    self.view.seek_preview = None;
                } else if let Some(Drag::Seek(seek)) = &mut self.drag {
                    if let Some(target) = self.view.seek_preview
                        && !s.podcast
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
            && self.view.editor.opening.is_none()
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
            let rows = self.view.rows();
            self.view.scroll.reveal(i, rows);
        }
        let old = &self.state;
        if !self.smoke
            && old.error != state.error
            && state.error.as_deref() == Some(yarixamp_core::live::AAC_UNAVAILABLE)
        {
            profile::warn(yarixamp_core::live::AAC_UNAVAILABLE);
        }
        #[cfg(target_os = "macos")]
        if old.output != state.output {
            self.setup.active_output(&state);
            macos::output_menu(&self.setup.devices, state.output.as_deref());
        }
        if (self.setup.podcasts_visible()
            && (old.episode != state.episode
                || !std::sync::Arc::ptr_eq(&old.listened, &state.listened)
                || !std::sync::Arc::ptr_eq(&old.podcasts, &state.podcasts)
                || (state.episode.is_some() && old.position as u64 != state.position as u64)))
            || old.sound != state.sound
            || old.output_hz != state.output_hz
            || old.output != state.output
            || old.error != state.error
            || old.shuffle != state.shuffle
            || old.repeat != state.repeat
            || old.repeat_one != state.repeat_one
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
            if self.view.remaining && (s.station.is_none() || s.podcast) {
                (s.duration - s.position) as usize
            } else {
                (s.position + s.window_start) as usize
            }
        };
        let stream_changed = old.station != state.station || old.stream_index != state.stream_index;
        if stream_changed && state.station.is_some() {
            self.view.editor.dialog = None;
            let rows = self.view.rows();
            self.view.stream_scroll.reveal(state.stream_index, rows);
        }
        let playlist_changed = stream_changed
            || (state.station.is_some()
                && (old.title != state.title
                    || old.stream_speed != state.stream_speed
                    || old.sound.speed_percent != state.sound.speed_percent
                    || old.podcast != state.podcast
                    || (!state.podcast
                        && (state.duration - state.position).round()
                            != (old.duration - old.position).round())))
            || preview_finished
            || changed
            || seconds(old) != seconds(&state)
            || self.view.shade[2];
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
        if !self.smoke && !cfg!(feature = "benchmark") {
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
        #[cfg(any(windows, target_os = "linux"))]
        self.publish_plugins(&state);
        #[cfg(any(windows, target_os = "linux"))]
        if let Some(controls) = &self.controls {
            controls.update(&self.state, &state);
        }
        self.state = state;
        #[cfg(target_os = "macos")]
        if art_changed {
            self.album_art(false);
        }
        #[cfg(target_os = "macos")]
        self.update_video();
        #[cfg(not(target_os = "macos"))]
        self.sync_movie(_el);
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if el.exiting() {
            return;
        }
        self.sync_windows(el);
        self.sync_popup(el);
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
        self.setup.blink_search(el);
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
            && self.displays[..if self.stacked { 1 } else { 3 }]
                .iter()
                .all(|d| d.as_ref().is_some_and(|d| d.painted))
            && (!self.check_audio || self.state.position > 0. || self.state.error.is_some())
        {
            if std::env::var_os("YARIXAMP_TEST_POPUP").is_some() && !self.verify_popup(el) {
                return;
            }
            #[cfg(not(target_os = "macos"))]
            if let Some(screen) = &self.video {
                if !screen.display.painted {
                    return;
                }
                println!("Displayed a local movie frame");
            }
            #[cfg(not(target_os = "macos"))]
            {
                // A Wayland surface learns its output scale after the first commit.
                if self.stacked && self.win(Panel::Main).current_monitor().is_none() {
                    // Entering a 1× output may not trigger a scale change after tray restore.
                    self.win(Panel::Main).request_redraw();
                    return;
                }
                self.verify_docking();
                if self.verify_tray_restore(el) {
                    return;
                }
            }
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
                    self.verify_geometry(el);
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
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, mut event: WindowEvent) {
        // Focus changes replay held keys. A second Play would restart a resumed track.
        if let WindowEvent::KeyboardInput {
            event: key,
            is_synthetic: true,
            ..
        } = &event
            && key.state == ElementState::Pressed
        {
            return;
        }
        #[cfg(any(windows, target_os = "linux"))]
        if let WindowEvent::KeyboardInput { event: key, .. } = &event
            && let Key::Named(name) = key.logical_key
            && let Some(action) = media::key(name)
        {
            // SMTC owns media buttons while registered. Linux may deliver unclaimed keys directly.
            if key.state == ElementState::Pressed
                && !key.repeat
                && (!cfg!(windows) || !self.controls.as_ref().is_some_and(media::Controls::running))
                && let Some(cmd) = action.command(&self.state)
            {
                self.send(cmd);
            }
            return;
        }
        if self.popup_event(el, id, &mut event) {
            return;
        }
        self.auxiliary_event(id, &mut event);
        #[cfg(not(target_os = "macos"))]
        if self
            .tags
            .window
            .as_ref()
            .is_some_and(|d| d.display.window.id() == id)
        {
            return self.tag_event(event);
        }
        #[cfg(not(target_os = "macos"))]
        if self
            .video
            .as_ref()
            .is_some_and(|s| s.display.window.id() == id)
        {
            return self.movie_event(el, event);
        }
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
        #[cfg(any(windows, target_os = "linux"))]
        if self.tray.hidden
            && !matches!(
                event,
                WindowEvent::ScaleFactorChanged { .. } | WindowEvent::CloseRequested
            )
        {
            return;
        }
        let mut p = PANELS[i];
        if self.stacked {
            let cursor = self.displays[i].as_ref().unwrap().cursor;
            let captured =
                self.drag.is_some() || self.view.pressed.is_some() || self.view.editor.track_menu;
            match &event {
                WindowEvent::KeyboardInput { .. } if self.view.editor.dialog.is_some() => {
                    p = Panel::Playlist
                }
                WindowEvent::KeyboardInput { .. } => p = self.view.menu.unwrap_or(self.source),
                WindowEvent::Focused(false) => p = self.source,
                WindowEvent::CursorMoved { position, .. } => {
                    self.displays[i].as_mut().unwrap().cursor = *position;
                    if captured {
                        p = self.source;
                    } else if let Some(hit) = self.under_pointer(*position) {
                        p = hit;
                    } else {
                        return;
                    }
                }
                WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::DroppedFile(_) => {
                    if captured {
                        p = self.source;
                    } else if let Some(hit) = self.under_pointer(cursor) {
                        p = hit;
                    } else if !matches!(event, WindowEvent::DroppedFile(_)) {
                        return;
                    }
                }
                WindowEvent::CursorLeft { .. } => {
                    for panel in PANELS {
                        self.cursors.leave(panel);
                    }
                    return;
                }
                _ => {}
            }
        }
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
        #[cfg(any(windows, target_os = "linux"))]
        if self.tray.minimized && matches!(event, WindowEvent::Focused(true)) {
            self.tray.minimized = false;
            for d in self.displays.iter().flatten() {
                d.window.set_minimized(false);
            }
        }
        if let WindowEvent::Focused(focus) = event {
            if self.stacked {
                self.view.inactive.fill(!focus);
            } else {
                self.view.inactive[i] = !focus;
            }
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
        if matches!(
            event,
            WindowEvent::CursorLeft { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::Focused(false)
                | WindowEvent::KeyboardInput { .. }
        ) {
            self.panel_hover(p, false);
        }
        match event {
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                mut inner_size_writer,
            } => {
                let _ = inner_size_writer
                    .request_inner_size(self.window_size(p).to_physical(scale_factor));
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
                if self.popup.is_none() {
                    self.view.editor.track_menu = false;
                }
                self.view.editor.mods = Default::default();
                if self.source == p {
                    self.finish_drag();
                    self.view.editor.marker = None;
                    self.view.pressed = None;
                }
                if self.popup.is_none() && (self.stacked || self.view.menu == Some(p)) {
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
                if self.source == p && matches!(self.drag, Some(Drag::Seek(_))) {
                    return self.slide(p, false);
                }
                self.panel_hover(p, true);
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
                self.view.editor.track_menu = false;
                if self.drag.is_some() && self.source == p {
                    self.slide(p, true);
                }
                self.finish_drag();
                if let Some(i) = self.view.pressed.take() {
                    let (x, y) = self.point(p);
                    let released = if self.view.modern {
                        self.view.modern_hit(p, x, y) == view::modern::Hit::Transport(i)
                    } else {
                        button(x, y) == Some(i)
                    };
                    if released {
                        self.transport(i);
                    }
                    self.redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if p == Panel::Playlist {
                    let scale = self.panel_rect(p).h.max(1) as f64 / self.view.size(p).1 as f64;
                    let lines = if self.view.display.reverse_scroll {
                        -1
                    } else {
                        1
                    };
                    let height = self.view.display.playlist_size;
                    let (scroll, max) = self.view.playlist_scroll(&self.state);
                    if scroll.wheel(delta, scale, height, lines, max) {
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
            WindowEvent::RedrawRequested => self.paint_panel(p),
            _ => {}
        }
    }
}

fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    if !std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .is_ok_and(|s| s.success())
    {
        profile::warn(format!("Could not open the browser. Visit {url}"));
    }
    #[cfg(not(target_os = "macos"))]
    let url = url.to_owned();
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
            .arg(&url)
            .status()
            .is_ok_and(|s| s.success());
        if !opened {
            rfd::MessageDialog::new()
                .set_title("Could not open link")
                .set_description(url)
                .show();
        }
    });
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1).peekable();
    if args
        .next_if(|arg| arg == yarixamp_core::playback::isolated::ARG)
        .is_some()
    {
        return yarixamp_core::playback::isolated::run();
    }
    // Windows batch files forward %* unchanged even after SHIFT.
    args.next_if(|arg| arg == "--gui");
    let plugin_catalog = args.next_if(|arg| arg == "--plugin-catalog").is_some();
    if args.next_if(|arg| arg == "--version").is_some() {
        println!("YarixAmp {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    #[cfg(target_os = "linux")]
    let exe = profile::appimage_exe(
        exe,
        std::env::var_os("APPDIR").map(PathBuf::from),
        std::env::var_os("APPIMAGE").map(PathBuf::from),
    );
    let smoke = args.next_if(|arg| arg == "--smoke-test").is_some();
    #[cfg(target_os = "macos")]
    let probe = (smoke && args.next_if(|arg| arg == "--video-sync").is_some())
        .then(video::probe::Probe::new);
    let portable = args.next_if(|arg| arg == "--portable").is_some();
    #[cfg(any(windows, target_os = "linux"))]
    let plugin =
        if !smoke && !cfg!(feature = "benchmark") && args.next_if(|a| a == "--plugin").is_some() {
            Some(PathBuf::from(
                args.next().ok_or("Missing .yarixplugin directory")?,
            ))
        } else {
            None
        };
    let files: Vec<_> = args.map(PathBuf::from).collect();
    let el = EventLoop::<Message>::with_user_event().build()?;
    #[cfg(target_os = "linux")]
    let stacked = winit::platform::wayland::EventLoopExtWayland::is_wayland(&el);
    #[cfg(not(target_os = "linux"))]
    let stacked = false;
    #[cfg(target_os = "linux")]
    let x11 = if stacked {
        None
    } else {
        x11rb::connect(None).ok()
    };
    #[cfg(target_os = "macos")]
    macos::install(el.create_proxy());
    #[cfg(any(windows, target_os = "linux"))]
    let _instance = if !smoke
        && !cfg!(feature = "benchmark")
        && let Ok((dir, _)) = profile::Profile::location(&exe, portable)
    {
        let proxy = el.create_proxy();
        match windows::instance::open(&dir, &files, move |paths| {
            proxy.send_event(Message::OpenFiles(paths)).is_ok()
        }) {
            Ok(Some(instance)) => Some(instance),
            Ok(None) => {
                if plugin.is_some() || plugin_catalog {
                    profile::warn("Quit YarixAmp before using --plugin or --plugin-catalog.");
                }
                return Ok(());
            }
            Err(e) => {
                profile::warn(format!("Could not open YarixAmp.\n{e}"));
                return Err(e);
            }
        }
    } else {
        None
    };
    let skin = skin::load_wsz(include_bytes!("../../../resources/Afterglow.wsz"))
        .ok_or("Invalid built-in Afterglow skin")?;
    let mut app = App {
        popup: None,
        #[cfg(target_os = "macos")]
        plugins: Default::default(),
        #[cfg(any(windows, target_os = "linux"))]
        plugin: None,
        #[cfg(target_os = "macos")]
        studio: None,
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
        geometry: Default::default(),
        origins: [None; 3],
        proxy: el.create_proxy(),
        monitors: vec![],
        #[cfg(target_os = "linux")]
        x11,
        check_monitors: true,
        displays: [None, None, None],
        cursors: Default::default(),
        canvas: Canvas::new(skin),
        #[cfg(not(target_os = "macos"))]
        tags: Default::default(),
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
        #[cfg(any(windows, target_os = "linux"))]
        controls: None,
        #[cfg(any(windows, target_os = "linux"))]
        tray: Default::default(),
        stacked,
        source: Panel::Main,
        drag: None,
        scale: 1.5,
        check_audio: smoke && files.iter().any(|p| !is_skin(p)),
        files,
        smoke,
    };
    let scratch = smoke.then(tempfile::tempdir).transpose()?;
    app.setup.plugin_catalog = plugin_catalog;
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
        if !smoke {
            app.load_podcasts();
        }
    }
    #[cfg(feature = "benchmark")]
    if let Ok(scale) = std::env::var("YARIXAMP_BENCH_SCALE") {
        if let Some(path) = std::env::var_os("YARIXAMP_BENCH_SKIN") {
            assert!(app.canvas.select(Some(path.as_ref())));
        }
        app.scale = scale.parse()?;
        assert!(SCALES.contains(&app.scale));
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
    #[cfg(any(windows, target_os = "linux"))]
    if let Some(path) = plugin {
        app.start_plugin(path);
    }
    app.view.modern = app.canvas.modern();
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
