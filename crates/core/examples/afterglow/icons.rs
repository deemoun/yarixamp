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

// The app badge pairs a vinyl record with a three-piece lightning Y.
fn mark(x: f32, y: f32, gap: f32) -> Option<u32> {
    let left = [(19., 29.), (37., 29.), (49., 44.), (40., 55.)];
    let right = [(63., 29.), (81., 29.), (59., 55.), (43., 55.)];
    let flash = [(41., 58.), (65., 58.), (34., 84.), (45., 65.), (36., 65.)];
    if inside(&left, x + gap, y) {
        return Some(mix(0xc2ffff, 0x00d9ff, (y - 29.) / 18.));
    }
    if inside(&right, x - gap, y) {
        return Some(mix(0xff95ca, 0xff1665, (y - 29.) / 22.));
    }
    if inside(&flash, x, y - gap) {
        return Some(mix(0xffee71, 0xff6816, (y - 58.) / 21.));
    }
    None
}

fn badge(x: f32, y: f32, edge: f32, style: u8) -> u32 {
    let (x, y) = if style == 0 {
        (x, y)
    } else {
        let accent = mix(CYAN, PINK, (x - 23.) / 54.);
        if style == 1 {
            for (i, h) in [4., 8., 5., 11., 7., 4., 9., 6., 3.]
                .into_iter()
                .enumerate()
            {
                if (x - 24. - 6.5 * i as f32).abs() < 2.2 && (y - 72.).abs() < h {
                    return accent;
                }
            }
        } else if (26.0..74.0).contains(&x)
            && !(31.0..36.0).contains(&x)
            && [64., 72., 80.].iter().any(|b| (y - b).abs() < 2.3)
        {
            return accent;
        }
        ((x - 50.) / 0.66 + 50., (y - 36.) / 0.66 + 50.)
    };
    if let Some(color) = mark(x, y, 0.) {
        return color;
    }
    let (u, v) = (x - 50., y - 50.);
    let radius = u.hypot(v);
    let tint = mix(CYAN, PINK, (x - 27.) / 46.);
    if radius < 35. {
        if radius > 34. {
            return mix(0x444769, tint, ((u + v) / 48.).abs());
        }
        let sheen = ((u - v) / (radius.max(1.) * 1.415)).powi(8);
        let grooves = 0.5 + 0.5 * (radius * 3.2).cos();
        return mix(
            0x080919,
            tint,
            0.04 * grooves + sheen * (0.13 + 0.13 * grooves),
        );
    }
    if edge < 1. {
        return mix(0xa2acd7, 0x32304d, y / 75.);
    }
    let base = mix(0x363960, 0x101024, y / 77.);
    mix(base, tint, 0.25 * (1. - (radius - 35.) / 10.))
}

fn paint(x: f32, y: f32, style: u8) -> u32 {
    if style == 5 {
        // Widen the gaps between the three strokes at 18 menu bar points.
        let v = y * 0.68 + 22.;
        let u = (x - 50.) * 0.70 + 50.;
        let color = mark(u, v, 2.);
        return if color.is_some() { 0xff000000 } else { 0 };
    }
    let edge = 40. - ((x - 50.).abs().powi(5) + (y - 50.).abs().powi(5)).powf(0.2);
    if edge < 0. {
        return 0;
    }
    if style <= 2 {
        return 0xff000000 | badge(x, y, edge, style);
    }
    let (u, v) = ((x - 50.) / 0.73 + 50., (y - 37.) / 0.73 + 50.);
    let left = inside(FORK, u, v);
    let right = inside(BOLT, u, v);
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
        let count = if style == 3 { 3 } else { 5 };
        let step = 50. / count as f32;
        for i in 0..count {
            let dx = x - (25. + (i as f32 + 0.5) * step);
            if dx.abs() + (y - 70.).abs() * 0.55 < step * 0.44 {
                bg = mix(CYAN, PINK, i as f32 / (count - 1) as f32);
            }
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

#[test]
fn document_marks_and_menu_template() {
    let audio = render(16, 1);
    let playlist = render(16, 2);
    assert_eq!(
        image::imageops::crop_imm(&audio, 0, 0, 16, 8).to_image(),
        image::imageops::crop_imm(&playlist, 0, 0, 16, 8).to_image()
    );
    assert_ne!(audio, playlist);
    let menu = render(36, 5);
    assert!(menu.pixels().all(|p| p.0[..3] == [0; 3]));
    assert!(menu.pixels().any(|p| p[3] == 255));
    assert_eq!(menu.get_pixel(0, 0)[3], 0);
}
