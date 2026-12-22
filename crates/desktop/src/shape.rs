//! One scan conversion for native clipping and pointer hit testing.
use crate::view::{HEIGHT, Panel, WIDTH};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
use yarixamp_core::skin::Skin;

#[derive(Default)]
pub struct Shape(Vec<[usize; 4]>);

impl Shape {
    pub fn new(skin: &Skin, p: Panel, shade: bool) -> Self {
        let key = match (p, shade) {
            (Panel::Main, false) => "normal",
            (Panel::Main, true) => "windowshade",
            (Panel::Eq, false) => "equalizer",
            (Panel::Eq, true) if skin.masks.contains_key("equalizerws") => "equalizerws",
            (Panel::Eq, true) => "equalizerwindowshade",
            _ => return Self::default(),
        };
        let Some(polys) = skin.masks.get(key) else {
            return Self::default();
        };
        if polys.iter().map(Vec::len).sum::<usize>() > 16384 {
            return Self::default();
        }
        let mut rects = Vec::<[usize; 4]>::new();
        let mut cuts = vec![];
        for y in 0..if shade { 14 } else { HEIGHT } {
            let scan = y as f64 + 0.5;
            let mut visible = [false; WIDTH];
            for polygon in polys {
                cuts.clear();
                for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
                    if (a[1] > scan) != (b[1] > scan) {
                        let x = a[0] + (scan - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                        cuts.push(((x - 0.5).ceil() as usize).min(WIDTH));
                    }
                }
                cuts.sort_unstable();
                for pair in cuts.as_chunks::<2>().0 {
                    visible[pair[0]..pair[1]].fill(true);
                }
            }
            let mut x = 0;
            while x < WIDTH {
                if !visible[x] {
                    x += 1;
                    continue;
                }
                let left = x;
                while x < WIDTH && visible[x] {
                    x += 1;
                }
                if let Some(last) = rects.last_mut()
                    && last[0] == left
                    && last[2] == x
                    && last[3] == y
                {
                    last[3] += 1;
                } else {
                    rects.push([left, y, x, y + 1]);
                }
            }
        }
        if rects.len() > 4096 {
            return Self::default();
        }
        Self(rects)
    }
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        self.0.is_empty()
            || self.0.iter().any(|&[l, t, r, b]| {
                (l..r).contains(&(x as usize)) && (t..b).contains(&(y as usize))
            })
    }
    pub fn apply(&self, win: &Window, h: usize) {
        let Ok(handle) = win.window_handle() else {
            return;
        };
        #[cfg(target_os = "macos")]
        {
            use objc2_app_kit::NSView;
            use objc2_core_graphics::CGMutablePath;
            use objc2_quartz_core::CAShapeLayer;
            use winit::platform::macos::WindowExtMacOS;
            let RawWindowHandle::AppKit(raw) = handle.as_raw() else {
                return;
            };
            // The live winit handle owns this NSView. Drawing runs on the main thread.
            let view: &NSView = unsafe { raw.ns_view.cast().as_ref() };
            let Some(layer) = view.layer() else { return };
            win.set_has_shadow(self.0.is_empty());
            if self.0.is_empty() {
                unsafe { layer.setMask(None) };
                return;
            }
            let bounds = layer.bounds();
            let mask = CAShapeLayer::layer();
            mask.setFrame(bounds);
            let path = CGMutablePath::new();
            let sx = bounds.size.width / WIDTH as f64;
            let sy = bounds.size.height / h as f64;
            for &[l, t, r, b] in &self.0 {
                let mut rect = bounds;
                rect.origin.x = l as f64 * sx;
                rect.origin.y = (h - b) as f64 * sy;
                rect.size.width = (r - l) as f64 * sx;
                rect.size.height = (b - t) as f64 * sy;
                // No transform. Coordinates are in layer points, independent of Retina density.
                unsafe { CGMutablePath::add_rect(Some(&path), std::ptr::null(), rect) };
            }
            mask.setPath(Some(&path));
            // A fresh, unattached layer cannot form a cycle with the window layer.
            unsafe { layer.setMask(Some(&mask)) };
        }
        #[cfg(any(windows, target_os = "linux"))]
        {
            let size = win.inner_size();
            let rects = self.0.iter().map(|&[l, t, r, b]| {
                let x = |v: usize| (v * size.width as usize).div_ceil(WIDTH) as i32;
                let y = |v: usize| (v * size.height as usize).div_ceil(h) as i32;
                [x(l), y(t), x(r), y(b)]
            });
            #[cfg(windows)]
            {
                use windows_sys::Win32::Graphics::Gdi::*;
                let RawWindowHandle::Win32(raw) = handle.as_raw() else {
                    return;
                };
                // SetWindowRgn takes ownership only on success. Null restores the rectangle.
                unsafe {
                    let region = if self.0.is_empty() {
                        std::ptr::null_mut()
                    } else {
                        CreateRectRgn(0, 0, 0, 0)
                    };
                    if !region.is_null() {
                        for [l, t, r, b] in rects {
                            let part = CreateRectRgn(l, t, r, b);
                            if part.is_null() {
                                DeleteObject(region);
                                return;
                            }
                            let ok = CombineRgn(region, region, part, RGN_OR);
                            DeleteObject(part);
                            if ok == 0 {
                                DeleteObject(region);
                                return;
                            }
                        }
                    }
                    if SetWindowRgn(raw.hwnd.get() as _, region, 1) == 0 && !region.is_null() {
                        DeleteObject(region);
                    }
                }
            }
            #[cfg(target_os = "linux")]
            {
                use x11rb::protocol::{
                    shape::{ConnectionExt, SK, SO},
                    xproto::{ClipOrdering, Rectangle},
                };
                let RawWindowHandle::Xlib(raw) = handle.as_raw() else {
                    return;
                };
                let Ok((conn, _)) = x11rb::connect(None) else {
                    return;
                };
                let id = raw.window as u32;
                let rects: Vec<_> = rects
                    .map(|[x, y, r, b]| Rectangle {
                        x: x as i16,
                        y: y as i16,
                        width: (r - x) as u16,
                        height: (b - y) as u16,
                    })
                    .collect();
                let request = if rects.is_empty() {
                    conn.shape_mask(SO::SET, SK::BOUNDING, id, 0, 0, x11rb::NONE)
                } else {
                    conn.shape_rectangles(
                        SO::SET,
                        SK::BOUNDING,
                        ClipOrdering::UNSORTED,
                        id,
                        0,
                        0,
                        &rects,
                    )
                };
                if let Ok(cookie) = request {
                    let _ = cookie.check();
                }
            }
        }
    }
}
#[test]
fn masks_union_clip_and_shade() {
    let skin = Skin {
        masks: yarixamp_core::skin::regions(
            "[Normal]\nNumPoints=4,4\nPointList=-1,0 8,0 8,6 -1,6 4,2 12,2 12,8 4,8\n[EqualizerWindowShade]\nNumPoints=3\nPointList=0,0 14,0 0,14",
        ),
        ..Default::default()
    };
    let normal = Shape::new(&skin, Panel::Main, false);
    assert!(normal.contains((0, 0)) && normal.contains((5, 3)) && normal.contains((11, 7)));
    assert!(!normal.contains((12, 7)));
    assert!(Shape::new(&skin, Panel::Main, true).contains((12, 7)));
    assert!(!Shape::new(&skin, Panel::Eq, true).contains((12, 7)));
}
