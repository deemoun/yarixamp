// Store desktop coordinates separately from the playlist and portable settings exports.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(super) const PLAYER: [&str; 3] = ["player", "equalizer", "playlist"];

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Geometry {
    frames: BTreeMap<String, Saved>,
    pub extra: (usize, usize),
    pub shade: [bool; 3],
    #[serde(default)]
    pub native: BTreeMap<String, [i32; 4]>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    screen: Rect,
    frame: Rect,
    factor: f64,
    size: (f64, f64),
    zoom: Option<f64>,
    maximized: bool,
}

// A rounded backing size on a lower-DPI display is not a user resize.
fn logical_size(
    previous: LogicalSize<f64>,
    pixels: winit::dpi::PhysicalSize<u32>,
    dpi: f64,
) -> LogicalSize<f64> {
    if previous.to_physical::<u32>(dpi) == pixels {
        previous
    } else {
        pixels.to_logical(dpi)
    }
}

fn factor(m: &winit::monitor::MonitorHandle) -> f64 {
    m.scale_factor() / units(m.scale_factor())
}

impl Saved {
    fn valid(&self) -> bool {
        [self.screen, self.frame].iter().all(|r| {
            r.x.unsigned_abs() <= 1_000_000
                && r.y.unsigned_abs() <= 1_000_000
                && (1..=100_000).contains(&r.w)
                && (1..=100_000).contains(&r.h)
        }) && (0.5..=16.).contains(&self.factor)
            && [self.size.0, self.size.1]
                .iter()
                .all(|v| (1.0..=32768.).contains(v))
    }

    fn target(&self, el: &ActiveEventLoop) -> Option<(Rect, f64)> {
        let m = el.available_monitors().min_by_key(|m| {
            let s = monitor(m.clone());
            (
                s != self.screen,
                s.x.abs_diff(self.screen.x)
                    .saturating_add(s.y.abs_diff(self.screen.y)),
            )
        })?;
        Some((monitor(m.clone()), factor(&m)))
    }

    fn restore(&self, screen: Rect, factor: f64, size: LogicalSize<f64>) -> Rect {
        let scale = |v: i32| (v as f64 * factor / self.factor).round() as i32;
        let w = (size.width * factor).round() as i32;
        let h = (size.height * factor).round() as i32;
        Rect {
            x: screen.x + scale(self.frame.x - self.screen.x).clamp(0, (screen.w - w).max(0)),
            y: screen.y + scale(self.frame.y - self.screen.y).clamp(0, (screen.h - h).max(0)),
            w,
            h,
        }
    }
}

impl Geometry {
    pub fn read(path: &std::path::Path) -> Result<Self, Box<dyn Error>> {
        let g: Self = serde_json::from_slice(&std::fs::read(path)?)?;
        let (w, h) = g.extra;
        if !g.native.values().all(|[x, y, w, h]| {
            x.unsigned_abs() <= 1_000_000
                && y.unsigned_abs() <= 1_000_000
                && (1..=32768).contains(w)
                && (1..=32768).contains(h)
        }) {
            return Err("Invalid native window geometry".into());
        }
        if w > 500
            || h > 580
            || !w.is_multiple_of(25)
            || !h.is_multiple_of(29)
            || !g.frames.values().all(Saved::valid)
        {
            return Err("Invalid window geometry".into());
        }
        Ok(g)
    }

    pub(crate) fn remember(&mut self, d: &Display) {
        let win = &d.window;
        if win.is_minimized() == Some(true) || win.fullscreen().is_some() {
            return;
        }
        let maximized = win.is_resizable() && win.is_maximized();
        if maximized && let Some(previous) = self.frames.get_mut(d.key) {
            previous.maximized = true;
            return;
        }
        let Some(m) = win.current_monitor() else {
            return;
        };
        let screen = monitor(m.clone());
        let dpi = win.scale_factor();
        let pos = win
            .outer_position()
            .ok()
            .map(|p| p.to_logical::<i32>(units(dpi)));
        let outer = win.outer_size().to_logical::<i32>(units(dpi));
        let inner = logical_size(d.logical_size, win.inner_size(), dpi);
        let saved = Saved {
            screen,
            frame: Rect {
                x: pos.map_or(screen.x, |p| p.x),
                y: pos.map_or(screen.y, |p| p.y),
                w: outer.width,
                h: outer.height,
            },
            factor: factor(&m),
            size: (inner.width, inner.height),
            zoom: Some(d.panel_zoom),
            maximized,
        };
        if saved.valid() {
            self.frames.insert(d.key.into(), saved);
        }
    }

