//! Local files only. Each picture is requested against the Session's source clock.
use re_mp4::Mp4;
use std::{
    error::Error,
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<u32>,
}

impl Picture {
    fn paint(&self, dst: &mut [u32], stride: usize, [left, top, w, h]: [usize; 4]) {
        let width = w.min(h * self.width / self.height).max(1);
        let height = h.min(w * self.height / self.width).max(1);
        dst.fill(0);
        for y in 0..height {
            let offset = (top + (h - height) / 2 + y) * stride + left + (w - width) / 2;
            let row = y * self.height / height * self.width;
            for (x, out) in dst[offset..offset + width].iter_mut().enumerate() {
                *out = self.pixels[row + x * self.width / width];
            }
        }
    }
}

mod catalog;
mod overlay;
#[cfg(not(target_os = "macos"))]
pub use catalog::Catalog;

struct Input {
    file: BufReader<File>,
    len: u64,
    mp4: Mp4,
}
impl Input {
    fn open(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut file = BufReader::new(file);
        let mp4 = Mp4::read(&mut file, len)?;
        Ok(Self { file, len, mp4 })
    }
}
#[cfg(not(target_os = "macos"))]
mod screen;
#[cfg(not(target_os = "macos"))]
pub use screen::Screen;
