use super::{Picture, catalog::Catalog};
use crate::{Canvas, controls::Paint};
use ab_glyph::{Font, ScaleFont};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    #[default]
    Picture,
    Button(i32),
    Resize,
    Seek,
    Audio(usize),
    Caption(usize),
    Dismiss,
}

#[derive(Default)]
pub struct Overlay {
    pub catalog: Catalog,
    pub audio: usize,
    pub subtitle: usize,
    pub menu: bool,
    pub scroll: usize,
    pub pressed: Hit,
    pub fraction: f64,
    pub time: f64,
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub w: usize,
    pub h: usize,
    pub full: bool,
}

impl Layout {
    pub fn fraction(self, x: usize) -> f64 {
        (x.saturating_sub(94) as f64 / (self.w - 118) as f64).min(1.)
    }

    fn menu(self, overlay: &Overlay) -> [usize; 4] {
        let n = overlay.catalog.choices.audio.len() + overlay.catalog.choices.subtitles.len() + 1;
        let rows = n.min((self.h - 60) / 24);
        let width = (self.w - 32).min(380);
        [(self.w - width) / 2, (self.h - rows * 24) / 2, width, rows]
    }

    pub fn hit(self, overlay: &Overlay, x: usize, y: usize) -> Hit {
        if overlay.menu {
            let [left, top, width, rows] = self.menu(overlay);
            if (left..left + width).contains(&x) && (top..top + 24 * rows).contains(&y) {
                let i = overlay.scroll + (y - top) / 24;
                let count = overlay.catalog.choices.audio.len();
                return if i < count {
                    Hit::Audio(i)
                } else {
                    Hit::Caption(i - count)
                };
            }
            return Hit::Dismiss;
        }
        if !self.full {
            if x >= self.w - 16 && y < 17 {
                return Hit::Button(5);
            }
            if x >= self.w - 18 && y >= self.h - 18 {
                return Hit::Resize;
            }
            if (self.h - 31..self.h - 7).contains(&y) {
                if (9..84).contains(&x) {
                    return Hit::Button(((x - 9) / 15) as i32);
                }
                if (90..self.w - 19).contains(&x) {
                    return Hit::Seek;
                }
            }
        }
        Hit::Picture
    }
}

impl Overlay {
    pub fn scroll_by(&mut self, layout: Layout, delta: isize) {
        let n = self.catalog.choices.audio.len() + self.catalog.choices.subtitles.len() + 1;
        self.scroll = self
            .scroll
            .saturating_add_signed(delta)
            .min(n - layout.menu(self)[3]);
    }

