use super::{
    Catalog, Input, Picture, Result,
    overlay::{Hit, Layout, Overlay},
};
use crate::{App, Command, Display, Message, Status, list};
use crate::{SeekDrag, controls, tracks::preferred};
use std::time::Instant;
use std::{num::NonZeroU32, path::PathBuf, sync::mpsc};
use winit::{
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{Key, NamedKey},
    window::{Fullscreen, ResizeDirection, Window, WindowId},
};

pub struct Screen {
    pub display: Display,
    row: u64,
    ui: Overlay,
    font: ab_glyph::FontVec,
    click: Option<(Instant, usize, usize)>,
    drag: SeekDrag,
    request: mpsc::SyncSender<f64>,
    busy: bool,
    target: f64,
    sent: Option<f64>,
    picture: Option<Picture>,
}

impl Screen {
    // Only one outstanding read. A scrub replaces the target while the worker is busy.
    fn advance(&mut self) {
        if !self.busy
            && self.sent != Some(self.target)
            && self.request.try_send(self.target).is_ok()
        {
            self.busy = true;
            self.sent = Some(self.target);
        }
    }

    pub fn scrub(&mut self, state: &crate::State, ack: Option<f64>) -> Option<Command> {
        (self.ui.pressed == Hit::Seek
            && self.row == state.current
            && self
                .drag
                .sample(state, self.ui.fraction, ack, Instant::now()))
        .then_some(Command::Scrub(self.row, self.ui.fraction))
    }
    fn layout(&self) -> (Layout, f64) {
        let win = &self.display.window;
        let size = win.inner_size();
        let dpi = self
            .display
            .panel_dpi()
            .min(size.width as f64 / 275.)
            .min(size.height as f64 / 116.)
            .max(0.1);
        let logical = size.to_logical::<f64>(dpi);
        (
            Layout {
                w: (logical.width.round() as usize).max(275),
                h: (logical.height.round() as usize).max(116),
                full: win.fullscreen().is_some(),
            },
            dpi,
        )
    }
    fn paint(&mut self, canvas: &crate::Canvas) -> Result<()> {
        let Some(frame) = &self.picture else {
            return Ok(());
        };
        let size = self.display.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        if size.width < 28 || size.height < 12 {
            return Ok(());
        }
        let (layout, dpi) = self.layout();
        self.ui.scroll_by(layout, 0);
        self.display.surface.resize(w, h)?;
        let mut buffer = self.display.surface.buffer_mut()?;
        let mut p = controls::Paint {
            theme: canvas.theme,
            font: &self.font,
            pixels: &mut buffer,
            width: size.width as usize,
            dpi: dpi as f32,
        };
        self.ui.draw(
            &mut p,
            canvas,
            layout,
            frame,
            self.display.window.has_focus(),
        );
        buffer.present()?;
        self.display.painted = true;
        Ok(())
    }
}

