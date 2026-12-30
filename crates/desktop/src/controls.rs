use ab_glyph::{Font, FontVec, ScaleFont, point};
use std::path::PathBuf;
#[cfg(any(target_os = "macos", windows))]
fn system_fonts() -> [PathBuf; 3] {
    #[cfg(target_os = "macos")]
    let paths = [
        "/System/Library/Fonts/Helvetica.ttc",
        "/System/Library/Fonts/HelveticaNeue.ttc",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ]
    .map(PathBuf::from);
    #[cfg(windows)]
    let paths = ["segoeui.ttf", "arial.ttf", "tahoma.ttf"].map(|file| {
        PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
            .join("Fonts")
            .join(file)
    });
    paths
}

const UI_CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя©·—•…";

fn load_font(path: &std::path::Path) -> Option<FontVec> {
    FontVec::try_from_vec(std::fs::read(path).ok()?).ok()
}

#[cfg(any(target_os = "macos", windows))]
pub fn font() -> Option<FontVec> {
    let mut first = None;
    for candidate in system_fonts().iter().filter_map(|path| load_font(path)) {
        if UI_CHARS.chars().all(|c| candidate.glyph_id(c).0 != 0) {
            return Some(candidate);
        }
        first.get_or_insert(candidate);
    }
    first
}

#[cfg(target_os = "linux")]
pub fn font() -> Option<FontVec> {
    linux_font("DejaVuSans.ttf", "sans-serif:lang=ru")
}

#[cfg(target_os = "linux")]
fn linux_font(name: &str, face: &str) -> Option<FontVec> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(font) = load_font(&exe.with_file_name(name))
    {
        return Some(font);
    }
    for dir in [
        "/usr/share/fonts/truetype/dejavu",
        "/usr/share/fonts/dejavu",
        "/usr/share/fonts/TTF",
    ] {
        if let Some(font) = load_font(&PathBuf::from(dir).join(name)) {
            return Some(font);
        }
    }
    if name == "DejaVuSans.ttf"
        && let Some(font) = load_font(std::path::Path::new(
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ))
    {
        return Some(font);
    }
    use std::os::unix::ffi::OsStringExt;
    let matched = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", face])
        .output()
        .ok()?;
    if !matched.status.success() {
        return None;
    }
    load_font(&PathBuf::from(std::ffi::OsString::from_vec(matched.stdout)))
}

pub const LIST_FONTS: [&str; 4] = ["System", "Bold", "Monospace", "Serif"];

pub fn music_font(index: usize) -> Option<&'static FontVec> {
    use std::sync::OnceLock;
    static FONTS: [OnceLock<Option<FontVec>>; LIST_FONTS.len()] =
        [const { OnceLock::new() }; LIST_FONTS.len()];
    let face = FONTS.get(index)?.get_or_init(|| {
        if index == 0 {
            return font();
        }
        #[cfg(target_os = "macos")]
        let face = load_font(
            &PathBuf::from("/System/Library/Fonts")
                .join(["Supplemental/Arial Bold.ttf", "Menlo.ttc", "Times.ttc"][index - 1]),
        );
        #[cfg(windows)]
        let face = load_font(
            &system_fonts()[0]
                .with_file_name(["segoeuib.ttf", "consola.ttf", "times.ttf"][index - 1]),
        );
        #[cfg(target_os = "linux")]
        let face = linux_font(
            [
                "DejaVuSans-Bold.ttf",
                "DejaVuSansMono.ttf",
                "DejaVuSerif.ttf",
            ][index - 1],
            [
                "sans-serif:weight=bold:lang=ru",
                "monospace:lang=ru",
                "serif:lang=ru",
            ][index - 1],
        );
        face.filter(|f| UI_CHARS.chars().all(|ch| f.glyph_id(ch).0 != 0))
    });
    face.as_ref()
        .or_else(|| if index == 0 { None } else { music_font(0) })
}

#[derive(Clone, Copy)]
pub struct TextLine {
    pub size: f32,
    baseline: f32,
}

