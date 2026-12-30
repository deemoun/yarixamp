//! Transient skin menus follow player zoom within readable limits.
use super::*;
use crate::view::context::PopupKind;

pub(crate) struct Popup {
    kind: PopupKind,
    display: Display,
    scroll: f64,
}

fn place(screen: Rect, anchor: (i32, i32), w: i32, h: i32) -> (i32, i32) {
    let axis = |start: i32, span: i32, at: i32, size: i32| {
        let end = start + span;
        let origin = if at + size > end { at - size } else { at };
        origin.clamp(start, (end - size).max(start))
    };
    (
        axis(screen.x, screen.w, anchor.0, w),
        axis(screen.y, screen.h, anchor.1, h),
    )
}

impl Popup {
    fn point(&self, pos: PhysicalPosition<f64>) -> (i32, i32) {
        let size = self.display.window.inner_size();
        let (w, h) = self.kind.size();
        (
            (pos.x * w as f64 / size.width.max(1) as f64).floor() as i32,
            (pos.y * h as f64 / size.height.max(1) as f64).floor() as i32,
        )
    }
    fn draw(&mut self, canvas: &mut Canvas, v: &View, s: &State) -> Result<(), Box<dyn Error>> {
        let d = &mut self.display;
        let size = d.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        d.surface
            .resize(size.width.try_into()?, size.height.try_into()?)?;
        let mut pixels = d.surface.buffer_mut()?;
        canvas.draw_popup(self.kind, v, s, &mut pixels, size.width as usize);
        d.window.pre_present_notify();
        pixels.present()?;
        d.painted = true;
        Ok(())
    }
}

impl App {
    pub(crate) fn sync_popup(&mut self, el: &ActiveEventLoop) {
        let next = self.view.popup_kind();
        let Some(kind) = next else {
            self.popup = None;
            return;
        };
        let p = match kind {
            PopupKind::Player(p, _) => p,
            PopupKind::Presets => Panel::Eq,
            PopupKind::List(_) => Panel::Playlist,
        };
        if !self.view.visible[p as usize] || self.displays[self.display_index(p)].is_none() {
            self.dismiss_popup();
            return;
        }
        #[cfg(any(windows, target_os = "linux"))]
        if self.tray.hidden {
            self.dismiss_popup();
            return;
        }
        if self.popup.as_ref().is_some_and(|m| m.kind == kind) {
            return;
        }
        self.popup = None;
        if matches!(kind, PopupKind::List(_)) {
            self.view.context = Default::default();
        }
        let owner = self.win(p);
        let (w, h) = kind.size();
        let zoom = panel_zoom(
            crate::view::context::popup_zoom(self.scale),
            w as f64,
            h as f64,
            available(owner),
        );
        let size = LogicalSize::new(w as f64 * zoom, h as f64 * zoom);
        let mut attrs = Window::default_attributes()
            .with_title("YarixAmp")
            .with_decorations(false)
            .with_resizable(false)
            .with_inner_size(size)
            .with_window_level(WindowLevel::AlwaysOnTop);
        if !self.stacked
            && let Some(screen) = owner.current_monitor().map(monitor)
        {
            let factor = owner.scale_factor() / units(owner.scale_factor());
            let anchor = if matches!(kind, PopupKind::Player(..))
                && let Some((_, left)) = self.view.context.dropdown
                && let Some(frame) = self.frames()[p as usize]
            {
                let scale = frame.w as f64 / self.view.size(p).0 as f64;
                (
                    frame.x + (left as f64 * scale).round() as i32,
                    frame.y + (35. * scale).round() as i32,
                )
            } else {
                let cursor = self.cursor_in_desktop(p);
                (cursor.x.round() as i32, cursor.y.round() as i32)
            };
            let (x, y) = place(
                screen,
                anchor,
                (size.width * factor).round() as i32,
                (size.height * factor).round() as i32,
            );
            attrs = attrs.with_position(position(x, y));
        }
        #[cfg(windows)]
        {
            use winit::{
                platform::windows::WindowAttributesExtWindows,
                raw_window_handle::{HasWindowHandle, RawWindowHandle},
            };
            if let Ok(handle) = owner.window_handle()
                && let RawWindowHandle::Win32(raw) = handle.as_raw()
            {
                attrs = attrs.with_owner_window(raw.hwnd.get());
            }
            attrs = attrs.with_skip_taskbar(true);
        }
        #[cfg(target_os = "linux")]
        if !self.stacked {
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            attrs = attrs.with_x11_window_type(vec![WindowType::PopupMenu]);
        }
        let mut display = Display::new(el, attrs, "popup");
        display.logical_size = size;
        display.window.focus_window();
        self.popup = Some(Popup {
            kind,
            display,
            scroll: 0.,
        });
    }