impl App {
    pub fn open_movie(&mut self, el: &ActiveEventLoop, row: u64, path: PathBuf, target: f64) {
        let Some(font) = controls::font() else {
            self.send(Command::Stop);
            crate::profile::warn("No suitable video font");
            return;
        };
        let attrs = Window::default_attributes()
            .with_decorations(false)
            .with_title(format!(
                "YarixAmp — {}",
                path.file_name().unwrap_or_default().to_string_lossy()
            ))
            .with_window_level(self.level());
        let display = self.panel(el, attrs, (659, 418), "movie");
        let id = display.window.id();
        let proxy = self.proxy.clone();
        let (request, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result: std::result::Result<(), String> =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut input = if path.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case("webm")
                            || e.eq_ignore_ascii_case("mkv")
                            || e.eq_ignore_ascii_case("avi")
                    }) {
                        None
                    } else {
                        Input::open(&path).ok()
                    };
                    let mut reader = yarixamp_core::video::reader::Video::open(&path)
                        .map_err(|e| e.to_string())?;
                    let catalog = Catalog::extended(
                        input.as_mut(),
                        &path,
                        reader.tracks(false),
                        reader.tracks(true),
                    );
                    drop(input);
                    if proxy.send_event(Message::MovieTracks(id, catalog)).is_err() {
                        return Ok(());
                    }
                    for time in rx.iter() {
                        let frame = reader
                            .picture(time, || {
                                matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected))
                            })
                            .map_err(|e| e.to_string())?
                            .map(|frame| Picture {
                                width: frame.width,
                                height: frame.height,
                                pixels: frame.pixels,
                            });
                        let cues = reader.take_captions();
                        if !cues.is_empty()
                            && proxy.send_event(Message::MovieCues(id, cues)).is_err()
                        {
                            break;
                        }
                        if proxy.send_event(Message::Picture(id, Ok(frame))).is_err() {
                            break;
                        }
                    }
                    Ok(())
                }))
                .unwrap_or_else(|_| Err("Invalid local movie".into()));
            if let Err(error) = result {
                let _ = proxy.send_event(Message::Picture(id, Err(error)));
            }
        });
        let mut screen = Screen {
            display,
            row,
            font,
            ui: Overlay {
                time: target,
                ..Default::default()
            },
            drag: SeekDrag::new(0.),
            click: None,
            request,
            busy: false,
            target,
            sent: None,
            picture: None,
        };
        screen.advance();
        self.video = Some(screen);
    }

    pub fn sync_movie(&mut self, el: &ActiveEventLoop) {
        if self.smoke && std::env::var_os("YARIXAMP_TEST_MOVIE").is_some() {
            return;
        }
        let Some((_, row)) = self.state.playing_row.as_ref().filter(|(_, row)| {
            self.state.status != Status::Stopped
                && self.state.station.is_none()
                && self.state.current == row.id
                && list::movie(&row.track.path)
        }) else {
            if let Some(screen) = self.video.take() {
                self.geometry.remember(&screen.display);
            }
            return;
        };
        let target = self.state.position + row.track.start;
        if let Some(screen) = &mut self.video
            && screen.row == row.id
        {
            if screen.ui.pressed == Hit::Seek {
                return;
            }
            let ui = &mut screen.ui;
            if ui.catalog.caption(ui.subtitle, ui.time) != ui.catalog.caption(ui.subtitle, target) {
                screen.display.window.request_redraw();
            }
            ui.time = target;
            ui.fraction = if self.state.duration > 0. {
                self.state.position / self.state.duration
            } else {
                0.
            };
            screen.target = target;
            screen.advance();
        } else {
            let (id, path) = (row.id, row.track.path.clone());
            self.open_movie(el, id, path, target);
        }
    }

    pub fn picture(&mut self, id: WindowId, result: std::result::Result<Option<Picture>, String>) {
        let Some(screen) = self.video.as_mut().filter(|s| s.display.window.id() == id) else {
            return;
        };
        screen.busy = false;
        match result {
            Ok(Some(picture)) => {
                screen.picture = Some(picture);
                screen.display.window.request_redraw();
            }
            Ok(None) => {}
            Err(error) => {
                assert!(!self.smoke, "Movie failed: {error}");
                self.send(Command::Stop);
                crate::profile::warn(error);
                return;
            }
        }
        screen.advance();
    }

    pub fn movie_cues(&mut self, id: WindowId, cues: Vec<(u32, yarixamp_core::video::Cue)>) {
        if let Some(screen) = self.video.as_mut().filter(|s| s.display.window.id() == id) {
            for (stream, cue) in cues {
                screen.ui.catalog.append(stream, cue)
            }
            screen.display.window.request_redraw();
        }
    }
    pub fn movie_tracks(&mut self, id: WindowId, catalog: Catalog) {
        let Some(screen) = self.video.as_mut().filter(|s| s.display.window.id() == id) else {
            return;
        };
        let ui = &mut screen.ui;
        let langs = &self.view.languages;
        ui.subtitle = catalog
            .choices
            .subtitle_index(self.view.video.captions, &langs.subtitles);
        ui.audio = preferred(&catalog.choices.audio, &langs.audio).unwrap_or(0);
        ui.catalog = catalog;
        if ui.audio != 0 && !self.smoke {
            let cmd = Command::AudioTrack(screen.row, ui.catalog.choices.audio[ui.audio].id);
            self.send(cmd);
        }
    }

    pub fn movie_event(&mut self, el: &ActiveEventLoop, event: WindowEvent) {
        let screen = self.video.as_mut().unwrap();
        let (layout, dpi) = screen.layout();
        let win = screen.display.window.clone();
        let ui = &mut screen.ui;
        let point =
            |p: winit::dpi::PhysicalPosition<f64>| ((p.x / dpi) as usize, (p.y / dpi) as usize);
        let (x, y) = point(screen.display.cursor);
        let hit = layout.hit(ui, x, y);
        let action = match event {
            WindowEvent::RedrawRequested => {
                if let Err(e) = screen.paint(&self.canvas) {
                    assert!(!self.smoke, "Movie display failed: {e}");
                    eprintln!("Movie display failed: {e}");
                }
                return;
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    ui.pressed = Hit::Picture;
                    ui.menu = false;
                }
                return win.request_redraw();
            }
            WindowEvent::Resized(_) => return win.request_redraw(),
            WindowEvent::CloseRequested => Hit::Button(5),
            WindowEvent::CursorMoved { position, .. } => {
                screen.display.cursor = position;
                if ui.pressed == Hit::Seek {
                    ui.fraction = layout.fraction(point(position).0);
                    ui.time = self
                        .state
                        .playing_row
                        .as_ref()
                        .map_or(0., |(_, r)| r.track.start)
                        + ui.fraction * self.state.duration;
                    screen.target = ui.time;
                    screen.advance();
                    win.request_redraw();
                }
                return;
            }
            WindowEvent::MouseWheel { delta, .. } if ui.menu => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y,
                };
                ui.scroll_by(layout, -dy.signum() as isize);
                return win.request_redraw();
            }
            WindowEvent::MouseInput {
                button: MouseButton::Right,
                state: ElementState::Pressed,
                ..
            } => Hit::Button(4),
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                ui.pressed = hit;
                win.request_redraw();
                match hit {
                    Hit::Resize => {
                        let _ = win.drag_resize_window(ResizeDirection::SouthEast);
                        return;
                    }
                    Hit::Picture => {
                        let now = Instant::now();
                        if screen.click.take().is_some_and(|(last, a, b)| {
                            now.duration_since(last).as_millis() < 400
                                && x.abs_diff(a) < 6
                                && y.abs_diff(b) < 6
                        }) {
                            Hit::Button(0)
                        } else {
                            screen.click = Some((now, x, y));
                            if !layout.full && y < 20 {
                                let _ = win.drag_window();
                            }
                            return;
                        }
                    }
                    Hit::Seek => {
                        ui.fraction = layout.fraction(x);
                        screen.drag = SeekDrag::new(0.);
                        if let Some(cmd) = screen.scrub(&self.state, None) {
                            self.send(cmd)
                        }
                        return;
                    }
                    _ => return,
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            } => {
                let pressed = std::mem::take(&mut ui.pressed);
                win.request_redraw();
                if pressed == Hit::Seek {
                    Hit::Seek
                } else if pressed == hit {
                    hit
                } else {
                    return;
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match event.logical_key {
                    Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight)
                        if self.state.duration > 0. =>
                    {
                        let step = if event.logical_key == Key::Named(NamedKey::ArrowLeft) {
                            -5.
                        } else {
                            5.
                        };
                        let row = screen.row;
                        return self.send(Command::Scrub(
                            row,
                            (self.state.position + step) / self.state.duration,
                        ));
                    }
                    _ if event.repeat => return,
                    Key::Named(NamedKey::Space) => {
                        return self.send(if self.state.status == Status::Playing {
                            Command::Pause
                        } else {
                            Command::Play
                        });
                    }
                    Key::Named(NamedKey::Escape) if ui.menu => Hit::Dismiss,
                    Key::Named(NamedKey::Escape) if !layout.full => Hit::Button(5),
                    Key::Named(NamedKey::Escape | NamedKey::F11 | NamedKey::Enter) => {
                        Hit::Button(0)
                    }
                    Key::Character(c) => match c.to_lowercase().as_str() {
                        "f" => Hit::Button(0),
                        "a" if !ui.catalog.choices.audio.is_empty() => {
                            Hit::Audio((ui.audio + 1) % ui.catalog.choices.audio.len())
                        }
                        "s" => Hit::Caption(
                            (ui.subtitle + 1) % (ui.catalog.choices.subtitles.len() + 1),
                        ),
                        "m" => Hit::Button(4),
                        _ => return,
                    },
                    _ => return,
                }
            }
            _ => return,
        };
        win.request_redraw();
        let was_open = ui.menu;
        ui.menu = false;
        match action {
            Hit::Button(0) => {
                if !layout.full {
                    self.geometry.remember(&screen.display);
                }
                win.set_fullscreen((!layout.full).then_some(Fullscreen::Borderless(None)));
            }
            Hit::Button(i @ 1..=2) if !layout.full => {
                if let Some(pic) = &screen.picture {
                    let max = win
                        .current_monitor()
                        .map(|m| m.size().to_logical::<f64>(dpi))
                        .unwrap_or(winit::dpi::LogicalSize::new(1920., 1080.));
                    let size = yarixamp_core::video::size(
                        pic.width as f64,
                        pic.height as f64,
                        i as f64,
                        19.,
                        58.,
                        max.width,
                        max.height,
                    );
                    let _ = win.request_inner_size(winit::dpi::PhysicalSize::new(
                        (size.width * dpi).round() as u32,
                        (size.height * dpi).round() as u32,
                    ));
                }
            }
            Hit::Button(3) => self.open_library(el),
            Hit::Button(4) => ui.menu = !was_open,
            Hit::Button(5) => self.send(Command::Stop),
            Hit::Seek => {
                let cmd = Command::Scrub(screen.row, layout.fraction(x));
                self.send(cmd);
            }
            Hit::Audio(i) => {
                if let Some(track) = ui.catalog.choices.audio.get(i) {
                    self.view.languages.audio = track.language.clone();
                    if ui.audio != i {
                        ui.audio = i;
                        let cmd = Command::AudioTrack(screen.row, track.id);
                        self.send(cmd);
                    }
                }
            }
            Hit::Caption(i) => {
                ui.subtitle = i;
                self.view.video.captions = i > 0;
                self.view.languages.subtitles = i
                    .checked_sub(1)
                    .and_then(|n| ui.catalog.choices.subtitles.get(n))
                    .map(|s| s.language.clone())
                    .unwrap_or_default();
            }
            _ => {}
        }
    }
}