    pub(super) fn panel(
        &self,
        key: &str,
        el: &ActiveEventLoop,
        attrs: winit::window::WindowAttributes,
        mut size: LogicalSize<f64>,
        zoom: f64,
    ) -> winit::window::WindowAttributes {
        let Some(saved) = self.frames.get(key) else {
            return attrs.with_inner_size(size);
        };
        let Some((screen, f)) = saved.target(el) else {
            return attrs.with_inner_size(size);
        };
        let border_w = (saved.frame.w as f64 / saved.factor - saved.size.0).max(0.);
        let border_h = (saved.frame.h as f64 / saved.factor - saved.size.1).max(0.);
        // A saved size must not override a scale chosen while the panel was closed.
        if attrs.resizable
            && saved.zoom.map_or(
                saved.size.0 >= size.width && saved.size.1 >= size.height,
                |previous| (previous - zoom).abs() < 0.0001,
            )
        {
            size.width = saved.size.0.min((screen.w as f64 / f - border_w).max(1.));
            size.height = saved.size.1.min((screen.h as f64 / f - border_h).max(1.));
        }
        let outer = LogicalSize::new(size.width + border_w, size.height + border_h);
        let r = saved.restore(screen, f, outer);
        // AppKit creates a window at the content origin, but we save its outer frame.
        let y = if cfg!(target_os = "macos") {
            r.y + border_h.round() as i32
        } else {
            r.y
        };
        let maximize = attrs.resizable && saved.maximized;
        attrs
            .with_position(position(r.x, y))
            .with_inner_size(size)
            .with_maximized(maximize)
    }
}

impl App {
    pub(crate) fn restore_positions(&mut self, el: &ActiveEventLoop) {
        let old = PLAYER.map(|key| self.geometry.frames.get(key).map(|p| p.frame));
        let restored = PANELS.map(|p| {
            let saved = self.geometry.frames.get(PLAYER[p as usize])?;
            let (screen, f) = saved.target(el)?;
            Some(saved.restore(screen, f, self.size(p)))
        });
        let screens: Vec<_> = el.available_monitors().map(monitor).collect();
        let frames = layout::recover(layout::reflow(old, restored), &screens);
        for (i, frame) in frames.into_iter().enumerate() {
            if self.displays[i].is_none()
                && let Some(r) = frame
            {
                self.origins[i] = Some((r.x, r.y));
            }
        }
    }

    pub(crate) fn capture_windows(&mut self) {
        #[cfg(not(target_os = "macos"))]
        if let Some(movie) = &self.video {
            self.geometry.remember(&movie.display);
        }
        self.geometry.extra = self.view.extra;
        self.geometry.shade = self.view.shade;
        for d in self
            .displays
            .iter()
            .flatten()
            .filter(|_| !self.stacked)
            .chain(
                [
                    self.setup.display.as_ref(),
                    self.library.display.as_ref(),
                    self.museum.as_ref().map(|b| &b.display),
                    self.dialog.as_ref().map(|d| &d.display),
                    #[cfg(not(target_os = "macos"))]
                    self.tags.window.as_ref().map(|d| &d.display),
                ]
                .into_iter()
                .flatten(),
            )
        {
            self.geometry.remember(d);
        }
    }
}

impl App {
    #[cfg(target_os = "macos")]
    pub(crate) fn verify_geometry(&mut self, el: &ActiveEventLoop) {
        assert!(self.smoke);
        let win = &self.setup.display.as_ref().unwrap().window;
        let screen = monitor(win.current_monitor().unwrap());
        let _ = win.request_inner_size(LogicalSize::new(580., 396.));
        win.set_outer_position(position(screen.x + 42, screen.y + 50));
        let expected = (
            win.outer_position()
                .unwrap()
                .to_logical::<i32>(win.scale_factor()),
            win.inner_size().to_logical::<i32>(win.scale_factor()),
        );
        self.capture_windows();
        let file = self.profile.as_ref().unwrap().dir.join("windows.json");
        profile::write(&file, &serde_json::to_vec(&self.geometry).unwrap()).unwrap();
        self.setup_event(WindowEvent::CloseRequested);
        self.geometry = Geometry::read(&file).unwrap();
        self.show_settings(el);
        self.setup_event(WindowEvent::RedrawRequested);
        let win = &self.setup.display.as_ref().unwrap().window;
        let actual = (
            win.outer_position()
                .unwrap()
                .to_logical::<i32>(win.scale_factor()),
            win.inner_size().to_logical::<i32>(win.scale_factor()),
        );
        assert_eq!(actual, expected);
        println!("Settings geometry restored");
    }