    pub(crate) fn verify_popup(&mut self, el: &ActiveEventLoop) -> bool {
        if self.popup.is_none() {
            self.open_context(Panel::Main, false);
            if self.view.modern {
                let crate::view::modern::Hit::Dropdown(heading, left) =
                    self.view.modern_hit(Panel::Main, 90, 26)
                else {
                    panic!("Missing Options menu")
                };
                self.view.context.dropdown = Some((heading, left));
            }
            self.sync_popup(el);
            return false;
        }
        let d = &self.popup.as_ref().unwrap().display;
        if !d.painted {
            return false;
        }
        let size = d
            .window
            .inner_size()
            .to_logical::<f64>(d.window.scale_factor());
        eprintln!(
            "Popup painted at {size:?}, DPI factor {}",
            d.window.scale_factor()
        );
        assert!(size.height > 116.);
        if self.popup.as_ref().unwrap().kind != PopupKind::Presets {
            self.key(Panel::Main, Key::Named(NamedKey::Escape), el);
            self.open_presets();
            self.sync_popup(el);
            return false;
        }
        self.key(Panel::Eq, Key::Named(NamedKey::PageDown), el);
        assert!(
            matches!(self.view.menu_kind, Menu::Presets(i) if (crate::presets::PAGE..2*crate::presets::PAGE).contains(&i))
        );
        self.key(Panel::Eq, Key::Named(NamedKey::Escape), el);
        self.sync_popup(el);
        assert!(self.popup.is_none());
        true
    }

    fn dismiss_popup(&mut self) {
        self.popup = None;
        self.view.editor.track_menu = false;
        match self.view.popup_kind() {
            Some(PopupKind::Player(..) | PopupKind::Presets) => self.view.menu = None,
            Some(PopupKind::List(_)) => self.view.editor.dialog = None,
            None => {}
        }
        self.redraw();
    }

    fn activate_popup(&mut self, el: &ActiveEventLoop) {
        let Some(row) = self.view.context.row else {
            return;
        };
        match self.view.popup_kind() {
            Some(PopupKind::Player(p, _)) => self.context_activate(p, el),
            Some(PopupKind::List(n)) => {
                self.dismiss_popup();
                self.action(editor::MENUS[n][row].1);
            }
            None | Some(PopupKind::Presets) => {}
        }
        self.redraw();
    }

