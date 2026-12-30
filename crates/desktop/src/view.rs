pub(crate) mod context;
pub(crate) mod modern;
use crate::audio::State;
use ab_glyph::{Font as _, ScaleFont};
use std::collections::HashMap;
use yarixamp_core::{
    player::Status,
    skin::{
        Skin,
        font::{self, Font},
        sprites,
    },
};

pub const WIDTH: usize = 275;
pub const HEIGHT: usize = 116;
const MAX_PLAYLIST: usize = 4096;

pub fn playlist_extra(width: i32, height: i32) -> (usize, usize) {
    let extra =
        |size: i32, base: usize| size.clamp(base as i32, MAX_PLAYLIST as i32) as usize - base;
    (extra(width, WIDTH), extra(height, HEIGHT))
}

pub fn valid_playlist_extra((w, h): (usize, usize)) -> bool {
    w <= MAX_PLAYLIST - WIDTH && h <= MAX_PLAYLIST - HEIGHT
}

pub const BANDS: [usize; 11] = [21, 78, 96, 114, 132, 150, 168, 186, 204, 222, 240];
pub const BUTTONS: [(&str, usize, usize); 6] = [
    ("PREV", 16, 88),
    ("PLAY", 39, 88),
    ("PAUSE", 62, 88),
    ("STOP", 85, 88),
    ("NEXT", 108, 88),
    ("EJECT", 136, 89),
];

#[derive(Default, PartialEq, Copy, Clone, Debug)]
pub enum Panel {
    #[default]
    Main,
    Eq,
    Playlist,
}
pub const PANELS: [Panel; 3] = [Panel::Main, Panel::Eq, Panel::Playlist];
#[derive(Default, Copy, Clone, PartialEq)]
pub enum Menu {
    #[default]
    Main,
    Presets(usize),
    NamePreset,
    Rename(usize),
}
#[derive(Default)]
pub struct View {
    pub modern: bool,
    pub drawer_tab: usize,
    pub large_visual: bool,
    #[cfg(target_os = "macos")]
    pub access_focus: Option<(Panel, [usize; 4])>,
    pub display: crate::profile::DisplayOptions,
    pub video: crate::profile::VideoOptions,
    pub languages: crate::profile::Languages,
    pub editor: crate::editor::Editor,
    pub inactive: [bool; 3],
    pub visible: [bool; 3],
    pub shade: [bool; 3],
    pub extra: (usize, usize),
    pub scroll: crate::scroll::Scroll,
    pub stream_scroll: crate::scroll::Scroll,
    pub seek_preview: Option<f64>,
    pub pressed: Option<usize>,
    pub remaining: bool,
    pub pinned: bool,
    pub hover_clutter: bool,
    #[cfg(not(target_os = "macos"))]
    pub tip: Option<(Panel, i32, i32, &'static str)>,
    pub global_shortcuts: bool,
    pub menu: Option<Panel>,
    pub menu_kind: Menu,
    pub context: context::Context,
    pub bookmarks: Vec<yarixamp_core::bookmarks::Bookmark>,
    pub presets: std::sync::Arc<Vec<yarixamp_core::audio::presets::Preset>>,
    pub edit_name: String,
    pub restore_session: bool,
    pub resume_position: bool,
}
impl View {
    pub fn position(&self, s: &State) -> f64 {
        self.seek_preview
            .map_or(s.position, |fraction| fraction * s.duration)
    }

    fn seek_bounds(&self) -> (f64, f64, f64) {
        if self.modern {
            (6., 218., 36.)
        } else {
            (16., 219., 29.)
        }
    }
    pub fn seek_grab(&self, s: &State, x: f64) -> Option<f64> {
        if s.status == Status::Stopped || s.duration <= 0. {
            return None;
        }
        let (start, travel, thumb) = self.seek_bounds();
        let left = start + travel * (self.position(s) / s.duration).clamp(0., 1.);
        // Keep the point under the cursor when grabbing the thumb off-center.
        Some(if (left.floor()..left.floor() + thumb).contains(&x) {
            x - left
        } else {
            (thumb / 2.).floor()
        })
    }

