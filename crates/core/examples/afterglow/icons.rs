//! Original split Y mark in a 100-unit design space.
use super::{CYAN, PINK, mix};
use image::{Rgba, RgbaImage};
use std::{path::Path, process::Command};

const FORK: &[(f32, f32)] = &[(16., 26.), (33., 26.), (49., 45.), (41., 55.)];
const BOLT: &[(f32, f32)] = &[
    (67., 26.),
    (85., 26.),
    (55., 58.),
    (65., 58.),
    (32., 85.),
    (43., 63.),
    (37., 63.),
];

fn inside(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut a = poly[poly.len() - 1];
    let mut result = false;
    for &b in poly {
        if (a.1 > y) != (b.1 > y) && x < a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1) {
            result = !result
        }
        a = b;
    }
    result
}

fn paint(x: f32, y: f32, style: u8) -> u32 {
    let (u, v) = match style {
        0 => (x, y),
        5 => (x * 0.72 + 14., y * 0.69 + 20.),
        _ => ((x - 50.) / 0.73 + 50., (y - 37.) / 0.73 + 50.),
    };
    let left = inside(FORK, u, v);
    let right = inside(BOLT, u, v);
    if style == 5 {
        return if left || right { 0xff000000 } else { 0 };
    }
    let edge = 40. - ((x - 50.).abs().powi(5) + (y - 50.).abs().powi(5)).powf(0.2);
    if edge < 0. {
        return 0;
    }
    let color = if left {
        mix(0xe1ffff, 0x00d4ff, (v - 26.) / 22.)
    } else if right {
        if v < 58. {
            mix(0xffa4cb, 0xff2679, (v - 26.) / 27.)
        } else {
            mix(0xff2679, 0xffb242, (v - 58.) / 29.)
        }
    } else {
        let glow = |a: f32, b: f32| (-((x - a).powi(2) + (y - b).powi(2)) / 360.).exp();
        let mut bg = mix(0x202044, 0x08091a, y / 65.);
        bg = mix(bg, 0x037ea6, glow(26., 32.) * 0.56);
        bg = mix(bg, 0xac165f, glow(75., 31.) * 0.58 + glow(45., 68.) * 0.39);
        if style == 0 {
            // Narrow rim and a pair of cut lines echo the player's title bars.
            if edge < 0.9 {
                bg = mix(0x8882bc, 0x292140, y / 70.)
            } else if edge < 2.2 {
                bg = mix(0x464575, 0x0d0c20, y / 70.)
            }
            if (27.0..38.0).contains(&v)
                && ((17.0..19.1).contains(&(u - (v - 26.) * 0.86))
                    || (81.9..84.0).contains(&(u + (v - 26.) * 0.92)))
            {
                bg = 0x131835
            }
            if (56.0..58.0).contains(&v) && (41.0..62.0).contains(&u) {
                bg = 0x1d1435
            }
        } else if style == 1 {
            for (i, h) in [3., 6., 9., 4., 7., 10., 5., 7., 3.]
                .into_iter()
                .enumerate()
            {
                if (x - 26. - 6. * i as f32).abs() < 1.9 && (y - 70.).abs() < h {
                    bg = mix(CYAN, 0x8eaaff, i as f32 / 8.)
                }
            }
        } else if style >= 3 {
            let count = if style == 3 { 3 } else { 5 };
            let step = 50. / count as f32;
            for i in 0..count {
                let dx = x - (25. + (i as f32 + 0.5) * step);
                if dx.abs() + (y - 70.).abs() * 0.55 < step * 0.44 {
                    bg = mix(CYAN, PINK, i as f32 / (count - 1) as f32);
                }
            }
        } else if (29.0..71.0).contains(&x)
            && !(34.0..39.0).contains(&x)
            && [63., 70., 77.].iter().any(|b| (y - b).abs() < 1.8)
        {
            bg = PINK
        }
        bg
    };
    0xff000000 | color
}

fn render(n: u32, style: u8) -> RgbaImage {
    let scale = if n >= 512 { 2 } else { 5 };
    let img = RgbaImage::from_fn(n * scale, n * scale, |x, y| {
        let pos = |i| (i as f32 + 0.5) * 100. / (n * scale) as f32;
        let [a, r, g, b] = paint(pos(x), pos(y), style).to_be_bytes();
        Rgba([r, g, b, a])
    });
    image::imageops::resize(&img, n, n, image::imageops::FilterType::Triangle)
}

pub fn generate(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let assets = root.join("assets/macos");
    render(36, 5).save(assets.join("YarixMenu.png"))?;
    for style in 0..=4 {
        let temp = tempfile::Builder::new().suffix(".iconset").tempdir()?;
        for size in [16, 32, 128, 256, 512] {
            for density in [1, 2] {
                let image = render(size * density, style);
                let name = format!("icon_{size}x{size}");
                if style == 0 {
                    image.save(
                        assets
                            .join("AppIcon.appiconset")
                            .join(format!("{name}@{density}x.png")),
                    )?;
                } else {
                    let suffix = if density == 2 { "@2x" } else { "" };
                    image.save(temp.path().join(format!("{name}{suffix}.png")))?;
                }
            }
        }
        if style != 0 {
            let dest = root.join(format!(
                "resources/DocumentIcons/Choices/yarix-icon-20{style}.icns"
            ));
            if !Command::new("/usr/bin/iconutil")
                .args(["-c", "icns"])
                .arg(temp.path())
                .arg("-o")
                .arg(dest)
                .status()?
                .success()
            {
                return Err("iconutil failed".into());
            }
        }
    }
    Ok(())
}