impl TextLine {
    pub fn music(face: &FontVec, size: usize, height: usize) -> Self {
        // Some fonts put Cyrillic accents above their reported ascent.
        let font = face.as_scaled(1000.);
        let bounds = |c| {
            face.outline_glyph(font.scaled_glyph(c))
                .map(|g| g.px_bounds())
        };
        let up = bounds('Й').map_or(font.ascent(), |r| -r.min.y);
        let down = bounds('g').map_or(-font.descent(), |r| r.max.y);
        let height = height as f32;
        let size = size as f32 * ((height - 0.5) * 1000. / (up + down) / height).min(1.);
        Self {
            size,
            baseline: (height + size * (up - down) / 1000.) / 2.,
        }
    }
}

pub struct Paint<'a> {
    pub theme: Palette,
    pub font: &'a FontVec,
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub dpi: f32,
    #[cfg(target_os = "macos")]
    pub access: Option<&'a mut crate::accessibility::Tree>,
}
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub ink: u32,
    pub accent: u32,
    pub selected: u32,
    pub selected_text: u32,
    pub face: u32,
    pub label: u32,
    pub selected_ink: u32,
    button_ink: u32,
    pub button: u32,
    pub edge: u32,
    pub highlight: u32,
    pub display: (u32, u32),
    pub trace: [u32; 19],
}

