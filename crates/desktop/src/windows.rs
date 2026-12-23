use super::*;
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
pub struct Display {
    pub mask: shape::Shape,
    pub mask_key: Option<(u32, u32, bool, bool)>,
    dpi: f64,
    panel_zoom: f64,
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
fn panel_zoom(scale: usize, w: f64, h: f64, screen: Option<(f64, f64)>) -> f64 {
    let zoom = scale as f64 / 2.;
    screen.map_or(zoom, |(sw, sh)| {
        zoom.min((sw - 24.) / w).min((sh - 56.) / h).max(0.5)
    })
}

#[test]
fn panel_scale_tracks_player_and_fits_small_screens() {
    for scale in 1..=4 {
        assert_eq!(
            550. * panel_zoom(scale, 550., 250., None),
            275. * scale as f64
        );
    }
    let zoom = panel_zoom(4, 736., 602., Some((1200., 800.)));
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
        w: usize,
        h: usize,
    ) -> Display {
        let player = self.win(Panel::Main);
        let zoom = panel_zoom(self.scale, w as f64, h as f64, available(player));
        let size = LogicalSize::new(w as f64 * zoom, h as f64 * zoom);
        if attrs.resizable {
            attrs = attrs.with_min_inner_size(LogicalSize::new(740. * zoom, 340. * zoom));
        }
        if !attrs.decorations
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
        let mut display = Display::new(el, attrs.with_inner_size(size));
        display.panel_zoom = zoom;
        display
    }
    pub(crate) fn scale_panels(&mut self) {
        #[cfg(target_os = "macos")]
        unsafe {
            unsafe extern "C" {
                fn desktop_panel_scale(scale: f64);
            }
            desktop_panel_scale(self.scale as f64 / 2.);
        }
        for d in [
            self.setup.display.as_mut(),
            self.library.display.as_mut(),
            self.museum.as_mut().map(|b| &mut b.display),
            self.dialog.as_mut().map(|d| &mut d.display),
        ]
        .into_iter()
        .flatten()
        {
            let size = d.window.inner_size().to_logical::<f64>(d.panel_dpi());
            let (w, h) = (size.width.round(), size.height.round());
            if w == 0. || h == 0. {
                continue;
            }
            let zoom = panel_zoom(self.scale, w, h, available(&d.window));
            if (zoom - d.panel_zoom).abs() > 0.0001 {
                d.panel_zoom = zoom;
                if d.window.is_resizable() {
                    d.window
                        .set_min_inner_size(Some(LogicalSize::new(740. * zoom, 340. * zoom)));
                }
                let _ = d
                    .window
                    .request_inner_size(LogicalSize::new(w * zoom, h * zoom));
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

    pub fn new(el: &ActiveEventLoop, attrs: winit::window::WindowAttributes) -> Self {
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
        let window = Rc::new(el.create_window(attrs).expect("create desktop window"));
        let context = softbuffer::Context::new(window.clone()).expect("create display context");
        let surface =
            softbuffer::Surface::new(&context, window.clone()).expect("create window surface");
        window.request_redraw();
        Self {
            mask: Default::default(),
            mask_key: None,
            dpi: window.scale_factor(),
            panel_zoom: 1.,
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
        for p in PANELS {
            let i = p as usize;
            if self.view.visible[i] == self.displays[i].is_some() {
                continue;
            }
            if !self.view.visible[i] {
                self.cursors.leave(p);
                self.displays[i] = None;
                continue;
            }
            let title = match p {
                Panel::Main => "YarixAmp",
                Panel::Eq => "YarixAmp Equalizer",
                Panel::Playlist => "YarixAmp Playlist",
            };
            let mut attrs = Window::default_attributes()
                .with_title(title)
                .with_inner_size(self.size(p))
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
            let display = Display::new(el, attrs);
            #[cfg(target_os = "macos")]
            let display = Display {
                layer_scaling: enable_layer_scaling(&display.window),
                ..display
            };
            self.displays[i] = Some(display);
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
        let scale = if p == Panel::Eq && !self.view.display.eq_linked {
            1
        } else {
            self.scale
        };
        LogicalSize::new((w * scale) as f64, (h * scale) as f64)
    }
    pub fn win(&self, p: Panel) -> &Window {
        &self.displays[p as usize].as_ref().unwrap().window
    }
    pub fn redraw(&self) {
        for d in self.displays.iter().flatten() {
            if !d.hidden {
                d.window.request_redraw();
            }
        }
    }
    pub fn draw(&mut self, p: Panel) -> Result<(), Box<dyn Error>> {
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
            self.view.menu == Some(p),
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
                let (name, action) = if self.setup.library.bolt_library {
                    ("Media Library", "library")
                } else {
                    ("About YarixAmp", "about")
                };
                tree.add(name, action, [253, 91, 13, 15]);
            }
            d.accessible(tree);
        }
        let stride = self.view.size(p).0 * self.canvas.scale();
        let src = self.canvas.draw(&self.state, &self.view, p);
        let height = src.len() / stride;
        let (w, h) = (size.width as usize, size.height as usize);
        let (w, h) = if d.layer_scaling && w.is_multiple_of(stride) && h.is_multiple_of(height) {
            (stride, height)
        } else {
            (w, h)
        };
        d.surface
            .resize((w as u32).try_into()?, (h as u32).try_into()?)?;
        let mut pixels = d.surface.buffer_mut()?;
        scale_pixels(src, stride, &mut pixels, w);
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
            let size = self.size(p);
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
        self.redraw();
    }
    pub fn pin(&mut self) {
        self.view.pinned = !self.view.pinned;
        #[cfg(target_os = "macos")]
        self.plugins.follow(self.frames(), self.view.pinned);
        for d in self.displays.iter().flatten() {
            d.window.set_window_level(self.level());
        }
    }
    pub fn point(&self, p: Panel) -> (i32, i32) {
        let d = self.displays[p as usize].as_ref().unwrap();
        let size = d.window.inner_size();
        let (w, h) = self.view.size(p);
        (
            (d.cursor.x * w as f64 / size.width.max(1) as f64).floor() as i32,
            (d.cursor.y * h as f64 / size.height.max(1) as f64).floor() as i32,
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

    pub fn finish_drag(&mut self) {
        if matches!(self.drag, Some(Drag::Seek(_))) {
            self.view.seek_preview = None;
        }
        if matches!(self.drag.take(), Some(Drag::Move(..))) {
            self.check_monitors = true;
            self.place(layout::recover(self.frames(), &self.monitors));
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
        let win = self.win(p);
        let i = p as usize;
        let now = self.cursor_in_desktop(p);
        let delta = (
            (now.x - cursor.x).round() as i32,
            (now.y - cursor.y).round() as i32,
        );
        #[cfg(target_os = "macos")]
        let screen = self.monitors.iter().copied().find(|s| {
            now.x >= s.x as f64
                && now.x < (s.x + s.w) as f64
                && now.y >= s.y as f64
                && now.y < (s.y + s.h) as f64
        });
        #[cfg(not(target_os = "macos"))]
        let screen = win.current_monitor().map(monitor);
        self.place(layout::drag(
            start,
            i,
            delta,
            if self.view.display.snap {
                (f64::from(self.view.display.snap_distance) * win.scale_factor()
                    / units(win.scale_factor())
                    * self.scale as f64) as i32
            } else {
                0
            },
            screen,
        ));
    }

    #[cfg(target_os = "macos")]
    fn cursor_in_desktop(&self, _: Panel) -> PhysicalPosition<f64> {
        macos::pointer()
    }

    #[cfg(not(target_os = "macos"))]
    fn cursor_in_desktop(&self, p: Panel) -> PhysicalPosition<f64> {
        let d = self.displays[p as usize].as_ref().unwrap();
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
        if changed && !cfg!(target_os = "macos") {
            self.place(layout::reflow(frames, new));
        }
        let screens: Vec<_> = el.available_monitors().map(monitor).collect();
        if !screens.is_empty() && self.monitors != screens {
            self.monitors = screens;
            if !matches!(self.drag, Some(Drag::Move(..))) {
                self.place(layout::recover(self.frames(), &self.monitors));
            }
        }
        if !cfg!(target_os = "macos") && changed && matches!(self.drag, Some(Drag::Move(..))) {
            self.begin_move(self.source);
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
