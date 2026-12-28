#[cfg(windows)]
pub(crate) mod file_types;
mod geometry;
#[cfg(target_os = "linux")]
#[path = "windows/linux_instance.rs"]
pub(crate) mod instance;
#[cfg(windows)]
pub(crate) mod instance;
pub(crate) mod popup;
use super::*;
pub(crate) use geometry::Geometry;
use layout::{Frames, Rect};
use winit::window::WindowLevel;

// macOS desktop origins are points scaled by each window's own backing factor.
// Windows and X11 report a common physical pixel grid.
fn units(dpi: f64) -> f64 {
    if cfg!(target_os = "macos") { dpi } else { 1. }
}
pub(super) fn position(x: i32, y: i32) -> winit::dpi::Position {
    if cfg!(target_os = "macos") {
        winit::dpi::LogicalPosition::new(x, y).into()
    } else {
        PhysicalPosition::new(x, y).into()
    }
}
pub(super) fn monitor(m: winit::monitor::MonitorHandle) -> Rect {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
        use winit::platform::windows::MonitorHandleExtWindows;
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: winit owns the monitor handle and info has the required size.
        if unsafe { GetMonitorInfoW(m.hmonitor() as _, &mut info) } != 0 {
            let r = info.rcWork;
            return Rect {
                x: r.left,
                y: r.top,
                w: r.right - r.left,
                h: r.bottom - r.top,
            };
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(area) = macos::work_area(&m) {
        return area;
    }
    let f = units(m.scale_factor());
    let pos = m.position().to_logical::<i32>(f);
    let size = m.size().to_logical::<i32>(f);
    Rect {
        x: pos.x,
        y: pos.y,
        w: size.width,
        h: size.height,
    }
}
// The same centered canvas drives painting, hit testing and accessibility.
pub(crate) struct PanelFit {
    pub dpi: f32,
    pub left: usize,
    pub top: usize,
}

impl PanelFit {
    pub fn new(size: winit::dpi::PhysicalSize<u32>, w: usize, h: usize) -> Self {
        let dpi = (size.width as f32 / w as f32).min(size.height as f32 / h as f32);
        Self {
            dpi,
            left: ((size.width as f32 - w as f32 * dpi) * 0.5).round() as usize,
            top: ((size.height as f32 - h as f32 * dpi) * 0.5).round() as usize,
        }
    }

    pub fn point(&self, cursor: PhysicalPosition<f64>) -> Option<(usize, usize)> {
        if cursor.x < self.left as f64 || cursor.y < self.top as f64 || self.dpi == 0. {
            return None;
        }
        let dpi = f64::from(self.dpi);
        Some((
            ((cursor.x - self.left as f64) / dpi) as usize,
            ((cursor.y - self.top as f64) / dpi) as usize,
        ))
    }
}

#[test]
fn centered_panel_hit_testing() {
    for (w, h) in [(489, 420), (1920, 1080), (800, 1400), (1630, 1400)] {
        let fit = PanelFit::new(winit::dpi::PhysicalSize::new(w, h), 652, 560);
        assert!((fit.left as f32 * 2. + fit.dpi * 652. - w as f32).abs() <= 1.);
        assert!((fit.top as f32 * 2. + fit.dpi * 560. - h as f32).abs() <= 1.);
        let dpi = f64::from(fit.dpi);
        assert_eq!(
            fit.point(PhysicalPosition::new(
                fit.left as f64 + 450.5 * dpi,
                fit.top as f64 + 196.5 * dpi
            )),
            Some((450, 196))
        );
        if fit.left > 0 || fit.top > 0 {
            assert_eq!(fit.point(PhysicalPosition::new(0., 0.)), None);
        }
    }
}

pub struct Display {
    key: &'static str,
    pub mask: shape::Shape,
    pub mask_key: Option<(u32, u32, bool, bool)>,
    dpi: f64,
    logical_size: LogicalSize<f64>,
    panel_zoom: f64,
    design_size: Option<(f64, f64)>,
    pub window: Rc<Window>,
    pub surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    pub cursor: PhysicalPosition<f64>,
    pub hidden: bool,
    pub painted: bool,
    #[cfg(target_os = "macos")]
    pub access: accessibility::Tree,
    layer_scaling: bool,
}

// The original auxiliary layouts use the 2x player's coordinate system.
fn panel_scale(key: &str, player: f64, interface: u16) -> f64 {
    match key {
        "settings" | "library" | "museum" | "movie" | "tags" => f64::from(interface) / 100.,
        _ => player / 2.,
    }
}

fn panel_zoom(zoom: f64, w: f64, h: f64, screen: Option<(f64, f64)>) -> f64 {
    screen.map_or(zoom, |(sw, sh)| {
        zoom.min((sw - 24.) / w).min((sh - 56.) / h).max(0.5)
    })
}

#[test]
fn panel_scale_tracks_player_and_fits_small_screens() {
    for scale in SCALES {
        assert_eq!(550. * panel_scale("about", scale, 110), 275. * scale);
        for key in ["settings", "library", "museum", "movie", "tags"] {
            assert_eq!(panel_scale(key, scale, 110), 1.1);
            assert_eq!(panel_scale(key, scale, 125), 1.25);
        }
    }
    let zoom = panel_zoom(2., 736., 602., Some((1200., 800.)));
    assert!((736. * zoom).round() <= 1176.);
    assert_eq!((602. * zoom).round(), 744.);
}

fn available(window: &Window) -> Option<(f64, f64)> {
    let m = window.current_monitor()?;
    let factor = m.scale_factor() / units(m.scale_factor());
    let area = monitor(m);
    Some((area.w as f64 / factor, area.h as f64 / factor))
}
impl App {
    pub(crate) fn panel(
        &self,
        el: &ActiveEventLoop,
        mut attrs: winit::window::WindowAttributes,
        (w, h): (usize, usize),
        key: &'static str,
    ) -> Display {
        let player = self.displays[0].as_ref().map(|d| d.window.as_ref());
        let zoom = panel_zoom(
            panel_scale(key, self.scale, self.view.display.interface_scale),
            w as f64,
            h as f64,
            player.and_then(available),
        );
        let size = LogicalSize::new(w as f64 * zoom, h as f64 * zoom);
        let reflow = key == "library";
        if reflow {
            attrs = attrs.with_min_inner_size(LogicalSize::new(740. * zoom, 340. * zoom));
        } else if attrs.resizable {
            attrs = attrs.with_min_inner_size(LogicalSize::new(w as f64 / 2., h as f64 / 2.));
        }
        if !attrs.decorations
            && let Some(player) = player
            && let Some(main) = self.frames()[0]
        {
            let factor = player.scale_factor() / units(player.scale_factor());
            let (width, height) = (
                (size.width * factor).round() as i32,
                (size.height * factor).round() as i32,
            );
            let (mut x, mut y) = (
                main.x + (main.w - width) / 2,
                main.y + (main.h - height) / 2,
            );
            if let Some(screen) = player.current_monitor().map(monitor) {
                x = x.clamp(screen.x, screen.x + (screen.w - width).max(0));
                y = y.clamp(screen.y, screen.y + (screen.h - height).max(0));
            }
            attrs = attrs.with_position(position(x, y));
        }
        let attrs = self.geometry.panel(key, el, attrs, size, zoom);
        let mut display = Display::new(el, attrs, key);
        display.panel_zoom = zoom;
        if !reflow {
            display.design_size = Some((w as f64, h as f64));
        }
        display
    }
    pub(crate) fn scale_panels(&mut self) {
        #[cfg(target_os = "macos")]
        unsafe {
            unsafe extern "C" {
                fn desktop_panel_scale(scale: f64);
            }
            desktop_panel_scale(f64::from(self.view.display.interface_scale) / 100.);
        }
        #[cfg(not(target_os = "macos"))]
        if let Some(screen) = &mut self.video {
            // A movie can be resized independently of the controls.
            let d = &mut screen.display;
            d.panel_zoom = panel_scale(d.key, self.scale, self.view.display.interface_scale);
            d.window.request_redraw();
        }
        for d in [
            self.setup.display.as_mut(),
            self.library.display.as_mut(),
            self.museum.as_mut().map(|b| &mut b.display),
            self.dialog.as_mut().map(|d| &mut d.display),
            #[cfg(not(target_os = "macos"))]
            self.tags.window.as_mut().map(|d| &mut d.display),
        ]
        .into_iter()
        .flatten()
        {
            // Avoid accumulating pixel rounding errors when cycling fractional sizes.
            let (w, h) = d.design_size.unwrap_or_else(|| {
                let size = d.window.inner_size().to_logical::<f64>(d.panel_dpi());
                (size.width.round(), size.height.round())
            });
            if w == 0. || h == 0. {
                continue;
            }
            let requested = panel_scale(d.key, self.scale, self.view.display.interface_scale);
            let (base_w, base_h) = d.design_size.unwrap_or((920., 510.));
            let zoom = panel_zoom(requested, base_w, base_h, available(&d.window));
            if (zoom - d.panel_zoom).abs() > 0.0001 {
                d.panel_zoom = zoom;
                if d.design_size.is_none() {
                    d.window
                        .set_min_inner_size(Some(LogicalSize::new(740. * zoom, 340. * zoom)));
                }
                if !d.window.is_maximized() && d.window.fullscreen().is_none() {
                    let _ = d
                        .window
                        .request_inner_size(LogicalSize::new(w * zoom, h * zoom));
                }
            }
            d.window.request_redraw();
        }
    }
}
impl Display {
    pub(crate) fn panel_dpi(&self) -> f64 {
        self.window.scale_factor() * self.panel_zoom
    }

    #[cfg(target_os = "macos")]
    pub fn theme_titlebar(&self) {
        unsafe extern "C" {
            fn desktop_titlebar(view: *mut std::ffi::c_void);
        }
        if let Some(view) = accessibility::view(&self.window) {
            unsafe { desktop_titlebar(view) }
        }
    }

    pub fn new(
        el: &ActiveEventLoop,
        attrs: winit::window::WindowAttributes,
        key: &'static str,
    ) -> Self {
        #[cfg(not(target_os = "macos"))]
        let attrs = {
            let image = image::load_from_memory(include_bytes!(
                "../../../assets/macos/AppIcon.appiconset/icon_128x128@1x.png"
            ))
            .expect("bundled app icon")
            .into_rgba8();
            let (width, height) = image.dimensions();
            attrs.with_window_icon(
                winit::window::Icon::from_rgba(image.into_raw(), width, height).ok(),
            )
        };
        #[cfg(target_os = "linux")]
        let attrs = {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attrs.with_name("yarixamp", "yarixamp")
        };
        let window = Rc::new(el.create_window(attrs).expect("create desktop window"));
        let context = softbuffer::Context::new(window.clone()).expect("create display context");
        let surface =
            softbuffer::Surface::new(&context, window.clone()).expect("create window surface");
        window.request_redraw();
        Self {
            key,
            mask: Default::default(),
            mask_key: None,
            dpi: window.scale_factor(),
            logical_size: window.inner_size().to_logical(window.scale_factor()),
            panel_zoom: 1.,
            design_size: None,
            window,
            surface,
            cursor: PhysicalPosition::default(),
            hidden: false,
            painted: false,
            #[cfg(target_os = "macos")]
            access: Default::default(),
            layer_scaling: false,
        }
    }
}

#[cfg(target_os = "macos")]
fn enable_layer_scaling(window: &Window) -> bool {
    use objc2_app_kit::NSView;
    use objc2_quartz_core::{kCAFilterNearest, kCAGravityResize, kCAGravityTopLeft};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::AppKit(raw) = handle.as_raw() else {
        return false;
    };
    // SAFETY: The live winit window owns this view and we are on the main thread.
    let view: &NSView = unsafe { raw.ns_view.cast().as_ref() };
    let Some(root) = view.layer() else {
        return false;
    };
    // Softbuffer 0.4 adds a single top-left image layer. Keep the CPU path on other layouts.
    let Some(layers) = (unsafe { root.sublayers() }) else {
        return false;
    };
    if layers.count() != 1 {
        return false;
    }
    let layer = layers.objectAtIndex(0);
    // SAFETY: These are immutable Core Animation constants.
    unsafe {
        if &*layer.contentsGravity() != kCAGravityTopLeft {
            return false;
        }
        layer.setMagnificationFilter(kCAFilterNearest);
        layer.setContentsGravity(kCAGravityResize);
    }
    true
}

impl App {
    pub fn sync_windows(&mut self, el: &ActiveEventLoop) {
        #[cfg(any(windows, target_os = "linux"))]
        if self.tray.hidden {
            return;
        }
        let drawer_changed =
            self.view.modern && !self.stacked && self.displays[1].is_some() != self.view.visible[1];
        let old_drawer = if drawer_changed {
            self.frames()[1]
        } else {
            None
        };
        for p in PANELS {
            let i = p as usize;
            if (self.stacked && i != 0) || self.view.visible[i] == self.displays[i].is_some() {
                continue;
            }
            if !self.view.visible[i] {
                self.cursors.leave(p);
                if let Some(d) = self.displays[i].take() {
                    self.geometry.remember(&d);
                    self.origins[i] = d.window.outer_position().ok().map(|p| {
                        let pos = p.to_logical::<i32>(units(d.window.scale_factor()));
                        (pos.x, pos.y)
                    });
                }
                continue;
            }
            let title = match p {
                Panel::Main => "YarixAmp",
                Panel::Eq => "YarixAmp Equalizer",
                Panel::Playlist => "YarixAmp Playlist",
            };
            let mut attrs = Window::default_attributes()
                .with_title(title)
                .with_inner_size(self.window_size(p))
                .with_window_level(self.level())
                .with_resizable(false)
                .with_decorations(false);
            if let Some(main) = self.frames()[0] {
                let frames = self.frames();
                let mut y = main.y + main.h;
                for f in frames.into_iter().flatten() {
                    if f.x == main.x && f.y == y {
                        y += f.h;
                    }
                }
                let mut x = main.x;
                let win = self.win(Panel::Main);
                if let Some(m) = win.current_monitor() {
                    let size = self
                        .size(p)
                        .to_physical::<i32>(win.scale_factor() / units(win.scale_factor()));
                    let m = monitor(m);
                    let right = m.x + m.w;
                    let bottom = m.y + m.h;
                    if y + size.height > bottom {
                        y = main.y;
                        x = if main.x + main.w + size.width <= right {
                            main.x + main.w
                        } else {
                            main.x - size.width
                        };
                        if frames.iter().flatten().any(|f| f.x == x && f.y == y) {
                            y += main.h;
                        }
                    }
                    x = x.clamp(m.x, (right - size.width).max(m.x));
                    y = y.clamp(m.y, (bottom - size.height).max(m.y));
                }
                attrs = attrs.with_position(position(x, y));
            }
            if let Some((x, y)) = self.origins[i].take() {
                attrs = attrs.with_position(position(x, y));
            }
            #[cfg(windows)]
            if p != Panel::Main {
                use winit::{
                    platform::windows::WindowAttributesExtWindows,
                    raw_window_handle::{HasWindowHandle, RawWindowHandle},
                };
                // Owned panels follow the player's minimize/restore and have no taskbar entry.
                if let Ok(handle) = self.win(Panel::Main).window_handle()
                    && let RawWindowHandle::Win32(raw) = handle.as_raw()
                {
                    attrs = attrs.with_owner_window(raw.hwnd.get());
                }
                attrs = attrs
                    .with_skip_taskbar(true)
                    .with_visible(false)
                    .with_active(false);
            }
            let display = Display::new(el, attrs, geometry::PLAYER[i]);
            #[cfg(target_os = "macos")]
            let display = Display {
                layer_scaling: enable_layer_scaling(&display.window),
                ..display
            };
            self.displays[i] = Some(display);
            #[cfg(windows)]
            if p != Panel::Main {
                tray::owned_panel(self.win(p));
                // Install the region and paint before exposing the new HWND.
                self.paint_panel(p);
                self.win(p).set_visible(true);
            }
        }
        if drawer_changed {
            self.place(layout::recover(
                layout::drawer(self.frames(), old_drawer),
                &self.monitors,
            ));
        }
    }
    pub(super) fn level(&self) -> WindowLevel {
        if self.view.pinned {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }
    }
    pub fn size(&self, p: Panel) -> LogicalSize<f64> {
        let (w, h) = self.view.size(p);
        let scale = if p == Panel::Eq && !self.view.modern && !self.view.display.eq_linked {
            1.
        } else {
            self.scale
        };
        LogicalSize::new(w as f64 * scale, h as f64 * scale)
    }
    pub fn display_index(&self, p: Panel) -> usize {
        if self.stacked { 0 } else { p as usize }
    }
    fn stack_sizes(&self) -> [(f64, f64); 3] {
        PANELS.map(|p| {
            if self.view.visible[p as usize] {
                self.size(p).into()
            } else {
                (0., 0.)
            }
        })
    }
    pub fn window_size(&self, p: Panel) -> LogicalSize<f64> {
        if !self.stacked {
            return self.size(p);
        }
        let sizes = self.stack_sizes();
        LogicalSize::new(
            sizes.iter().map(|s| s.0).fold(0., f64::max),
            sizes.iter().map(|s| s.1).sum(),
        )
    }
    fn stack_frames(&self) -> Frames {
        let size = self.win(Panel::Main).inner_size();
        layout::stack(self.stack_sizes(), size.width, size.height)
    }
    pub fn panel_rect(&self, p: Panel) -> Rect {
        if self.stacked {
            return self.stack_frames()[p as usize].unwrap_or_default();
        }
        let size = self.win(p).inner_size();
        Rect {
            x: 0,
            y: 0,
            w: size.width as i32,
            h: size.height as i32,
        }
    }
    pub fn under_pointer(&self, pos: PhysicalPosition<f64>) -> Option<Panel> {
        let frames = self.stack_frames();
        PANELS.into_iter().find(|p| {
            frames[*p as usize].is_some_and(|r| {
                pos.x >= 0.
                    && pos.x < r.w as f64
                    && pos.y >= r.y as f64
                    && pos.y < (r.y + r.h) as f64
            })
        })
    }
    pub fn win(&self, p: Panel) -> &Window {
        &self.displays[self.display_index(p)]
            .as_ref()
            .unwrap()
            .window
    }
    pub fn redraw(&self) {
        for d in self.displays.iter().flatten() {
            if !d.hidden {
                d.window.request_redraw();
            }
        }
    }
    fn draw_stack(&mut self) -> Result<(), Box<dyn Error>> {
        let frames = self.stack_frames();
        let d = self.displays[0].as_mut().unwrap();
        let size = d.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        d.surface
            .resize(size.width.try_into()?, size.height.try_into()?)?;
        let mut pixels = d.surface.buffer_mut()?;
        let width = size.width as usize;
        for (p, rect) in PANELS.into_iter().zip(frames) {
            let Some(r) = rect else { continue };
            if r.w == 0 || r.h == 0 {
                continue;
            }
            let rows = &mut pixels[r.y as usize * width..(r.y + r.h) as usize * width];
            self.canvas
                .draw_stacked(&self.state, &self.view, p, rows, width, r.w as usize);
        }
        d.window.pre_present_notify();
        pixels.present()?;
        d.painted = true;
        Ok(())
    }
    pub fn draw(&mut self, p: Panel) -> Result<(), Box<dyn Error>> {
        if self.stacked {
            return self.draw_stack();
        }
        #[cfg(feature = "benchmark")]
        let begin = std::time::Instant::now();
        let d = self.displays[p as usize].as_mut().unwrap();
        let size = d.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        // macOS masks use points. Crossing a Retina boundary keeps the same mask.
        let mask_size = size.to_logical::<u32>(units(d.window.scale_factor()));
        let key = (
            mask_size.width,
            mask_size.height,
            self.view.shade[p as usize],
            self.view.menu == Some(p) && self.view.popup_kind().is_none(),
        );
        if d.mask_key != Some(key) {
            let mask = if key.3 {
                shape::Shape::default()
            } else {
                shape::Shape::new(self.canvas.skin(), p, key.2)
            };
            #[cfg(target_os = "macos")]
            if mask.empty() != d.mask.empty() {
                d.window.set_transparent(!mask.empty());
            }
            if !mask.empty() || !d.mask.empty() {
                mask.apply(&d.window, self.view.size(p).1);
            }
            d.mask = mask;
            d.mask_key = Some(key);
        }
        #[cfg(target_os = "macos")]
        {
            let mut tree = accessibility::Tree::skin(p, &self.state, &self.view);
            if p == Panel::Main && !key.2 && !key.3 {
                let (name, action) = if !self.view.modern && self.setup.library.bolt_library {
                    ("Media Library", "library")
                } else {
                    ("About YarixAmp", "about")
                };
                tree.add(
                    name,
                    action,
                    if self.view.modern {
                        [323, 136 + self.view.visual_height(), 18, 20]
                    } else {
                        [253, 91, 13, 15]
                    },
                );
            }
            d.accessible(tree);
        }
        let stride = self.view.size(p).0 * self.canvas.scale();
        let height = self.view.size(p).1 * self.canvas.scale();
        let (w, h) = (size.width as usize, size.height as usize);
        let (w, h) = if d.layer_scaling
            && (p == Panel::Eq || self.view.shade[p as usize])
            && w.is_multiple_of(stride)
            && h.is_multiple_of(height)
        {
            (stride, height)
        } else {
            (w, h)
        };
        d.surface
            .resize((w as u32).try_into()?, (h as u32).try_into()?)?;
        let mut pixels = d.surface.buffer_mut()?;
        self.canvas
            .draw_scaled(&self.state, &self.view, p, &mut pixels, w);
        pixels.present()?;
        #[cfg(feature = "benchmark")]
        if p == Panel::Main {
            eprintln!(
                "FRAME {} {}",
                self.state.position,
                begin.elapsed().as_nanos()
            );
        }
        d.painted = true;
        Ok(())
    }
    pub fn frames(&self) -> Frames {
        if self.stacked {
            return [None; 3];
        }
        PANELS.map(|p| {
            let win = &self.displays[p as usize].as_ref()?.window;
            let f = units(win.scale_factor());
            let pos = win.outer_position().ok()?.to_logical::<i32>(f);
            let size = win.outer_size().to_logical::<i32>(f);
            Some(Rect {
                x: pos.x,
                y: pos.y,
                w: size.width,
                h: size.height,
            })
        })
    }
    pub fn place(&self, frames: Frames) {
        #[cfg(target_os = "macos")]
        self.plugins.follow(frames, self.view.pinned);
        for (i, frame) in frames.into_iter().enumerate() {
            if let Some(f) = frame {
                let win = &self.displays[i].as_ref().unwrap().window;
                let pos = position(f.x, f.y);
                if win.outer_position().ok() != Some(pos.to_physical(win.scale_factor())) {
                    win.set_outer_position(pos);
                }
            }
        }
    }
    pub fn resize(&mut self) {
        let old = self.frames();
        let mut new = old;
        for p in PANELS {
            let Some(d) = &self.displays[p as usize] else {
                continue;
            };
            let win = &d.window;
            let size = self.window_size(p);
            let (w, h): (u32, u32) = size.to_physical::<u32>(win.scale_factor()).into();
            if let Some(f) = &mut new[p as usize] {
                let next = size.to_physical::<i32>(win.scale_factor() / units(win.scale_factor()));
                f.w = next.width;
                f.h = next.height;
            }
            if win.inner_size() != (w, h).into() {
                let _ = win.request_inner_size(size);
            }
        }
        self.place(layout::recover(layout::reflow(old, new), &self.monitors));
        self.view.scroll.limit(self.view.max_scroll());
        self.redraw();
    }
    pub fn toggle(&mut self, p: Panel) {
        let i = p as usize;
        self.view.visible[i] ^= true;
        if p == Panel::Playlist {
            self.view.editor.dialog = None;
            self.view.editor.marker = None;
        }
        self.view.menu = None;
        self.finish_drag();
        if self.stacked {
            self.cursors.leave(p);
            if !self.view.visible[self.source as usize] {
                self.source = Panel::Main;
            }
            self.resize();
        } else {
            self.redraw();
        }
    }
    pub fn pin(&mut self) {
        self.view.pinned = !self.view.pinned;
        #[cfg(target_os = "macos")]
        self.plugins.follow(self.frames(), self.view.pinned);
        #[cfg(not(target_os = "macos"))]
        if let Some(screen) = &self.video {
            screen.display.window.set_window_level(self.level());
        }
        for d in self.displays.iter().flatten() {
            d.window.set_window_level(self.level());
        }
    }
    pub fn point(&self, p: Panel) -> (i32, i32) {
        let d = self.displays[self.display_index(p)].as_ref().unwrap();
        let rect = self.panel_rect(p);
        let (w, h) = self.view.size(p);
        (
            (d.cursor.x * w as f64 / rect.w.max(1) as f64).floor() as i32,
            ((d.cursor.y - rect.y as f64) * h as f64 / rect.h.max(1) as f64).floor() as i32,
        )
    }
    #[cfg(target_os = "macos")]
    pub fn verify_window_moves(&self) {
        let start = self.frames();
        let main = start[0].unwrap();
        for screen in &self.monitors {
            let delta = (screen.x + 32 - main.x, screen.y + 32 - main.y);
            let moved = layout::drag(start, 0, delta, 0, None);
            self.place(moved);
            for (expected, actual) in moved.into_iter().zip(self.frames()) {
                let (a, b) = (expected.unwrap(), actual.unwrap());
                assert!(
                    a.x.abs_diff(b.x) <= 1 && a.y.abs_diff(b.y) <= 1,
                    "{a:?} moved to {b:?}"
                );
            }
        }
        self.place(start);
        println!("Checked player group on {} display(s)", self.monitors.len());
    }

    #[cfg(not(target_os = "macos"))]
    pub fn verify_docking(&self) {
        if self.stacked {
            let frames = self.stack_frames();
            assert!(self.displays[1..].iter().all(Option::is_none));
            for (p, r) in PANELS.into_iter().zip(frames) {
                let r = r.unwrap();
                assert_eq!(
                    self.under_pointer(PhysicalPosition::new(1., r.y as f64)),
                    Some(p)
                );
            }
            println!(
                "Verified Wayland player stack at {}x",
                self.win(Panel::Main).scale_factor()
            );
            return;
        }
        let start = self.frames();
        let [Some(main), Some(eq), Some(_)] = start else {
            panic!("Missing native player frames during docking check");
        };
        // Use a real window move without moving the user's mouse.
        let mut detached = eq;
        detached.x = main.x + 50;
        detached.y = main.y + main.h + 50;
        self.place([None, Some(detached), None]);
        let eq = self.frames()[1].unwrap();
        assert_eq!((eq.x, eq.y), (detached.x, detached.y));
        let delta = (main.x + 3 - eq.x, main.y + main.h + 4 - eq.y);
        let docked = layout::drag([Some(main), Some(eq), None], 1, delta, 8, None);
        self.place(docked);
        let moved = self.frames()[1].unwrap();
        assert_eq!((moved.x, moved.y), (main.x, main.y + main.h));
        self.place(start);
        println!("Verified equalizer docking");
    }

    pub fn finish_drag(&mut self) {
        if matches!(self.drag, Some(Drag::Seek(_))) {
            self.view.seek_preview = None;
        }
        if let Some(Drag::Move(start, cursor)) = self.drag.take() {
            self.check_monitors = true;
            let frames = self.drag_frames(self.source, start, cursor);
            self.place(layout::recover(frames, &self.monitors));
        }
    }
    pub fn begin_move(&mut self, p: Panel) {
        let frames = self.frames();
        if frames[p as usize].is_none() {
            // Wayland compositors own global window placement.
            let _ = self.win(p).drag_window();
        } else {
            self.drag = Some(Drag::Move(frames, self.cursor_in_desktop(p)));
        }
    }
    pub fn move_group(&self, p: Panel, start: Frames, cursor: PhysicalPosition<f64>) {
        self.place(self.drag_frames(p, start, cursor));
    }
    fn drag_frames(&self, p: Panel, start: Frames, cursor: PhysicalPosition<f64>) -> Frames {
        let win = self.win(p);
        let i = p as usize;
        let now = self.cursor_in_desktop(p);
        let delta = (
            (now.x - cursor.x).round() as i32,
            (now.y - cursor.y).round() as i32,
        );
        let screen = self.monitors.iter().copied().find(|s| {
            now.x >= s.x as f64
                && now.x < (s.x + s.w) as f64
                && now.y >= s.y as f64
                && now.y < (s.y + s.h) as f64
        });
        let start = if cfg!(target_os = "macos") {
            start
        } else {
            let sizes = PANELS.map(|panel| {
                let Some(d) = &self.displays[panel as usize] else {
                    return (0, 0);
                };
                self.size(panel)
                    .to_physical::<i32>(d.window.scale_factor())
                    .into()
            });
            layout::drag_dpi(start, i, sizes, (cursor.x, cursor.y))
        };
        layout::drag(
            start,
            i,
            delta,
            if self.view.display.snap {
                (f64::from(self.view.display.snap_distance) * win.scale_factor()
                    / units(win.scale_factor())
                    * self.scale)
                    .round() as i32
            } else {
                0
            },
            screen,
        )
    }

    #[cfg(target_os = "macos")]
    fn cursor_in_desktop(&self, _: Panel) -> PhysicalPosition<f64> {
        macos::pointer()
    }

    #[cfg(not(target_os = "macos"))]
    fn cursor_in_desktop(&self, p: Panel) -> PhysicalPosition<f64> {
        let d = self.displays[p as usize].as_ref().unwrap();
        // CursorMoved may refer to an earlier window position during an async move.
        #[cfg(windows)]
        {
            let mut point = windows_sys::Win32::Foundation::POINT::default();
            if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point) } != 0
            {
                return PhysicalPosition::new(f64::from(point.x), f64::from(point.y));
            }
        }
        #[cfg(target_os = "linux")]
        if let Some((conn, screen)) = &self.x11 {
            use x11rb::{connection::Connection, protocol::xproto::ConnectionExt};
            if let Ok(cookie) = conn.query_pointer(conn.setup().roots[*screen].root)
                && let Ok(point) = cookie.reply()
                && point.same_screen
            {
                return PhysicalPosition::new(f64::from(point.root_x), f64::from(point.root_y));
            }
        }
        let pos = d.window.outer_position().unwrap_or_default();
        PhysicalPosition::new(pos.x as f64 + d.cursor.x, pos.y as f64 + d.cursor.y)
    }
    pub fn sync_monitors(&mut self, el: &ActiveEventLoop) {
        let mut frames = self.frames();
        let mut new = frames;
        let mut changed = false;
        for p in PANELS {
            let i = p as usize;
            let logical = self.size(p);
            let Some(d) = &mut self.displays[i] else {
                continue;
            };
            let dpi = d.window.scale_factor();
            if d.dpi == dpi {
                continue;
            }
            changed = true;
            if let (Some(before), Some(after)) = (&mut frames[i], &mut new[i]) {
                let old = logical.to_physical::<i32>(d.dpi / units(d.dpi));
                let next = logical.to_physical::<i32>(dpi / units(dpi));
                before.w = old.width;
                before.h = old.height;
                after.w = next.width;
                after.h = next.height;
            }
            d.dpi = dpi;
            d.window.request_redraw();
        }
        if changed && self.stacked {
            self.displays[0].as_mut().unwrap().painted = false;
        }
        let screens: Vec<_> = el.available_monitors().map(monitor).collect();
        let rearranged = !screens.is_empty() && self.monitors != screens;
        if rearranged {
            self.monitors = screens;
            if self.displays.iter().any(Option::is_none) {
                self.restore_positions(el);
            }
            self.recover_panels();
        }
        let resized = changed && !cfg!(target_os = "macos");
        if !self.stacked && (resized || rearranged) {
            if let Some(Drag::Move(start, cursor)) = self.drag {
                self.move_group(self.source, start, cursor);
            } else {
                let target = if resized {
                    layout::reflow(frames, new)
                } else {
                    self.frames()
                };
                self.place(layout::recover(target, &self.monitors));
            }
        }
    }
}