    pub fn preview_seek(&mut self, x: f64, grab: f64) -> f64 {
        let (start, travel, _) = self.seek_bounds();
        let fraction = ((x - start - grab) / travel).clamp(0., 1.);
        self.seek_preview = Some(fraction);
        fraction
    }

    pub fn size(&self, p: Panel) -> (usize, usize) {
        if self.modern {
            let (w, h) = match p {
                Panel::Main => (354, 164 + self.visual_height()),
                Panel::Eq => (354, 116),
                Panel::Playlist => (
                    (354 + self.extra.0).min(MAX_PLAYLIST),
                    (280 + self.extra.1).min(MAX_PLAYLIST),
                ),
            };
            return (w, if self.shade[p as usize] { 25 } else { h });
        }
        let (dx, dy) = if p == Panel::Playlist {
            self.extra
        } else {
            (0, 0)
        };
        (
            WIDTH + dx,
            if self.shade[p as usize] {
                14
            } else {
                HEIGHT + dy
            },
        )
    }
    pub fn playlist_area(&self) -> std::ops::Range<usize> {
        let start = if self.modern { 41 } else { 22 };
        start..start + self.rows() * self.display.playlist_size
    }

    pub fn playlist_scroll(&mut self, s: &State) -> (&mut crate::scroll::Scroll, usize) {
        if s.station.is_some() {
            let max = s.streams.len().saturating_sub(self.rows());
            (&mut self.stream_scroll, max)
        } else {
            let max = self.max_scroll();
            (&mut self.scroll, max)
        }
    }
    pub fn max_scroll(&self) -> usize {
        self.editor.list.rows.len().saturating_sub(self.rows())
    }

