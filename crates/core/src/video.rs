//! Shared video timing and local SubRip subtitles.
use std::path::{Path, PathBuf};

pub fn subtitle_files(path: &Path) -> Vec<PathBuf> {
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        && let Ok(entries) = std::fs::read_dir(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )
    {
        let prefix = format!("{}.", stem.to_lowercase());
        let mut paths: Vec<_> = entries
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_lowercase();
                name.starts_with(&prefix)
                    && name.ends_with(".srt")
                    && e.file_type().is_ok_and(|t| t.is_file())
            })
            .map(|e| e.path())
            .take(32)
            .collect();
        paths.sort();
        paths
    } else {
        vec![]
    }
}

#[derive(Debug, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

fn time(s: &str) -> Option<f64> {
    let mut fields = s.trim().split([':', ',', '.']);
    let mut number = || fields.next()?.parse::<u32>().ok().map(f64::from);
    let (h, m, s, ms) = (number()?, number()?, number()?, number()?);
    (fields.next().is_none() && m < 60. && s < 60. && ms < 1000.)
        .then_some(h * 3600. + m * 60. + s + ms / 1000.)
}

pub fn subtitles(bytes: &[u8]) -> Vec<Cue> {
    if bytes.len() > 8 << 20 {
        return vec![];
    }
    let text = std::str::from_utf8(bytes)
        .map(std::borrow::Cow::Borrowed)
        .unwrap_or_else(|_| encoding_rs::WINDOWS_1251.decode(bytes).0);
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut cues = Vec::new();
    for block in text.split("\n\n") {
        let mut lines = block.lines();
        let Some((a, b)) = lines.find_map(|s| s.split_once("-->")) else {
            continue;
        };
        let (Some(start), Some(end)) = (time(a), time(b)) else {
            continue;
        };
        let body = lines.collect::<Vec<_>>().join("\n");
        let mut plain = String::new();
        let mut rest = body.as_str();
        while let Some(i) = rest.find(['<', '{']) {
            plain.push_str(&rest[..i]);
            rest = &rest[i..];
            let close = if rest.starts_with('<') {
                Some('>')
            } else if rest.starts_with("{\\") {
                Some('}')
            } else {
                None
            };
            if let Some(c) = close
                && let Some(j) = rest.find(c)
            {
                rest = &rest[j + 1..];
            } else if close.is_some() {
                break;
            } else {
                plain.push('{');
                rest = &rest[1..];
            }
        }
        plain.push_str(rest);
        if end > start && !plain.trim().is_empty() {
            cues.push(Cue {
                start,
                end,
                text: plain.trim().to_owned(),
            });
        }
    }
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    cues
}

pub fn seek(position: f64, target: f64, playing: bool) -> bool {
    target.is_finite()
        && target >= 0.
        && (!position.is_finite() || (position - target).abs() > if playing { 0.2 } else { 0.05 })
}

pub struct Size {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}
pub fn size(w: f64, h: f64, zoom: f64, x: f64, y: f64, max_w: f64, max_h: f64) -> Size {
    let scale = if w > 0. && h > 0. {
        zoom.min((max_w - x) / w).min((max_h - y) / h).max(0.)
    } else {
        zoom
    };
    Size {
        width: 275f64.max((w * scale).round() + x),
        height: 116f64.max((h * scale).round() + y),
        scale,
    }
}

#[test]
fn captions_and_clock() {
    let cues =
        subtitles(b"1\r\n00:00:01,000 --> 00:00:02.500\r\n<i>A</i>\r\n{\\an8}B\r\n\r\ninvalid");
    assert_eq!(
        cues,
        [Cue {
            start: 1.,
            end: 2.5,
            text: "A\nB".into()
        }]
    );
    assert!(!seek(1., 1.1, true));
    assert!(seek(1., 1.1, false));
    assert_eq!(size(1920., 1080., 1., 0., 0., 960., 700.).height, 540.);
}

type Tile = extern "C" fn(*mut std::ffi::c_void, u32, u32, u32, u32, u32, u32);

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_video_tiles(
    w: u32,
    h: u32,
    active: bool,
    pressed: i32,
    ctx: *mut std::ffi::c_void,
    draw: Tile,
) {
    frame(w, h, active, pressed, |sx, sy, x, y, width, height| {
        draw(ctx, sx, sy, x, y, width, height)
    });
}

pub fn frame(
    w: u32,
    h: u32,
    active: bool,
    pressed: i32,
    mut draw: impl FnMut(u32, u32, u32, u32, u32, u32),
) {
    if !(275..=32768).contains(&w) || !(116..=32768).contains(&h) {
        return;
    }
    let row = if active { 0 } else { 21 };
    let title = (w - 100) / 2;
    draw(0, row, 0, 0, 25, 20);
    draw(26, row, title, 0, 100, 20);
    draw(153, row, w - 25, 0, 25, 20);
    for (start, end) in [(25, title), (title + 100, w - 25)] {
        for x in (start..end).step_by(25) {
            draw(127, row, x, 0, 25.min(end - x), 20);
        }
    }
    let bottom = h - 38;
    for y in (20..bottom).step_by(29) {
        let height = 29.min(bottom - y);
        draw(127, 42, 0, y, 11, height);
        draw(139, 42, w - 8, y, 8, height);
    }
    draw(0, 42, 0, bottom, 125, 38);
    draw(0, 81, w - 125, bottom, 125, 38);
    for x in (125..w - 125).step_by(25) {
        draw(127, 81, x, bottom, 25.min(w - 125 - x), 38);
    }
    match pressed {
        0..=4 => {
            let offset = 15 * pressed as u32;
            draw(158 + offset, 42, 9 + offset, h - 29, 15, 18);
        }
        5 => draw(148, 42, w - 11, 3, 9, 9),
        _ => {}
    }
}

#[test]
fn movie_frame_covers_only_the_border() {
    for (w, h) in [(275, 116), (641, 359), (1920, 1080)] {
        let mut area = 0;
        frame(w, h, false, -1, |sx, sy, x, y, a, b| {
            assert!(sx + a <= 233 && sy + b <= 119 && x + a <= w && y + b <= h);
            assert!(x + a <= 11 || x >= w - 8 || y + b <= 20 || y >= h - 38);
            area += a * b;
        });
        assert_eq!(area, w * h - (w - 19) * (h - 58));
    }
    for button in [0, 4] {
        let mut last = None;
        frame(275, 232, true, button, |_, _, x, y, w, h| {
            last = Some((x, y, w, h))
        });
        assert_eq!(last, Some((9 + 15 * button as u32, 203, 15, 18)));
    }
}

#[cfg(movie_codecs)]
pub mod reader;