pub(super) fn scale_pixels(src: &[u32], stride: usize, pixels: &mut [u32], width: usize) {
    let height = src.len() / stride;
    let rows = pixels.len() / width;
    if stride == width && height == rows {
        pixels.copy_from_slice(src);
    } else if width.is_multiple_of(stride) && rows.is_multiple_of(height) {
        for (source, block) in src
            .chunks_exact(stride)
            .zip(pixels.chunks_exact_mut(width * (rows / height)))
        {
            let (first, rest) = block.split_at_mut(width);
            for (run, &pixel) in first.chunks_exact_mut(width / stride).zip(source) {
                run.fill(pixel);
            }
            for line in rest.chunks_exact_mut(width) {
                line.copy_from_slice(first);
            }
        }
    } else {
        for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
            let base = y * height / rows * stride;
            for (x, pixel) in row.iter_mut().enumerate() {
                *pixel = src[base + x * stride / width];
            }
        }
    }
}

#[test]
fn scales_match_nearest_neighbor() {
    let src: Vec<_> = (0..35).collect();
    for (w, h) in [
        (7, 5),
        (14, 10),
        (42, 30),
        (56, 40),
        (14, 20),
        (11, 8),
        (3, 2),
    ] {
        let mut pixels = vec![0; w * h];
        scale_pixels(&src, 7, &mut pixels, w);
        for (n, pixel) in pixels.iter().enumerate() {
            assert_eq!(*pixel, src[(n / w * 5 / h) * 7 + n % w * 7 / w]);
        }
    }
}