    pub fn rows(&self) -> usize {
        let available = if self.modern {
            (280 + self.extra.1).min(MAX_PLAYLIST) - 41 - 26
        } else {
            HEIGHT + self.extra.1 - 38 - 22
        };
        available / self.display.playlist_size
    }
}

pub struct Canvas {
    pixels: Vec<u32>,
    modern_theme: usize,
    pub theme: crate::controls::Palette,
    base: Skin,
    custom: Option<Skin>,
    selected: Option<std::path::PathBuf>,
    sprites: HashMap<String, sprites::Sprite>,
    font: Font,
    stride: usize,
    density: usize,
}
impl Canvas {
    pub fn new(base: Skin) -> Self {
        Self {
            pixels: vec![],
            modern_theme: 0,
            theme: crate::controls::Palette::new(&base),
            base,
            custom: None,
            selected: None,
            sprites: sprites::catalog()
                .into_iter()
                .map(|s| (s.name.clone(), s))
                .collect(),
            font: font::bitmap_font(),
            stride: 0,
            density: 1,
        }
    }
    pub fn skin(&self) -> &Skin {
        self.custom.as_ref().unwrap_or(&self.base)
    }
    #[cfg(target_os = "macos")]
    pub fn movie_skin(&self) {
        unsafe extern "C" {
            fn movie_skin(bytes: *const u8, w: u32, h: u32, d: u32, fg: u32, bg: u32);
        }
        let colors = &self.skin().colors;
        let color = |key: &str, fallback: &str, default: u32| {
            colors
                .get(key)
                .or_else(|| colors.get(fallback))
                .copied()
                .unwrap_or(default)
        };
        if let Some((img, d, _)) = self.movie_sheet() {
            unsafe {
                movie_skin(
                    img.as_ptr(),
                    img.width(),
                    img.height(),
                    d,
                    color("MBFG", "NORMAL", 0x00ff00),
                    color("MBBG", "NORMALBG", 0),
                );
            }
        }
    }
    pub fn movie_sheet(&self) -> Option<(&image::RgbaImage, u32, bool)> {
        for skin in self.custom.iter().chain([&self.base]) {
            let d = skin.scale;
            for name in ["VIDEO", "MB"] {
                if let Some(img) = skin.images.get(name)
                    && d > 0
                    && img.width() >= 233 * d
                    && img.height() >= 119 * d
                {
                    return Some((img, d, name == "MB"));
                }
            }
        }
        None
    }
    pub fn selection(&self) -> Option<&std::path::Path> {
        self.selected.as_deref()
    }
    fn afterglow(&self) -> bool {
        self.custom.is_none()
    }
    pub fn valid_main(skin: &Skin) -> bool {
        skin.images.get("MAIN").is_some_and(|main| {
            skin.scale > 0
                && main.width() >= 275 * skin.scale
                && main.height() >= 116 * skin.scale - 1
        })
    }
    pub fn select(&mut self, path: Option<&std::path::Path>) -> bool {
        let Some(path) = path else {
            self.selected = None;
            self.custom = None;
            self.theme = crate::controls::Palette::new(&self.base);
            return true;
        };
        let Some(mut skin) = yarixamp_core::skin::load(path).filter(Self::valid_main) else {
            return false;
        };
        let Some(main) = skin.images.get_mut("MAIN") else {
            return false;
        };
        let (w, h) = (275 * skin.scale, 116 * skin.scale);
        // Classic sheets may contain extra artwork below the player or omit the last row.

        if main.height() == h - 1 {
            let mut padded = image::RgbaImage::new(w, h);
            image::imageops::replace(&mut padded, main, 0, 0);
            for x in 0..w {
                padded.put_pixel(x, h - 1, *main.get_pixel(x, h - 2));
            }
            *main = padded;
        }
        self.selected = Some(path.to_owned());
        self.theme = crate::controls::Palette::new(&skin);
        self.custom = Some(skin);
        true
    }
    pub fn scale(&self) -> usize {
        self.custom.as_ref().map_or(1, |s| s.scale as usize)
    }
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        let d = self.density;
        for row in y * d..(y + h) * d {
            let a = row * self.stride + x * d;
            self.pixels[a..a + w * d].fill(color);
        }
    }
    fn tile(&mut self, sheet: &str, src: (usize, usize), size: (usize, usize), at: (usize, usize)) {
        let d = self.density;
        let fits = |img: &image::RgbaImage, scale: usize| {
            img.width() as usize >= (src.0 + size.0) * scale
                && img.height() as usize >= (src.1 + size.1) * scale
        };
        // Some classic skins use NUMS_EX alone, or reuse VOLUME for balance.
        let custom = self.custom.as_ref().and_then(|s| {
            s.images.get(sheet).or_else(|| match sheet {
                "NUMBERS" => s.images.get("NUMS_EX"),
                "BALANCE" => s.images.get("VOLUME"),
                _ => None,
            })
        });
        let (img, scale) = if let Some(img) = custom.filter(|img| fits(img, d)) {
            (img, d)
        } else if custom.is_some()
            && (matches!(sheet, "VOLUME" | "BALANCE") && src.1 == 422
                || sheet == "EQMAIN" && src.1 == 294)
        {
            // Older sheets bake the handle or graph into the background.
            return;
        } else if let Some(img) = self.base.images.get(sheet).filter(|img| fits(img, 1)) {
            (img, 1)
        } else {
            return;
        };
        for y in 0..size.1 * d {
            let row = (at.1 * d + y) * self.stride + at.0 * d;
            let start =
                ((src.1 * scale + y * scale / d) * img.width() as usize + src.0 * scale) * 4;
            let source = img.as_raw()[start..start + size.0 * scale * 4]
                .as_chunks::<4>()
                .0;
            let dest = &mut self.pixels[row..row + size.0 * d];
            if scale == d {
                for (&[r, g, b, a], pixel) in source.iter().zip(dest) {
                    if a != 0 {
                        *pixel = u32::from_be_bytes([0, r, g, b]);
                    }
                }
            } else {
                for (&[r, g, b, a], run) in source.iter().zip(dest.chunks_exact_mut(d)) {
                    if a != 0 {
                        run.fill(u32::from_be_bytes([0, r, g, b]));
                    }
                }
            }
        }
    }
    fn sprite(&mut self, name: &str, x: usize, y: usize) {
        let s = &self.sprites[name];
        if s.sheet == "POSBAR"
            && let Some(img) = self.skin().images.get("POSBAR")
        {
            let h = img.height() as usize / self.density;
            if (1..10).contains(&h) {
                return self.tile(
                    "POSBAR",
                    (s.x as usize, 0),
                    (s.width as usize, h),
                    (x, y + (10 - h) / 2),
                );
            }
        }
        self.tile(
            s.sheet,
            (s.x as usize, s.y as usize),
            (s.width as usize, s.height as usize),
            (x, y),
        );
    }
    fn text(&mut self, msg: &str, x: usize, y: usize, max: usize, scroll: usize) {
        let (ink, paper) = if self.afterglow() {
            (0x4cfff2, 0x070c1d)
        } else {
            self.theme.display
        };
        let chars: Vec<_> = msg.chars().flat_map(char::to_uppercase).collect();
        let skip = if chars.len() > max {
            scroll % (chars.len() + 5)
        } else {
            0
        };
        for i in 0..max {
            let ch = chars
                .get(if skip == 0 {
                    i
                } else {
                    (i + skip) % (chars.len() + 5)
                })
                .copied()
                .unwrap_or(' ');
            let dx = x + i * 5;
            if let Some(rows) = self.font.tall.get(&ch).copied() {
                for (row, mask) in rows.iter().enumerate() {
                    for bit in 0..5 {
                        self.rect(
                            dx + bit,
                            y + row,
                            1,
                            1,
                            if mask & (16 >> bit) != 0 { ink } else { paper },
                        );
                    }
                }
            } else {
                let [row, col] = self.font.cells.get(&ch).copied().unwrap_or([2, 3]);
                self.tile(
                    "TEXT",
                    (col as usize * 5, row as usize * 6),
                    (5, 6),
                    (dx, y),
                );
            }
        }
    }
    fn label(&mut self, msg: &str, x: usize, y: usize, chars: usize, (paper, ink): (u32, u32)) {
        // A custom TEXT sheet may have a non-black background. Use the base glyph mask for PLEDIT colors.
        let custom = self.custom.take();
        self.text(msg, x, y, chars, 0);
        self.custom = custom;
        let background = 0x070c1d;
        let d = self.density;
        for line in y * d..(y + 6) * d {
            let from = line * self.stride + x * d;
            for px in &mut self.pixels[from..from + chars * 5 * d] {
                *px = if *px == background { paper } else { ink };
            }
        }
    }
    fn toggle(&mut self, name: &str, on: bool, x: usize, y: usize) {
        self.sprite(&format!("{name}_{}", if on { "ON" } else { "OFF" }), x, y);
    }
    pub fn dialog_title(&mut self, pressed: bool) -> (&[u32], usize) {
        self.density = self.scale();
        self.stride = WIDTH * self.density;
        self.pixels.resize(self.stride * 14 * self.density, 0);
        self.pixels.fill(0);
        self.sprite("TITLEBAR_SEL", 0, 0);
        self.sprite(if pressed { "CLOSE_P" } else { "CLOSE" }, 264, 3);
        (&self.pixels, self.stride)
    }