    pub(crate) fn popup_event(
        &mut self,
        el: &ActiveEventLoop,
        id: WindowId,
        event: &mut WindowEvent,
    ) -> bool {
        let Some(m) = &mut self.popup else {
            return false;
        };
        if m.display.window.id() != id {
            if matches!(
                event,
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    ..
                }
            ) {
                self.dismiss_popup();
                return true;
            }
            if self.view.editor.track_menu
                && matches!(
                    event,
                    WindowEvent::MouseInput {
                        state: ElementState::Released,
                        button: MouseButton::Left,
                        ..
                    }
                )
            {
                self.view.editor.track_menu = false;
                if !self.stacked
                    && let Ok(origin) = m.display.window.inner_position()
                {
                    let cursor = self.cursor_in_desktop(Panel::Playlist);
                    let m = self.popup.as_ref().unwrap();
                    let (x, y) = m.point(PhysicalPosition::new(
                        cursor.x * units(m.display.window.scale_factor()) - origin.x as f64,
                        cursor.y * units(m.display.window.scale_factor()) - origin.y as f64,
                    ));
                    m.kind.hover(&mut self.view, x, y);
                    self.activate_popup(el);
                }
                return true;
            }
            return false;
        }
        if self.view.popup_kind() != Some(m.kind) {
            return true;
        }
        let kind = m.kind;
        match event {
            WindowEvent::RedrawRequested => {
                if let Err(e) = m.draw(&mut self.canvas, &self.view, &self.state) {
                    eprintln!("Menu drawing failed: {e}");
                    self.dismiss_popup();
                }
                return true;
            }
            // X11 reports the initial unfocused state on MapNotify before focus can be requested.
            #[cfg(target_os = "linux")]
            WindowEvent::Focused(false) if !self.stacked && !m.display.painted => {
                m.display.window.focus_window();
            }
            // AppKit can queue an initial blur before the new menu takes focus.
            #[cfg(target_os = "macos")]
            WindowEvent::Focused(false) if m.display.window.has_focus() => return true,
            WindowEvent::CloseRequested | WindowEvent::Focused(false) => self.dismiss_popup(),
            WindowEvent::CursorMoved { position, .. } => {
                m.display.cursor = *position;
                let (x, y) = m.point(*position);
                kind.hover(&mut self.view, x, y);
            }
            WindowEvent::CursorLeft { .. } => self.view.context.row = None,
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let tracking = std::mem::take(&mut self.view.editor.track_menu);
                if *state == ElementState::Pressed || tracking {
                    let (x, y) = m.point(m.display.cursor);
                    kind.hover(&mut self.view, x, y);
                    if kind == PopupKind::Presets {
                        self.preset_click(x, y);
                    } else {
                        self.activate_popup(el);
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } => self.dismiss_popup(),
            WindowEvent::MouseWheel { delta, .. } if kind == PopupKind::Presets => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y as f64,
                    MouseScrollDelta::PixelDelta(pos) => {
                        m.scroll += pos.y / (30. * m.display.window.scale_factor());
                        let steps = m.scroll.trunc();
                        m.scroll -= steps;
                        steps
                    }
                };
                if let Menu::Presets(index) = self.view.menu_kind
                    && dy != 0.
                {
                    self.preset_key(
                        index,
                        &Key::Named(if dy > 0. {
                            NamedKey::ArrowUp
                        } else {
                            NamedKey::ArrowDown
                        }),
                    );
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match kind {
                    PopupKind::Presets => {
                        if let Menu::Presets(index) = self.view.menu_kind {
                            self.preset_key(index, &event.logical_key);
                        }
                    }
                    PopupKind::Player(p, _) => self.context_key(p, &event.logical_key, el),
                    PopupKind::List(n) => {
                        let len = editor::MENUS[n].len();
                        let row = &mut self.view.context.row;
                        match event.logical_key {
                            Key::Named(NamedKey::Escape) => self.dismiss_popup(),
                            Key::Named(NamedKey::Enter) => self.activate_popup(el),
                            Key::Named(NamedKey::ArrowDown) => {
                                *row = Some(row.map_or(0, |i| (i + 1) % len))
                            }
                            Key::Named(NamedKey::ArrowUp) => {
                                *row = Some((row.unwrap_or(0) + len - 1) % len)
                            }
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                inner_size_writer,
            } => {
                let _ = inner_size_writer
                    .request_inner_size(m.display.logical_size.to_physical(*scale_factor));
            }
            WindowEvent::Resized(_) => {}
            _ => return true,
        }
        if let Some(m) = &self.popup {
            m.display.window.request_redraw();
        }
        true
    }
}

#[test]
fn popup_flips_inside_negative_and_small_monitors() {
    let screen = Rect {
        x: -1920,
        y: 0,
        w: 1920,
        h: 1080,
    };
    assert_eq!(place(screen, (-20, 1030), 450, 280), (-470, 750));
    assert_eq!(place(screen, (-1920, 0), 450, 280), (-1920, 0));
    assert_eq!(place(screen, (0, 0), 2000, 1100), (-1920, 0));
}