    pub(crate) fn auxiliary_event(&mut self, id: WindowId, event: &mut WindowEvent) {
        if !matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::CloseRequested
        ) {
            return;
        }
        let Some(d) = [
            self.setup.display.as_mut(),
            self.library.display.as_mut(),
            self.museum.as_mut().map(|b| &mut b.display),
            self.dialog.as_mut().map(|d| &mut d.display),
            #[cfg(not(target_os = "macos"))]
            self.tags.window.as_mut().map(|d| &mut d.display),
            #[cfg(not(target_os = "macos"))]
            self.video.as_mut().map(|s| &mut s.display),
        ]
        .into_iter()
        .flatten()
        .find(|d| d.window.id() == id) else {
            return;
        };
        let win = &d.window;
        self.check_monitors = true;
        if let WindowEvent::ScaleFactorChanged {
            scale_factor,
            inner_size_writer,
        } = event
        {
            if !win.is_maximized() && win.fullscreen().is_none() {
                let _ =
                    inner_size_writer.request_inner_size(d.logical_size.to_physical(*scale_factor));
            }
            d.dpi = *scale_factor;
            win.request_redraw();
        } else if d.dpi == win.scale_factor() {
            if let WindowEvent::Resized(size) = event
                && size.width > 0
                && size.height > 0
                && !win.is_maximized()
                && win.fullscreen().is_none()
            {
                d.logical_size = logical_size(d.logical_size, *size, d.dpi);
            }
            self.geometry.remember(d);
        }
    }

    pub(super) fn recover_panels(&self) {
        for d in [
            self.setup.display.as_ref(),
            self.library.display.as_ref(),
            self.museum.as_ref().map(|b| &b.display),
            self.dialog.as_ref().map(|d| &d.display),
            #[cfg(not(target_os = "macos"))]
            self.tags.window.as_ref().map(|d| &d.display),
            #[cfg(not(target_os = "macos"))]
            self.video.as_ref().map(|s| &s.display),
        ]
        .into_iter()
        .flatten()
        {
            let win = &d.window;
            if win.is_minimized() == Some(true) || win.fullscreen().is_some() || win.is_maximized()
            {
                continue;
            }
            let Ok(pos) = win.outer_position() else {
                continue;
            };
            let unit = units(win.scale_factor());
            let pos = pos.to_logical::<i32>(unit);
            let size = win.outer_size().to_logical::<i32>(unit);
            let r = Rect {
                x: pos.x,
                y: pos.y,
                w: size.width,
                h: size.height,
            };
            if let Some(next) = layout::recover([Some(r), None, None], &self.monitors)[0]
                && next != r
            {
                win.set_outer_position(position(next.x, next.y));
            }
        }
    }
}

#[test]
fn restore_across_dpi_and_missing_monitors() {
    let original = LogicalSize::new(580.5, 396.5);
    let mut logical = original;
    for dpi in [2., 1., 1.25, 1.5, 2.] {
        logical = logical_size(logical, logical.to_physical(dpi), dpi);
        assert_eq!(logical, original);
    }
    assert_eq!(
        logical_size(logical, winit::dpi::PhysicalSize::new(800, 600), 1.25),
        LogicalSize::new(640., 480.)
    );
    let screen = Rect {
        x: -1920,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let saved = Saved {
        screen,
        frame: Rect {
            x: -1820,
            y: 64,
            w: 500,
            h: 310,
        },
        factor: 1.,
        size: (500., 310.),
        zoom: None,
        maximized: false,
    };
    let size = LogicalSize::new(500., 310.);
    assert_eq!(saved.restore(screen, 1., size), saved.frame);
    let retina = Rect {
        x: 0,
        y: 0,
        w: 2880,
        h: 1800,
    };
    assert_eq!(
        saved.restore(retina, 2., size),
        Rect {
            x: 200,
            y: 128,
            w: 1000,
            h: 620
        }
    );
    let smaller = Rect {
        x: 40,
        y: 32,
        w: 540,
        h: 340,
    };
    assert_eq!(
        saved.restore(smaller, 1., size),
        Rect {
            x: 80,
            y: 62,
            w: 500,
            h: 310
        }
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("windows.json");
    let mut geometry = Geometry {
        extra: (50, 29),
        shade: [false, true, false],
        ..Default::default()
    };
    geometry.frames.insert("settings".into(), saved);
    let write = |g: &Geometry| profile::write(&path, &serde_json::to_vec(g).unwrap()).unwrap();
    write(&geometry);
    let read = Geometry::read(&path).unwrap();
    assert_eq!(read.frames["settings"].frame.x, -1820);
    assert_eq!(read.extra, geometry.extra);
    assert_eq!(read.shade, geometry.shade);
    geometry.frames.get_mut("settings").unwrap().factor = 0.;
    write(&geometry);
    assert!(Geometry::read(&path).is_err());
}