    pub fn draw(&mut self, s: &State, v: &View, p: Panel) -> &[u32] {
        self.draw_inner(s, v, p, None)
    }

    pub fn draw_stacked(
        &mut self,
        s: &State,
        v: &View,
        p: Panel,
        rows: &mut [u32],
        stride: usize,
        width: usize,
    ) {
        let height = rows.len() / stride;
        self.draw_scaled(s, v, p, &mut rows[..width * height], width);
        if width < stride {
            // Expand backwards so a wider playlist never forces the title through bitmap scaling.
            for y in (0..height).rev() {
                rows.copy_within(y * width..(y + 1) * width, y * stride);
                rows[y * stride + width..(y + 1) * stride].fill(self.theme.bg);
            }
        }
    }

    pub fn draw_scaled(&mut self, s: &State, v: &View, p: Panel, pixels: &mut [u32], width: usize) {
        let (w, h) = v.size(p);
        let stride = w * self.scale();
        let dpi = (pixels.len() / width) as f32 / h as f32;
        // Draw text at display resolution unless a menu or drag marker must cover it.
        let defer = match p {
            Panel::Playlist => {
                !matches!(v.editor.dialog, Some(crate::editor::Dialog::Jump(_)))
                    && v.editor.marker.is_none()
            }
            Panel::Main => {
                !v.shade[0] && crate::controls::music_font(v.display.title_face()).is_some()
            }
            Panel::Eq => false,
        } && (v.menu != Some(p) || v.menu_kind == Menu::Main)
            && width != stride
            && (width as f32 / w as f32 - dpi).abs() < 0.02;
        let mut labels = Vec::new();
        let src = self.draw_inner(s, v, p, defer.then_some(&mut labels));
        crate::windows::scale_pixels(src, stride, pixels, width);
        if defer && p == Panel::Main {
            Self::draw_title(s, v, self.theme, pixels, width, dpi);
        } else if !labels.is_empty()
            && let Some(font) = crate::controls::music_font(v.display.playlist_font)
        {
            let mut paint = crate::controls::Paint {
                theme: self.theme,
                #[cfg(target_os = "macos")]
                access: None,
                font,
                dpi,
                pixels,
                width,
            };
            let size = v.display.playlist_size;
            let line = crate::controls::TextLine::music(font, size, size);
            for label in labels {
                label.draw(&mut paint, w, line);
            }
        }
        #[cfg(not(target_os = "macos"))]
        if let Some((panel, x, y, text)) = v.tip
            && panel == p
            && v.display.tips
            && v.menu.is_none()
            && h >= 24
            && let Some(font) = crate::controls::music_font(0)
        {
            let mut paint = crate::controls::Paint {
                theme: self.theme,
                font,
                pixels,
                width,
                dpi,
            };
            let line = crate::controls::TextLine::music(font, 13, 18);
            let face = font.as_scaled(line.size);
            let len = (text
                .chars()
                .map(|c| face.h_advance(face.glyph_id(c)))
                .sum::<f32>()
                .ceil() as usize
                + 14)
                .min(w);
            let left = (x.max(0) as usize).min(w - len);
            let top = if y + 34 < h as i32 {
                (y + 12).max(0) as usize
            } else {
                (y - 24).max(0) as usize
            }
            .min(h - 20);
            paint.rect(left, top, len, 20, self.theme.accent);
            paint.rect(left + 1, top + 1, len - 2, 18, self.theme.bg);
            paint.clipped_label(
                line,
                [left + 7, top + 1, len - 12],
                text,
                self.theme.ink,
                top..top + 20,
            );
        }
    }