fn luminance(c: u32) -> f32 {
    let linear = |shift: u32| {
        let v = ((c >> shift) & 255) as f32 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
}

fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub(crate) fn readable(text: u32, bg: u32) -> u32 {
    if contrast(text, bg) >= 4.5 {
        text
    } else if contrast(0, bg) >= 4.5 {
        0
    } else {
        0xffffff
    }
}

pub(crate) fn mix(a: u32, b: u32, percent: u32) -> u32 {
    let channel = |shift: u32| {
        (((a >> shift & 255) * (100 - percent) + (b >> shift & 255) * percent) / 100) << shift
    };
    channel(16) | channel(8) | channel(0)
}

impl Palette {
    pub fn new(skin: &yarixamp_core::skin::Skin) -> Self {
        let color = |key, fallback| skin.colors.get(key).copied().unwrap_or(fallback);
        let bg = color("NORMALBG", 0);
        let ink = readable(color("NORMAL", 0x00ff00), bg);
        let accent = readable(color("CURRENT", 0xffffff), bg);
        let mut selected = color("SELECTEDBG", 0xc6);
        if contrast(selected, bg) < 1.4 {
            selected = mix(bg, accent, 50);
        }
        // PLEDIT describes the list, not the surrounding case and transport buttons.
        let sample = |sheet: &str, x: u32, y: u32| {
            let img = skin.images.get(sheet)?;
            let [r, g, b, a] = img.get_pixel_checked(x * skin.scale, y * skin.scale)?.0;
            (a != 0).then_some(u32::from_be_bytes([0, r, g, b]))
        };
        let afterglow = bg == 0x070c1d && accent == 0x4cfff2;
        let (face, button, edge, highlight, label) = if afterglow {
            (0x191e39, 0x343b5b, 0x777fa9, 0xff538e, ink)
        } else {
            let case = sample("MAIN", 106, 40).unwrap_or(bg);
            let mut face = mix(bg, case, 85);
            if contrast(face, bg) < 1.12 {
                face = mix(bg, accent, 9);
            }
            if contrast(face, accent) < 4.5 {
                face = bg;
            }
            let button = sample("CBUTTONS", 27, 4).unwrap_or(face);
            let button = if contrast(button, face) < 1.4 {
                mix(face, accent, 24)
            } else {
                button
            };
            let stripe = sample("TITLEBAR", 72, 5).unwrap_or(face);
            let highlight = if contrast(stripe, face) >= 4.5 {
                stripe
            } else {
                accent
            };
            let label = if contrast(button, face) >= 4.5 {
                button
            } else {
                readable(ink, face)
            };
            (face, button, mix(face, accent, 52), highlight, label)
        };
        // Match extended glyphs and system fonts to the bitmap A and space.
        let paper = sample("TEXT", 150, 0).unwrap_or(bg);
        let glyph = (0..30)
            .filter_map(|i| sample("TEXT", i % 5, i / 5))
            .max_by(|a, b| contrast(*a, paper).total_cmp(&contrast(*b, paper)))
            .unwrap_or(ink);
        let display = (readable(glyph, paper), paper);
        let trace = std::array::from_fn(|i| {
            if afterglow {
                return accent;
            }
            let row = i as u32;
            let base = sample("EQMAIN", 56, 294 + row)
                .or_else(|| sample("EQMAIN", 142, 17 + row))
                .unwrap_or(bg);
            let line = sample("EQMAIN", 115, 294 + row).unwrap_or(display.0);
            if contrast(line, base) >= 3. {
                line
            } else {
                readable(accent, base)
            }
        });
        Self {
            display,
            trace,
            bg,
            ink,
            accent,
            selected,
            selected_text: readable(accent, selected),
            selected_ink: readable(ink, selected),
            button_ink: readable(if afterglow { ink } else { face }, button),
            face,
            button,
            edge,
            highlight,
            label,
        }
    }
    #[cfg(test)]
    pub fn check_contrast(self) {
        for (text, background) in [
            (self.ink, self.bg),
            (self.label, self.face),
            (self.accent, self.face),
            (self.accent, self.bg),
            (self.selected_text, self.selected),
            (self.selected_ink, self.selected),
            (self.button_ink, self.button),
            self.display,
        ] {
            assert!(
                contrast(text, background) >= 4.5,
                "{text:06x} on {background:06x}"
            );
        }
    }
    #[cfg(target_os = "macos")]
    pub fn apply_native(self) {
        unsafe extern "C" {
            fn desktop_theme(
                face: u32,
                bg: u32,
                ink: u32,
                accent: u32,
                button: u32,
                button_ink: u32,
                dark: bool,
            );
        }
        unsafe {
            desktop_theme(
                self.face,
                self.bg,
                self.ink,
                self.accent,
                self.button,
                self.button_ink,
                luminance(self.face) < 0.18,
            )
        }
    }
    pub fn button_text(self, primary: bool) -> u32 {
        if primary { self.bg } else { self.button_ink }
    }
}

use std::time::{Duration, Instant};
use winit::event_loop::{ActiveEventLoop, ControlFlow};

pub fn checkbox(p: &mut Paint, x: usize, y: usize, checked: bool) {
    let t = p.theme;
    if checked {
        p.rounded([x, y + 2, 20, 20], 5, t.accent);
        for i in 0..12 {
            let dy = if i < 4 { 10 + i } else { 18 - i };
            p.rect(x + 4 + i, y + dy, 2, 3, t.bg);
        }
    } else {
        p.rounded([x, y + 2, 20, 20], 5, t.edge);
        p.rounded([x + 2, y + 4, 16, 16], 3, t.bg);
    }
}

pub fn clear_rect([x, y, w, h]: [usize; 4]) -> [usize; 4] {
    [x + w - 28, y, 28, h]
}

#[derive(Default)]
pub struct SearchCaret {
    pub visible: bool,
    pub focused: bool,
    next_blink: Option<Instant>,
}

impl SearchCaret {
    pub fn reset(&mut self) {
        self.focused = true;
        self.next_blink = None;
    }

    pub fn blink(&mut self, display: &crate::Display, el: &ActiveEventLoop, focused: bool) {
        let win = &display.window;
        let active = focused && !display.hidden && win.has_focus();
        let before = self.visible;
        if let Some(next) = self.tick(Instant::now(), active)
            && !matches!(el.control_flow(), ControlFlow::WaitUntil(t) if t <= next)
        {
            el.set_control_flow(ControlFlow::WaitUntil(next));
        }
        if before != self.visible {
            win.request_redraw();
        }
    }

    pub fn tick(&mut self, now: Instant, active: bool) -> Option<Instant> {
        if !active {
            self.visible = false;
            self.next_blink = None;
        } else if self.next_blink.is_none_or(|t| now >= t) {
            self.visible = self.next_blink.is_none() || !self.visible;
            self.next_blink = Some(now + Duration::from_millis(500));
        }
        self.next_blink
    }

    pub fn draw(
        &self,
        p: &mut Paint,
        rect: [usize; 4],
        [_label, placeholder]: [&str; 2],
        input: &str,
        selected: bool,
        clearable: bool,
    ) {
        let [x, y, width, h] = rect;
        let w = if clearable {
            clear_rect(rect)[0] - x
        } else {
            width
        };
        let t = p.theme;
        p.field(rect);
        if selected && !input.is_empty() {
            p.rounded([x + 2, y + 2, w - 4, h - 4], 4, t.selected);
        }
        let (text, advance) = p.visible_query(input, w - 16);
        if input.is_empty() {
            p.label(x + 11, y + 1, w - 16, placeholder, t.ink);
        } else {
            p.label(
                x + 7,
                y + 1,
                w - 12,
                text,
                if selected { t.selected_text } else { t.ink },
            );
        }
        if self.visible && !selected {
            p.rect(x + 7 + advance, y + 4, 2, h - 8, t.accent);
        }
        #[cfg(target_os = "macos")]
        if let Some(tree) = p.access.as_deref_mut() {
            tree.click(&format!("{_label}, {input}"), [x, y, w, h]);
        }
        if clearable {
            let [left, top, width, height] = clear_rect(rect);
            p.rounded([left + 3, top + 2, width - 6, height - 4], 5, t.button);
            for i in 0..10 {
                p.rect(left + 8 + i, top + 6 + i, 3, 3, t.button_text(false));
                p.rect(left + 17 - i, top + 6 + i, 3, 3, t.button_text(false));
            }
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click("Clear search", clear_rect(rect));
            }
        }
    }
}