    pub fn draw(
        &self,
        p: &mut Paint,
        canvas: &Canvas,
        layout: Layout,
        frame: &Picture,
        active: bool,
    ) {
        let Layout { w, h, full } = layout;
        let height = p.pixels.len() / p.width;
        let rect = if full {
            [0, 0, p.width, height]
        } else {
            [
                p.px(11),
                p.px(20),
                p.px(w - 8) - p.px(11),
                p.px(h - 38) - p.px(20),
            ]
        };
        frame.paint(p.pixels, p.width, rect);
        let t = p.theme;
        if !full {
            let pressed = if let Hit::Button(i) = self.pressed {
                i
            } else {
                -1
            };
            if let Some((img, d, browser)) = canvas.movie_sheet() {
                yarixamp_core::video::frame(
                    w as u32,
                    h as u32,
                    active,
                    pressed,
                    |sx, sy, x, y, tw, th| {
                        let (x0, y0) = (p.px(x as usize), p.px(y as usize));
                        let (x1, y1) = (p.px((x + tw) as usize), p.px((y + th) as usize));
                        for row in y0..y1.min(height) {
                            let v = sy * d + ((row - y0) * (th * d) as usize / (y1 - y0)) as u32;
                            for col in x0..x1.min(p.width) {
                                let u =
                                    sx * d + ((col - x0) * (tw * d) as usize / (x1 - x0)) as u32;
                                let [r, g, b, _] = img.get_pixel(u, v).0;
                                p.pixels[row * p.width + col] = u32::from_be_bytes([0, r, g, b]);
                            }
                        }
                    },
                );
                if browser {
                    // MB.BMP often has a fixed browser title and navigation arrows.
                    let left = (w - 100) / 2;
                    p.rect(left, 1, 100, 18, t.face);
                    p.sized_label(14., left + 33, 0, 64, "Video", t.label);
                    for (i, label) in ["FS", "1x", "2x", "ML", "..."].iter().enumerate() {
                        let x = 9 + i * 15;
                        let down = pressed == i as i32;
                        p.rect(x, h - 29, 15, 18, t.edge);
                        p.rect(
                            x + 1,
                            h - 28,
                            14,
                            16,
                            if down { t.accent } else { t.button },
                        );
                        p.sized_label(8., x + 2, h - 28, 13, label, t.button_text(down));
                    }
                }
            }
            p.rect(90, h - 31, w - 109, 22, t.bg);
            let progress = ((w - 118) as f64 * self.fraction.clamp(0., 1.)).round() as usize;
            p.rect(94, h - 21, w - 118, 3, t.edge);
            p.rect(94, h - 21, progress, 3, t.accent);
            p.rect(92 + progress, h - 26, 5, 13, t.ink);
        }
        if let Some(text) = self.catalog.caption(self.subtitle, self.time) {
            let size = (w as f32 / 26.).clamp(18., 40.);
            let font = p.font.as_scaled(size);
            let mut lines = vec![];
            for line in text.lines().take(4) {
                let mut width = 0.;
                let mut start = 0;
                for (i, c) in line.char_indices() {
                    let advance = font.h_advance(font.glyph_id(c));
                    if width + advance > (w - 52) as f32 {
                        lines.push((&line[start..i], width as usize));
                        start = i;
                        width = 0.;
                        if lines.len() == 4 {
                            break;
                        }
                    }
                    width += advance;
                }
                if lines.len() >= 4 {
                    break;
                }
                lines.push((&line[start..], width as usize));
                if lines.len() == 4 {
                    break;
                }
            }
            let mut y = h - if full { 10 } else { 45 };
            for (line, width) in lines.into_iter().rev() {
                let step = size.ceil() as usize + 6;
                if y < step + 20 {
                    break;
                }
                y -= step;
                let x = (w - width) / 2;
                p.rect(x - 6, y, width + 12, step, 0);
                p.sized_label(size, x, y, width + 4, line, 0xffffff);
            }
        }
        if self.menu {
            let [x, y, width, rows] = layout.menu(self);
            let choices = &self.catalog.choices;
            let n = choices.audio.len() + choices.subtitles.len() + 1;
            let offset = self.scroll.min(n - rows);
            p.rect(x - 2, y - 2, width + 4, rows * 24 + 4, t.edge);
            for j in 0..rows {
                let i = offset + j;
                let (label, selected) = if let Some(track) = choices.audio.get(i) {
                    (format!("Audio  {}", track.label(i)), i == self.audio)
                } else {
                    let k = i - choices.audio.len();
                    let label = if k == 0 {
                        "Off".into()
                    } else {
                        choices.subtitles[k - 1].label(k - 1)
                    };
                    (format!("Subtitles  {label}"), k == self.subtitle)
                };
                let top = y + j * 24;
                p.rect(x, top, width, 24, if selected { t.selected } else { t.bg });
                p.label(
                    x + 8,
                    top,
                    width - 16,
                    &label,
                    if selected { t.selected_text } else { t.ink },
                );
            }
            if n > rows {
                p.rect(
                    x + width - 4,
                    y + offset * rows * 24 / n,
                    4,
                    (rows * rows * 24 / n).max(2),
                    t.accent,
                );
            }
        }
    }
}

#[test]
fn skinned_movie_controls() -> super::Result<()> {
    use crate::controls::{font, panel_preview};
    let canvas = Canvas::preview();
    let font = font().unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/open-dual.mp4");
    let mut input = super::Input::open(&path)?;
    let mut ui = Overlay {
        catalog: Catalog::read(&mut input, &path),
        subtitle: 1,
        time: 0.5,
        fraction: 0.25,
        ..Default::default()
    };
    ui.catalog.choices.audio = ["Russian", "English"]
        .into_iter()
        .enumerate()
        .map(|(id, title)| crate::tracks::Choice {
            id: id as u32,
            title: title.into(),
            name: String::new(),
            language: String::new(),
        })
        .collect();
    let picture = Picture {
        width: 160,
        height: 120,
        pixels: vec![0x13374f; 160 * 120],
    };
    let layout = Layout {
        w: 659,
        h: 418,
        full: false,
    };
    assert_eq!(layout.hit(&ui, 10, 398), Hit::Button(0));
    assert_eq!(layout.hit(&ui, 655, 7), Hit::Button(5));
    assert_eq!(layout.hit(&ui, 652, 412), Hit::Resize);
    assert_eq!(layout.hit(&ui, 200, 398), Hit::Seek);
    assert_eq!(layout.fraction(0), 0.);
    assert_eq!(layout.fraction(650), 1.);
    for (name, menu, full) in [
        ("movie", false, false),
        ("movie-tracks", true, false),
        ("movie-full", false, true),
    ] {
        let layout = Layout { full, ..layout };
        ui.menu = menu;
        ui.scroll_by(layout, 1);
        if menu {
            assert_eq!(layout.hit(&ui, 300, 190), Hit::Audio(1));
            assert_eq!(layout.hit(&ui, 300, 245), Hit::Caption(1));
            assert_eq!(layout.hit(&ui, 1, 1), Hit::Dismiss);
        }
        if full {
            assert_eq!(layout.hit(&ui, 10, 398), Hit::Picture)
        }
        panel_preview(name, canvas.theme, &font, layout.w, layout.h, |p| {
            ui.draw(p, &canvas, layout, &picture, true);
            assert!(p.pixels.iter().any(|&pixel| pixel != 0));
            if full {
                assert_eq!(p.pixels[0], 0)
            }
        });
    }
    Ok(())
}