    fn draw_inner(
        &mut self,
        s: &State,
        v: &View,
        p: Panel,
        labels: Option<&mut Vec<playlist::RowLabel>>,
    ) -> &[u32] {
        let (w, h) = v.size(p);
        self.modern_theme = v.display.modern_theme;
        self.density = self.scale();
        self.stride = w * self.density;
        self.pixels.resize(self.stride * h * self.density, 0);
        self.pixels.fill(0);
        let position = if p == Panel::Main {
            v.position(s)
        } else {
            s.position
        };
        let position = position + s.window_start;
        let seconds = if v.remaining && (s.station.is_none() || s.podcast) {
            (s.duration - position).max(0.)
        } else {
            position
        } as usize;
        let scroll = if v.display.marquee && v.editor.opening.is_none() {
            (position * 4.) as usize
        } else {
            0
        };
        let clock = format!("{:02}:{:02}", seconds / 60, seconds % 60);
        if v.modern && v.shade[p as usize] {
            self.modern_shade(s, v, p, w);
        } else if h == 14 {
            match p {
                Panel::Main => {
                    self.sprite(
                        if v.display.dim && v.inactive[0] {
                            "MAIN_SHADE_BG"
                        } else {
                            "MAIN_SHADE_BG_SEL"
                        },
                        0,
                        0,
                    );
                    self.sprite("MAIN_SHADE_BTN_SEL", 254, 3);
                    self.sprite("CLOSE", 264, 3);
                    self.text(&clock, 129, 4, 5, 0);
                }
                Panel::Eq => {
                    self.sprite(
                        if v.display.dim && v.inactive[1] {
                            "EQ_SHADE_BG"
                        } else {
                            "EQ_SHADE_BG_SEL"
                        },
                        0,
                        0,
                    );
                    self.sprite("MAIN_SHADE_BTN_SEL", 254, 3);
                    self.sprite("EQ_SHADE_CLOSE", 264, 3);
                    self.sprite("EQ_SHADE_VOL_THUMB", 61 + (94. * s.volume) as usize, 4);
                    self.sprite(
                        "EQ_SHADE_BAL_THUMB",
                        164 + ((s.balance + 1.) * 19.5) as usize,
                        4,
                    );
                }
                Panel::Playlist => {
                    self.sprite("PL_SHADE_LEFT", 0, 0);
                    for x in (25..w - 50).step_by(25) {
                        self.sprite("PL_SHADE_MID", x, 0);
                    }
                    self.sprite(
                        if v.display.dim && v.inactive[2] {
                            "PL_SHADE_RIGHT"
                        } else {
                            "PL_SHADE_RIGHT_S"
                        },
                        w - 50,
                        0,
                    );
                    self.sprite("PL_EXPAND_P", w - 21, 3);
                    self.sprite("PL_CLOSE", w - 11, 3);
                    self.text(&s.title, 8, 4, (w - 60) / 5, scroll);
                }
            }
        } else {
            match p {
                Panel::Main if v.modern => self.modern_player(s, v, &clock, labels.is_some()),
                Panel::Eq if v.modern => self.modern_eq(s, v),
                Panel::Main => self.main_window(s, v, seconds, scroll, labels.is_some()),
                Panel::Eq => self.equalizer(s, v),
                Panel::Playlist => self.playlist(s, v, (w, h), &clock, labels),
            }
            if v.menu == Some(p) && v.popup_kind().is_none() {
                let t = self.theme;
                self.rect(62, 5, 151, 102, t.edge);
                self.rect(63, 6, 149, 100, t.face);
                if matches!(v.menu_kind, Menu::NamePreset | Menu::Rename(_)) {
                    let rename = matches!(v.menu_kind, Menu::Rename(_));
                    self.label(
                        if rename {
                            "RENAME BOOKMARK"
                        } else {
                            "SAVE EQ PRESET"
                        },
                        68,
                        8,
                        27,
                        (t.bg, t.accent),
                    );
                    self.label(
                        if rename { "TITLE" } else { "NAME OR GENRE" },
                        68,
                        26,
                        27,
                        (t.face, t.label),
                    );
                    let start = v.edit_name.chars().count().saturating_sub(25);
                    let text = v.edit_name.chars().skip(start).collect::<String>() + "_";
                    self.label(&text, 68, 35, 27, (t.selected, t.selected_text));
                    self.label("ENTER  SAVE", 68, 62, 27, (t.face, t.label));
                    self.label("ESC    CANCEL", 68, 80, 27, (t.face, t.label));
                    return &self.pixels;
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Some((panel, [x, y, width, height])) = v.access_focus
            && panel == p
            && v.menu.is_none()
            && x + width <= w
            && y + height <= h
        {
            let c = 0xffff00;
            self.rect(x, y, width, 1, c);
            self.rect(x, y + height - 1, width, 1, c);
            self.rect(x, y, 1, height, c);
            self.rect(x + width - 1, y, 1, height, c);
        }
        &self.pixels
    }
    fn title<'a>(s: &'a State, v: &'a View) -> &'a str {
        v.editor
            .opening
            .as_ref()
            .map(|(_, title)| title)
            .or(s.error.as_ref())
            .unwrap_or(&s.title)
    }

    fn draw_title(
        s: &State,
        v: &View,
        theme: crate::controls::Palette,
        pixels: &mut [u32],
        width: usize,
        dpi: f32,
    ) -> bool {
        let Some(font) = crate::controls::music_font(v.display.title_face()) else {
            return false;
        };
        let title = Self::title(s, v);
        let (bounds, clip, color) = if v.modern {
            let y = 83 + v.visual_height();
            ([14, y, 295], y..y + 18, 0xe1edff)
        } else {
            ([112, 23, 150], 23..37, theme.display.0)
        };
        let span = bounds[2] as f32;
        let line = crate::controls::TextLine::music(font, v.display.font_size as usize, clip.len());
        let scaled = font.as_scaled(line.size);
        let chars = title.chars().filter(|c| !c.is_control());
        let measure = |c| scaled.h_advance(scaled.glyph_id(c));
        let length = chars.clone().map(measure).sum::<f32>();
        let gap = "     ";
        let offset = if v.display.marquee && v.editor.opening.is_none() && length > span {
            (v.position(s).max(0.) * 20.) as f32 % (length + gap.chars().map(measure).sum::<f32>())
        } else {
            0.
        };
        let mut paint = crate::controls::Paint {
            theme,
            #[cfg(target_os = "macos")]
            access: None,
            font,
            pixels,
            width,
            dpi,
        };
        if length > span && !v.display.marquee {
            paint.clipped_label(line, bounds, title, color, clip);
            return true;
        }
        let repeat = (offset > 0.).then(|| chars.clone()).into_iter().flatten();
        paint.draw_label(
            line,
            bounds,
            chars.chain(gap.chars()).chain(repeat),
            color,
            clip,
            Some(offset - (span - length).max(0.) / 2.),
        );
        true
    }

    fn main_window(
        &mut self,
        s: &State,
        v: &View,
        seconds: usize,
        scroll: usize,
        defer_title: bool,
    ) {
        self.sprite("MAIN_BG", 0, 0);
        self.sprite(
            if v.display.dim && v.inactive[0] {
                "TITLEBAR"
            } else {
                "TITLEBAR_SEL"
            },
            0,
            0,
        );
        if v.display.clutter || v.hover_clutter {
            self.sprite("CLUTTER_BG", 10, 22);
        }
        for (name, x) in [
            ("OPTIONS", 6),
            ("MINIMIZE", 244),
            ("SHADE", 254),
            ("CLOSE", 264),
        ] {
            self.sprite(name, x, 3);
        }
        for (i, (key, x, y)) in BUTTONS.iter().enumerate() {
            if v.pressed == Some(i) {
                self.sprite(&format!("{key}_P"), *x, *y)
            } else {
                self.sprite(key, *x, *y)
            }
        }
        self.toggle("SHUF", s.shuffle, 164, 89);
        self.toggle("REP", s.repeat, 210, 89);
        if s.repeat_one {
            self.label("1", 239, 93, 1, (0x163a82, 0xffffff));
        }
        self.toggle("EQ", v.visible[1], 219, 58);
        self.toggle("PL", v.visible[2], 242, 58);
        self.sprite(
            &format!("VOL_BG_{}", (s.volume * 27.).round() as usize),
            107,
            57,
        );
        self.sprite("VOL_THUMB", 107 + (s.volume * 54.).round() as usize, 58);
        self.sprite(
            &format!("BAL_BG_{}", (s.balance.abs() * 27.).round() as usize),
            177,
            57,
        );
        self.sprite(
            "BAL_THUMB",
            177 + ((s.balance + 1.) * 12.).round() as usize,
            58,
        );
        self.sprite("POS_BG", 16, 72);
        if s.duration > 0. {
            self.sprite(
                if v.seek_preview.is_some() {
                    "POS_THUMB_P"
                } else {
                    "POS_THUMB"
                },
                16 + ((v.position(s) / s.duration).clamp(0., 1.) * 219.) as usize,
                72,
            );
        }
        self.sprite(
            match s.status {
                Status::Playing => "IND_PLAY",
                Status::Paused => "IND_PAUSE",
                Status::Stopped => "IND_STOP",
            },
            26,
            28,
        );
        if v.remaining && (s.station.is_none() || s.podcast) {
            self.tile("NUMBERS", (20, 6), (5, 1), (40, 32));
        }
        for (x, n) in [
            (48, seconds / 600),
            (60, seconds / 60),
            (78, seconds % 60 / 10),
            (90, seconds),
        ] {
            if x != 48 || n > 0 || v.display.zero {
                self.sprite(&format!("DIGIT_{}", n % 10), x, 26);
            }
        }
        if !defer_title
            && !Self::draw_title(
                s,
                v,
                self.theme,
                &mut self.pixels,
                self.stride,
                self.density as f32,
            )
        {
            let title = Self::title(s, v);
            let cells = title.chars().flat_map(char::to_uppercase).take(30).count();
            self.text(title, 112 + (30 - cells) * 5 / 2, 27, cells, scroll);
        }
        if s.bitrate > 0 {
            self.text(&format!("{:3}", s.bitrate.min(999)), 111, 43, 3, 0);
        }
        if s.rate > 0 {
            self.text(&format!("{:2}", s.rate), 156, 43, 2, 0);
        }
        self.toggle("MONO", s.channels == 1, 212, 41);
        self.toggle("STEREO", s.channels >= 2, 239, 41);
        if s.status != Status::Stopped {
            self.visualizer(s, v.display.peaks);
        }
    }
    fn visualizer(&mut self, s: &State, peaks: bool) {
        use crate::audio::Visual;
        if s.sound.visual == Visual::Off {
            return;
        }
        let palette: &[u32; 24] = self.skin().palette.as_slice().try_into().unwrap_or(&[
            0, 0x181818, 0xff3030, 0xff4810, 0xff6900, 0xff9800, 0xffb000, 0xffda00, 0xfff000,
            0xdafa00, 0xc0ff00, 0x90ff00, 0x70ff00, 0x60ff00, 0x40ff00, 0x30ff00, 0x20ef00,
            0x10d000, 0xffffff, 0xb0ff80, 0x38ff48, 0x20d040, 0x10a020, 0xdcdcdc,
        ]);
        let colors = *palette;
        self.rect(24, 43, 76, 16, colors[0]);
        for y in (44..59).step_by(2) {
            for x in (24..100).step_by(2) {
                self.rect(x, y, 1, 1, colors[1]);
            }
        }
        if s.sound.visual == Visual::Waveform {
            for (x, value) in s.wave.iter().enumerate() {
                let y = (7. - value.clamp(-1., 1.) * 7.).round() as usize;
                self.rect(24 + x, 43 + y, 1, 1, colors[18 + y / 3]);
            }
        } else {
            for (i, level) in s.bars.iter().enumerate() {
                let x = 24 + i * 4;
                for y in 0..(level * 16.).round() as usize {
                    self.rect(x, 58 - y, 3, 1, colors[17 - y]);
                }
                let peak = (s.peaks[i] * 16.).round() as usize;
                if peaks && peak > 0 {
                    self.rect(x, 59 - peak, 3, 1, colors[23]);
                }
            }
        }
    }
    fn equalizer(&mut self, s: &State, v: &View) {
        self.sprite("EQ_BG", 0, 0);
        self.sprite(
            if v.display.dim && v.inactive[1] {
                "EQ_TITLE"
            } else {
                "EQ_TITLE_SEL"
            },
            0,
            0,
        );
        self.toggle("EQ_ON", s.eq, 14, 18);
        self.toggle("EQ_AUTO", s.auto_eq, 40, 18);
        self.sprite("EQ_CLOSE", 264, 3);
        self.sprite("SHADE", 254, 3);
        self.sprite("EQ_GRAPH_BG", 86, 17);
        self.sprite("EQ_PRESETS", 217, 18);
        for (i, x) in BANDS.iter().enumerate() {
            let t = (12. - s.gains[i]) / 24.;
            self.sprite(
                &format!("EQ_SLIDER_BG_{}", (t * 27.).round() as usize),
                *x,
                38,
            );
            self.sprite("EQ_SLID_THUMB", x + 1, 38 + (t * 52.).round() as usize);
        }

        for x in 0..113 {
            let t = x as f32 * 9. / 112.;
            let i = t as usize + 1;
            let gain = s.gains[i] + t.fract() * (s.gains[(i + 1).min(10)] - s.gains[i]);
            let row = (9 - (gain * 0.7) as i32).clamp(0, 18) as usize;
            self.rect(86 + x, 17 + row, 1, 1, self.theme.trace[row]);
        }
    }
}
mod playlist;

#[cfg(test)]
mod tests;