impl Paint<'_> {
    pub fn px(&self, v: usize) -> usize {
        (v as f32 * self.dpi).round() as usize
    }
    pub fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) {
        let x1 = self.px(x).min(self.width);
        let x2 = self.px(x + w).min(self.width);
        let y2 = self.px(y + h).min(self.pixels.len() / self.width);
        for r in self.px(y)..y2 {
            self.pixels[r * self.width + x1..r * self.width + x2].fill(c);
        }
    }
    pub fn rounded(&mut self, [x, y, w, h]: [usize; 4], radius: usize, color: u32) {
        let (left, right) = (self.px(x), self.px(x + w));
        let (top, bottom) = (self.px(y), self.px(y + h));
        let r = self
            .px(radius)
            .min((right - left) / 2)
            .min((bottom - top) / 2) as f32;
        for row in top..bottom.min(self.pixels.len() / self.width) {
            let dy = (r - (row - top).min(bottom - row - 1) as f32 - 0.5).max(0.);
            let inset = r - (r * r - dy * dy).sqrt();
            let start = left + inset as usize;
            let end = right - inset as usize;
            let line = &mut self.pixels[row * self.width..(row + 1) * self.width];
            if start >= end.min(self.width) {
                continue;
            }
            let edge = (100. * (1. - inset.fract())).round() as u32;
            let first = mix(line[start], color, edge);
            let last = line.get(end - 1).map(|&c| mix(c, color, edge));
            line[start..end.min(self.width)].fill(color);
            line[start] = first;
            if let Some(last) = last {
                line[end - 1] = last;
            }
        }
    }
    pub fn field(&mut self, rect: [usize; 4]) {
        let [x, y, w, h] = rect;
        self.rounded(rect, 6, self.theme.edge);
        self.rounded([x + 1, y + 1, w - 2, h - 2], 5, self.theme.bg);
    }
    pub fn visible_query<'a>(&self, input: &'a str, width: usize) -> (&'a str, usize) {
        let font = self.font.as_scaled(16. * self.dpi);
        let mut pixels = 0.;
        let mut start = input.len();
        for (i, ch) in input.char_indices().rev() {
            let next = pixels + font.h_advance(font.glyph_id(ch));
            if next > self.px(width) as f32 {
                break;
            }
            pixels = next;
            start = i;
        }
        (&input[start..], (pixels / self.dpi).ceil() as usize)
    }

    pub fn label(&mut self, x: usize, y: usize, w: usize, s: &str, color: u32) {
        self.sized_label(16., x, y, w, s, color)
    }
    pub fn sized_label(&mut self, size: f32, x: usize, y: usize, w: usize, s: &str, color: u32) {
        // The clip is logical. The pixel buffer already bounds the entire label.
        let line = TextLine {
            size,
            baseline: self.font.as_scaled(size).ascent(),
        };
        self.clipped_label(line, [x, y + 4, w], s, color, 0..usize::MAX);
    }
    pub fn clipped_label(
        &mut self,
        line: TextLine,
        bounds: [usize; 3],
        s: &str,
        color: u32,
        clip: std::ops::Range<usize>,
    ) {
        let [x, _, w] = bounds;
        let font = self.font.as_scaled(line.size * self.dpi);
        let right = self.px(x + w) as f32;
        let mut end = self.px(x) as f32;
        let dots = font.h_advance(font.glyph_id('…'));
        let mut keep = 0;
        for (i, ch) in s.char_indices().filter(|(_, c)| !c.is_control()) {
            end += font.h_advance(font.glyph_id(ch));
            if end > right {
                let short = s[..keep].trim_end().chars().chain(['…']);
                return self.draw_label(line, bounds, short, color, clip, None);
            }
            if end + dots <= right {
                keep = i + ch.len_utf8();
            }
        }
        self.draw_label(line, bounds, s.chars(), color, clip, None);
    }
    pub fn draw_label(
        &mut self,
        line: TextLine,
        [x, y, w]: [usize; 3],
        chars: impl Iterator<Item = char>,
        color: u32,
        clip: std::ops::Range<usize>,
        offset: Option<f32>,
    ) {
        let clip = self.px(clip.start)..self.px(clip.end).min(self.pixels.len() / self.width);
        let font = self.font.as_scaled(line.size * self.dpi);
        // Apply the row offset after rasterization so scrolling preserves fractional glyph coverage.
        let top = self.px(y) as i32;
        let left = self.px(x);
        let mut pos = point(
            left as f32 - offset.unwrap_or_default() * self.dpi,
            line.baseline * self.dpi,
        );
        let right = self.px(x + w) as f32;
        for ch in chars.filter(|c| !c.is_control()) {
            let mut g = font.scaled_glyph(ch);
            g.position = pos;
            pos.x += font.h_advance(g.id);
            if pos.x <= left as f32 {
                continue;
            }
            if g.position.x >= right || (offset.is_none() && pos.x > right) {
                break;
            }
            if let Some(outline) = self.font.outline_glyph(g) {
                let min = outline.px_bounds().min;
                outline.draw(|dx, dy, a| {
                    let (x, y) = (
                        (min.x as i32 + dx as i32) as usize,
                        (top + min.y as i32 + dy as i32) as usize,
                    );
                    if x >= self.width || !clip.contains(&y) || !(left..right as usize).contains(&x)
                    {
                        return;
                    }
                    let p = &mut self.pixels[y * self.width + x];
                    let blend = |shift: u32| {
                        ((((*p >> shift) & 255) as f32 * (1. - a)
                            + ((color >> shift) & 255) as f32 * a)
                            .round() as u32)
                            << shift
                    };
                    *p = blend(16) | blend(8) | blend(0);
                });
            }
        }
    }
    pub fn section(&mut self, y: usize, name: &str) {
        self.rounded([9, y, 488, 22], 5, self.theme.bg);
        self.rounded([9, y + 4, 3, 14], 2, self.theme.highlight);
        self.label(18, y, 468, name, self.theme.accent);
    }
    pub fn button(&mut self, x: usize, y: usize, w: usize, label: &str) {
        self.action(x, y, w, label, false);
    }
    pub fn action(&mut self, x: usize, y: usize, w: usize, label: &str, primary: bool) {
        #[cfg(target_os = "macos")]
        if let Some(tree) = self.access.as_deref_mut() {
            tree.click(label, [x, y, w, 24]);
        }
        let t = self.theme;
        self.rounded([x, y, w, 24], 6, if primary { t.accent } else { t.button });
        let font = self.font.as_scaled(16. * self.dpi);
        let width = label
            .chars()
            .map(|c| font.h_advance(font.glyph_id(c)))
            .sum::<f32>()
            / self.dpi;
        let pad = (w.saturating_sub(width.round() as usize) / 2).max(4);
        self.label(x + pad, y + 1, w - pad - 3, label, t.button_text(primary));
    }
}

