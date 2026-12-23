use ab_glyph::{Font, FontVec, ScaleFont, point};
use std::path::PathBuf;
pub fn font() -> Option<FontVec> {
    #[cfg(target_os = "macos")]
    let paths = [
        "/System/Library/Fonts/Helvetica.ttc",
        "/System/Library/Fonts/HelveticaNeue.ttc",
    ]
    .map(PathBuf::from);
    #[cfg(windows)]
    let paths = ["segoeui.ttf", "arial.ttf"].map(|file| {
        PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
            .join("Fonts")
            .join(file)
    });
    #[cfg(target_os = "linux")]
    let paths = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ]
    .map(PathBuf::from);
    paths
        .iter()
        .find_map(|p| FontVec::try_from_vec(std::fs::read(p).ok()?).ok())
}

pub struct Paint<'a> {
    pub font: &'a FontVec,
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub dpi: f32,
    #[cfg(target_os = "macos")]
    pub access: Option<&'a mut crate::accessibility::Tree>,
}
pub const FACE: u32 = 0xd4d0c8;
pub const INK: u32 = 0x111111;
pub const WHITE: u32 = 0xffffff;
pub const BLUE: u32 = 0x0a246a;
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
    pub fn label(&mut self, x: usize, y: usize, w: usize, s: &str, color: u32) {
        self.sized_label(14., x, y, w, s, color)
    }
    pub fn sized_label(&mut self, size: f32, x: usize, y: usize, w: usize, s: &str, color: u32) {
        self.clipped_label(size, [x, y, w], s, color, 0..self.pixels.len() / self.width);
    }
    pub fn clipped_label(
        &mut self,
        size: f32,
        [x, y, w]: [usize; 3],
        s: &str,
        color: u32,
        clip: std::ops::Range<usize>,
    ) {
        let clip = self.px(clip.start)..self.px(clip.end).min(self.pixels.len() / self.width);
        let font = self.font.as_scaled(size * self.dpi);
        let mut pos = point(self.px(x) as f32, self.px(y + 4) as f32 + font.ascent());
        let right = self.px(x + w) as f32;
        for ch in s.chars().filter(|c| !c.is_control()) {
            let mut g = font.scaled_glyph(ch);
            g.position = pos;
            pos.x += font.h_advance(g.id);
            if pos.x > right {
                break;
            }
            if let Some(outline) = self.font.outline_glyph(g) {
                let min = outline.px_bounds().min;
                outline.draw(|dx, dy, a| {
                    let (x, y) = (
                        (min.x as i32 + dx as i32) as usize,
                        (min.y as i32 + dy as i32) as usize,
                    );
                    if x >= self.width || !clip.contains(&y) {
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
    pub fn button(&mut self, x: usize, y: usize, w: usize, label: &str) {
        #[cfg(target_os = "macos")]
        if let Some(tree) = self.access.as_deref_mut() {
            tree.click(label, [x, y, w, 24]);
        }
        self.rect(x, y, w, 24, 0x494949);
        self.rect(x, y, w - 1, 23, WHITE);
        self.rect(x + 1, y + 1, w - 2, 22, FACE);
        self.label(x + 7, y + 1, w - 10, label, INK);
    }
}
