//! Classic WSZ, 4x MSZ and modern WAL skins. Archive members never become filesystem paths.
mod files;
pub mod font;
pub mod rle;
pub mod sprites;
mod style;
mod wal;
use files::Kind;
pub use files::readme;
use image::{ImageReader, Limits, RgbaImage};
use serde::Serialize;
use std::{collections::BTreeMap, io::Cursor, path::Path};
pub use style::regions;

pub const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 32 * 1024 * 1024;
const SHEETS: &[&str] = &[
    "MAIN", "TITLEBAR", "CBUTTONS", "VOLUME", "BALANCE", "POSBAR", "PLAYPAUS", "NUMBERS",
    "NUMS_EX", "TEXT", "MONOSTER", "SHUFREP", "EQMAIN", "EQ_EX", "PLEDIT", "GEN", "GENEX", "MB",
    "VIDEO",
];

#[derive(Default, Serialize)]
pub struct Skin {
    pub scale: u32,
    pub colors: BTreeMap<String, u32>,
    pub font: Option<String>,
    pub palette: Vec<u32>,
    pub masks: style::Regions,
    #[serde(skip)]
    pub images: BTreeMap<String, RgbaImage>,
    #[serde(skip)]
    pub wal_layout: Option<wal::layout::Layout>,
    #[serde(skip)]
    pub modern_themes: Vec<wal::Theme>,
    #[serde(skip)]
    pub gamma_groups: BTreeMap<String, String>,
    #[serde(skip)]
    pub cursors: BTreeMap<String, Vec<u8>>,
}

pub fn bitmap(bytes: &[u8], remaining: u64) -> Option<RgbaImage> {
    decode_image(bytes, remaining, true)
}
fn decode_image(bytes: &[u8], remaining: u64, classic: bool) -> Option<RgbaImage> {
    let remaining = remaining.min(MAX_PIXELS);
    let mut image = if rle::compressed(bytes) {
        rle::decode(bytes, remaining)?
    } else {
        let mut reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_SIDE - 1);
        limits.max_image_height = Some(MAX_SIDE - 1);
        limits.max_alloc = Some(remaining * 4);
        reader.limits(limits);
        let decoded = reader.decode().ok()?;
        if u64::from(decoded.width()) * u64::from(decoded.height()) > remaining {
            return None;
        }
        decoded.into_rgba8()
    };
    if !classic {
        return Some(image);
    }
    for pixel in image.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        if (r >= 250 && g <= 5 && b >= 250)
            || (r <= 10 && (g.abs_diff(198) <= 10 || g >= 245) && b >= 245)
        {
            pixel.0 = [0; 4];
        } else if a != 255 {
            for c in &mut pixel.0[..3] {
                *c = ((u16::from(*c) * u16::from(a) + 127) / 255) as u8;
            }
        }
    }
    Some(image)
}

pub fn load(path: &Path) -> Option<Skin> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wal"))
    {
        if !path.is_file() {
            return None;
        }
        return wal::decode(files::assets(path, Kind::Modern)?);
    }
    let hd = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("msz"));
    decode(files::assets(path, Kind::Classic)?, hd)
}

pub fn load_wal(bytes: &[u8]) -> Option<Skin> {
    wal::decode(files::archive(
        Cursor::new(bytes),
        bytes.len() as u64,
        Kind::Modern,
    )?)
}
pub fn load_wsz(bytes: &[u8]) -> Option<Skin> {
    decode(
        files::archive(Cursor::new(bytes), bytes.len() as u64, Kind::Classic)?,
        false,
    )
}

fn decode(assets: BTreeMap<String, Vec<u8>>, hd: bool) -> Option<Skin> {
    let mut skin = Skin {
        scale: if hd { 4 } else { 1 },
        ..Default::default()
    };
    let mut remaining = MAX_PIXELS;
    if assets.is_empty() {
        return None;
    }
    for (name, bytes) in assets {
        let (stem, ext) = name.rsplit_once('.')?;
        match ext {
            "BMP" | "PNG" if !skin.images.contains_key(stem) => {
                if let Some(image) = bitmap(&bytes, remaining) {
                    if hd && (image.width() % 4 != 0 || image.height() % 4 != 0) {
                        return None;
                    }
                    remaining -= u64::from(image.width()) * u64::from(image.height());
                    skin.images.insert(stem.into(), image);
                }
            }
            "CUR" | "ANI" => {
                skin.cursors.entry(stem.into()).or_insert(bytes);
            }
            "TXT" => style::apply(&mut skin, stem, &crate::tags::decode(&bytes)),
            _ => {}
        }
    }
    if hd && skin.images.get("MAIN")?.dimensions() != (1100, 464) {
        return None;
    }
    Some(skin)
}