#[cfg(all(test, any(target_os = "macos", windows)))]
#[test]
fn system_font_previews() {
    let theme = crate::Canvas::preview().theme;
    let active = font().expect("No readable desktop font");
    for c in UI_CHARS.chars() {
        assert_ne!(active.glyph_id(c).0, 0, "Missing {c}");
        assert!(
            active
                .outline_glyph(active.as_scaled(16.).scaled_glyph(c))
                .is_some(),
            "Blank {c}"
        );
    }
    for path in system_fonts() {
        if !path.exists() {
            continue;
        }
        let face = load_font(&path).unwrap();
        let name = path.file_stem().unwrap().to_string_lossy();
        panel_preview(&format!("font-{name}"), theme, &face, 390, 100, |p| {
            p.pixels.fill(theme.bg);
            p.label(8, 0, 375, "YarixAmp • Music Library — 01:23", theme.ink);
            p.label(8, 24, 375, "Кино — Звезда по имени Солнце", theme.ink);
            p.label(
                8,
                48,
                375,
                "Ёжик, Щука, Йога • 0123456789 • 110%",
                theme.label,
            );
            p.button(8, 73, 102, "Reset effects");
            p.button(118, 73, 140, "Открыть…");
            p.button(266, 73, 112, "Settings…");
            for y in [0, 24, 48] {
                assert!(
                    p.pixels[p.px(y) * p.width..p.px(y + 24) * p.width]
                        .iter()
                        .any(|&v| v != theme.bg),
                    "{name} at {}",
                    p.dpi
                );
            }
        });
    }
}

