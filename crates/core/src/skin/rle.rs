use image::{Rgba, RgbaImage};

pub fn compressed(data: &[u8]) -> bool {
    data.starts_with(b"BM") && matches!(data.get(30..34), Some([1 | 2, 0, 0, 0]))
}

/// RLE skips leave palette index zero. Runs never wrap without an explicit end of line.
pub fn decode(bytes: &[u8], remaining: u64) -> Option<RgbaImage> {
    let u32_at = |i| Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?));
    let offset = u32_at(10)? as usize;
    let header = u32_at(14)? as usize;
    let width = u32_at(18)?;
    let signed = u32_at(22)? as i32;
    let height = signed.unsigned_abs();
    let bits = u16::from_le_bytes(bytes.get(28..30)?.try_into().ok()?);
    if !compressed(bytes)
        || !matches!((bits, bytes[30]), (8, 1) | (4, 2))
        || header < 40
        || width == 0
        || height == 0
        || width.max(height) >= super::MAX_SIDE
        || u64::from(width) * u64::from(height) > remaining
    {
        return None;
    }
    let colors = match u32_at(46)? {
        0 => 1 << bits,
        n => n.min(256),
    } as usize;
    let start = 14usize.checked_add(header)?;
    let palette = bytes
        .get(..offset)?
        .get(start..start.checked_add(colors * 4)?)?;
    let color = |index: u8| {
        let i = usize::from(index) * 4;
        match palette.get(i..i + 4) {
            Some(c) => Rgba([c[2], c[1], c[0], 255]),
            None => Rgba([0, 0, 0, 255]),
        }
    };
    let mut data = bytes.get(offset..)?;
    let mut image = RgbaImage::from_pixel(width, height, color(0));
    let (mut x, mut row) = (0u32, 0u32);
    while row < height {
        let [n, v] = *data.first_chunk::<2>()?;
        data = &data[2..];
        match (n, v) {
            (0, 0) => {
                x = 0;
                row += 1;
            }
            (0, 1) => break,
            (0, 2) => {
                let [dx, dy] = *data.first_chunk::<2>()?;
                x = x.saturating_add(dx.into());
                row += u32::from(dy);
                data = &data[2..];
            }
            _ => {
                let count = u32::from(if n == 0 { v } else { n });
                let literal = if n == 0 {
                    let len = (count as usize * bits as usize).div_ceil(16) * 2;
                    data.split_off(..len)?
                } else {
                    &[]
                };
                let y = if signed < 0 { row } else { height - 1 - row };
                for i in 0..count.min(width.saturating_sub(x)) {
                    let byte = if n == 0 {
                        literal[i as usize * bits as usize / 8]
                    } else {
                        v
                    };
                    let index = if bits == 8 {
                        byte
                    } else if i % 2 == 0 {
                        byte >> 4
                    } else {
                        byte & 15
                    };
                    image.put_pixel(x + i, y, color(index));
                }
                x = x.saturating_add(count);
            }
        }
    }
    Some(image)
}