#[test]
fn rounded_controls_clip_at_fractional_scales() {
    let Some(font) = font() else { return };
    let theme = crate::Canvas::preview().theme;
    panel_preview("rounded-controls", theme, &font, 40, 24, |p| {
        p.pixels.fill(theme.bg);
        p.rounded([4, 2, 20, 20], 10, theme.accent);
        assert_eq!(p.pixels[p.px(12) * p.width + p.px(14)], theme.accent);
        assert_eq!(p.pixels[p.px(2) * p.width + p.px(4)], theme.bg);
        p.rounded([32, 4, 20, 24], 5, theme.accent);
        assert_eq!(p.pixels[p.px(12) * p.width - 1], theme.accent);
        assert_eq!(p.pixels[p.px(12) * p.width], theme.bg);
    });
}

#[test]
fn long_labels_keep_whole_characters_and_an_ellipsis() {
    let Some(font) = font() else { return };
    let theme = crate::Canvas::preview().theme;
    panel_preview("narrow-label", theme, &font, 200, 26, |p| {
        let scaled = font.as_scaled(16. * p.dpi);
        let expected = "Рок…";
        let width = expected
            .chars()
            .map(|c| scaled.h_advance(scaled.glyph_id(c)))
            .sum::<f32>();
        let w = (width / p.dpi).ceil() as usize + 2;
        p.label(0, 0, w, "Рок — любимые песни", theme.ink);
        let actual = p.pixels.to_vec();
        p.pixels.fill(0);
        p.label(0, 0, 200, expected, theme.ink);
        assert!(p.pixels == actual, "dpi={}", p.dpi);
    });
}

#[cfg(test)]
pub fn panel_preview(
    name: &str,
    theme: Palette,
    font: &FontVec,
    w: usize,
    h: usize,
    mut draw: impl FnMut(&mut Paint),
) {
    for dpi in [
        0.5, 0.625, 0.75, 0.875, 0.9, 1., 1.1, 1.25, 1.5, 1.75, 1.8, 2., 2.2, 2.5, 3.,
    ] {
        let width = (w as f32 * dpi).round() as usize;
        let height = (h as f32 * dpi).round() as usize;
        let mut pixels = vec![0; width * height];
        draw(&mut Paint {
            theme,
            font,
            pixels: &mut pixels,
            width,
            dpi,
            #[cfg(target_os = "macos")]
            access: None,
        });
        if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
            let suffix = match dpi {
                0.5 => "-half".into(),
                1. => String::new(),
                2. => "-double".into(),
                _ => format!("-{dpi}"),
            };
            image::RgbImage::from_fn(width as u32, height as u32, |x, y| {
                let [_, r, g, b] = pixels[y as usize * width + x as usize].to_be_bytes();
                image::Rgb([r, g, b])
            })
            .save(std::path::Path::new(&dir).join(format!("{name}{suffix}.png")))
            .unwrap();
        }
    }
}
