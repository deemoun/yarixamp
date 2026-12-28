//! Decode CUR and RIFF ACON data in memory. Some skins name animations .cur.
use crate::{App, Panel};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use winit::{
    event_loop::{ActiveEventLoop, ControlFlow},
    window::{CursorIcon, CustomCursor, CustomCursorSource},
};

fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}
fn frame(data: &[u8]) -> Option<CustomCursorSource> {
    if data.get(..4)? != [0, 0, 2, 0] || data.len() < 22 || data.len() > 1 << 20 {
        return None;
    }
    let count = u16::from_le_bytes([data[4], data[5]]) as usize;
    if count == 0 || count > 32 || data.len() < 6 + 16 * count {
        return None;
    }
    let entry = data[6..]
        .as_chunks::<16>()
        .0
        .iter()
        .take(count)
        .filter(|e| e[0] > 0 && e[1] > 0 && e[0] <= 128 && e[1] <= 128)
        .min_by_key(|e| e[0].abs_diff(32))?;
    let (w, h) = (entry[0] as u16, entry[1] as u16);
    let x = u16::from_le_bytes([entry[4], entry[5]]);
    let y = u16::from_le_bytes([entry[6], entry[7]]);
    let start = word(entry, 12)? as usize;
    let size = word(entry, 8)? as usize;
    let payload = data.get(start..start.checked_add(size)?)?;
    // Present exactly one entry so the decoder and the hotspot refer to the same image.
    let mut ico = vec![0, 0, 1, 0, 1, 0];
    ico.extend(entry);
    ico[18..22].copy_from_slice(&22u32.to_le_bytes());
    ico.extend(payload);
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(ico), image::ImageFormat::Ico);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(128);
    limits.max_image_height = Some(128);
    limits.max_alloc = Some(2 << 20);
    reader.limits(limits);
    let rgba = reader.decode().ok()?.into_rgba8();
    if rgba.dimensions() != (w.into(), h.into()) {
        return None;
    }
    CustomCursor::from_rgba(rgba.into_raw(), w, h, x, y).ok()
}
fn chunks(mut data: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let id = data.get(..4)?;
        let size = word(data, 4)? as usize;
        let end = 8usize.checked_add(size)?;
        let payload = data.get(8..end)?;
        data = data.get(end.checked_add(size % 2)?..).unwrap_or_default();
        Some((id, payload))
    })
    .take(512)
}
struct Animation<T> {
    images: Vec<T>,
    steps: Vec<(usize, Duration)>,
}
fn decode(bytes: &[u8]) -> Option<Animation<CustomCursorSource>> {
    if !bytes.starts_with(b"RIFF") {
        return Some(Animation {
            images: vec![frame(bytes)?],
            steps: vec![(0, Duration::ZERO)],
        });
    }
    if bytes.get(8..12)? != b"ACON" || bytes.len() > 4 << 20 {
        return None;
    }
    // Some Winamp cursors count the RIFF header in the declared length.
    let declared = word(bytes, 4)? as usize;
    let end = if declared == bytes.len() {
        declared
    } else {
        declared.checked_add(8)?
    };
    let (mut header, mut seq, mut rate, mut frames) = (&[][..], &[][..], &[][..], &[][..]);
    for (tag, body) in chunks(bytes.get(12..end)?) {
        match tag {
            b"anih" => header = body,
            b"seq " => seq = body,
            b"rate" => rate = body,
            b"LIST" if body.starts_with(b"fram") => frames = &body[4..],
            _ => {}
        }
    }
    let count = word(header, 4)? as usize;
    let steps = word(header, 8)? as usize;
    if !(1..=64).contains(&count) || !(1..=256).contains(&steps) {
        return None;
    }
    let mut images = vec![];
    for (tag, data) in chunks(frames) {
        if tag == b"icon" && images.len() < count {
            images.push(frame(data)?);
        }
    }
    if images.len() != count {
        return None;
    }
    let mut order = Vec::new();
    for i in 0..steps {
        let j = word(seq, i * 4).map_or(i % count, |n| n as usize);
        if j >= count {
            return None;
        }
        let ticks = word(rate, i * 4)
            .unwrap_or(word(header, 28)?)
            .clamp(1, 3600);
        order.push((j, Duration::from_secs_f64(ticks as f64 / 60.)));
    }
    Some(Animation {
        images,
        steps: order,
    })
}
fn role(panel: Panel, (x, y): (i32, i32), (w, h): (usize, usize)) -> (&'static str, CursorIcon) {
    use CursorIcon::*;
    let right = w as i32 - x;
    match panel {
        Panel::Main => match (x, y) {
            (264.., 0..14) => (if h == 14 { "WSCLOSE" } else { "CLOSE" }, Pointer),
            (244..254, 0..14) => (if h == 14 { "WSMIN" } else { "MIN" }, Pointer),
            (254.., 0..14) => (if h == 14 { "WSWINBUT" } else { "WINBUT" }, Pointer),
            (4..16, 0..14) => ("MAINMENU", Pointer),
            (167..227, 0..14) if h == 14 => ("WSNORMAL", Pointer),
            (_, 0..14) => ("TITLEBAR", Move),
            (107..215, 57..70) => ("VOLBAL", EwResize),
            (16..264, 72..82) => ("POSBAR", EwResize),
            (110..268, 23..37) => ("SONGNAME", Default),
            _ => ("NORMAL", Default),
        },
        Panel::Eq => match (x, y) {
            (264.., 0..14) => ("EQCLOSE", Pointer),
            (61..206, 4..11) if h == 14 => ("VOLBAL", EwResize),
            (_, 0..14) => ("EQTITLE", Move),
            (_, 38..101)
                if crate::view::BANDS
                    .iter()
                    .any(|&a| (a..a + 14).contains(&(x as usize))) =>
            {
                ("EQSLID", NsResize)
            }
            _ => ("EQNORMAL", Default),
        },
        Panel::Playlist => match (right, y) {
            (1..12, 0..14) => ("PCLOSE", Pointer),
            (12..22, 0..14) => ("PWINBUT", Pointer),
            (_, 0..14) => ("PTBAR", Move),
            (1..15, _) if y >= h as i32 - 14 => ("PSIZE", SeResize),
            (1..20, _) => ("PVSCROLL", NsResize),
            _ => ("PNORMAL", Default),
        },
    }
}
#[derive(Default)]
pub struct Cursors {
    cache: HashMap<&'static str, Option<Animation<CustomCursor>>>,
    current: Option<(Panel, &'static str)>,
    step: usize,
    next: Option<Instant>,
    #[cfg(not(target_os = "macos"))]
    pending_tip: Option<(Panel, &'static str, Instant)>,
}
impl App {
    pub fn update_cursor(&mut self, el: &ActiveEventLoop, p: Panel) {
        if !self.view.display.cursors || self.canvas.skin().cursors.is_empty() {
            return;
        }
        let pt = self.point(p);
        let d = self.displays[self.display_index(p)].as_ref().unwrap();
        let (name, icon) = if self.view.menu == Some(p) || !d.mask.contains(pt) {
            ("", CursorIcon::Default)
        } else {
            role(p, pt, self.view.size(p))
        };
        let c = &mut self.cursors;
        if c.current == Some((p, name)) {
            return;
        }
        c.current = Some((p, name));
        c.next = None;
        c.step = 0;
        let skin = self.canvas.skin();
        let anim = c.cache.entry(name).or_insert_with(|| {
            let fallback = name.strip_prefix("WS").unwrap_or(name);
            let bytes = skin
                .cursors
                .get(name)
                .or_else(|| skin.cursors.get(fallback))?;
            let anim = decode(bytes)?;
            Some(Animation {
                images: anim
                    .images
                    .into_iter()
                    .map(|f| el.create_custom_cursor(f))
                    .collect(),
                steps: anim.steps,
            })
        });
        if let Some(anim) = anim {
            let (idx, time) = anim.steps[0];
            d.window.set_cursor(anim.images[idx].clone());
            if anim.steps.len() > 1 {
                c.next = Some(Instant::now() + time);
            }
        } else {
            d.window.set_cursor(icon);
        }
    }
    pub fn animate_cursor(&mut self, el: &ActiveEventLoop) {
        let c = &mut self.cursors;
        if let Some((p, name)) = c.current
            && let Some(next) = c.next
            && Instant::now() >= next
            && let Some(Some(anim)) = c.cache.get(name)
            && let Some(d) = &self.displays[if self.stacked { 0 } else { p as usize }]
        {
            c.step = (c.step + 1) % anim.steps.len();
            let (idx, time) = anim.steps[c.step];
            d.window.set_cursor(anim.images[idx].clone());
            c.next = Some(Instant::now() + time);
        }
        el.set_control_flow(c.next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        #[cfg(not(target_os = "macos"))]
        if let Some((p, text, when)) = c.pending_tip {
            if Instant::now() >= when {
                c.pending_tip = None;
                if self.displays[self.display_index(p)].is_some()
                    && self.view.menu.is_none()
                    && self.drag.is_none()
                    && self.view.display.tips
                {
                    let (x, y) = self.point(p);
                    self.view.tip = Some((p, x, y, text));
                    self.win(p).request_redraw();
                }
            } else if c.next.is_none_or(|n| n > when) {
                el.set_control_flow(ControlFlow::WaitUntil(when));
            }
        }
    }
}
impl Cursors {
    pub fn leave(&mut self, p: Panel) {
        if self.current.is_some_and(|(panel, _)| panel == p) {
            self.current = None;
            self.next = None;
        }
    }
}
#[test]
fn malformed_and_roles() {
    for bad in [b"RIFF".as_slice(), b"RIFF\xff\xff\xff\xffACON", &[0; 24]] {
        assert!(decode(bad).is_none());
    }
    assert_eq!(role(Panel::Playlist, (315, 140), (325, 145)).0, "PSIZE");
    assert_eq!(role(Panel::Main, (40, 76), (275, 116)).0, "POSBAR");
}

#[test]
fn skin_archives() {
    use crate::view::{Canvas, PANELS, View};
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/Afterglow.wsz");
    let mut canvas = Canvas::new(yarixamp_core::skin::load(&root).unwrap());
    assert!(
        canvas.skin().cursors.is_empty(),
        "Afterglow uses the system arrow"
    );
    let mut files = vec![root];
    let output = std::env::var_os("YARIXAMP_SNAPSHOT_DIR").map(std::path::PathBuf::from);
    let dir = std::env::var_os("YARIXAMP_SKIN_TEST_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &dir {
        files.extend(
            std::fs::read_dir(dir)
                .unwrap()
                .map(|f| f.unwrap().path())
                .filter(|p| crate::is_skin(p)),
        );
        assert!(files.len() > 1);
    }
    for file in files {
        assert!(canvas.select(Some(&file)), "{}", file.display());
        canvas.theme.check_contrast();
        let skin = canvas.skin();
        let mut animated = 0;
        for (name, data) in &skin.cursors {
            let animation = decode(data).unwrap_or_else(|| panic!("{}: {name}", file.display()));
            animated += usize::from(animation.steps.len() > 1);
        }
        eprintln!(
            "{:?} masks={} cursors={} animated={animated}",
            file.file_name().unwrap(),
            skin.masks.len(),
            skin.cursors.len()
        );
        for p in PANELS {
            for shade in [false, true] {
                let view = View {
                    shade: [shade; 3],
                    ..Default::default()
                };
                let shape = crate::shape::Shape::new(canvas.skin(), p, shade);
                let (w, h) = view.size(p);
                let d = canvas.scale();
                let pixels = canvas.draw(&Default::default(), &view, p);
                assert_eq!(pixels.len(), w * h * d * d);
                assert!(pixels.iter().any(|&c| c != 0));
                if let Some(dir) = &output
                    && !shade
                {
                    let image = image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
                        let [_, r, g, b] =
                            pixels[(y as usize * w * d + x as usize) * d].to_be_bytes();
                        image::Rgba([
                            r,
                            g,
                            b,
                            if shape.contains((x as i32, y as i32)) {
                                255
                            } else {
                                0
                            },
                        ])
                    });
                    image
                        .save(dir.join(format!(
                            "{}-{p:?}.png",
                            file.file_stem().unwrap().to_string_lossy()
                        )))
                        .unwrap();
                }
            }
        }
    }
}

#[test]
fn animated_cursor_sequence_and_timing() {
    fn chunk(tag: &[u8; 4], bytes: &[u8]) -> Vec<u8> {
        let mut out = tag.to_vec();
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
        if !bytes.len().is_multiple_of(2) {
            out.push(0)
        }
        out
    }
    let mut cursor = vec![
        0, 0, 2, 0, 1, 0, 16, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 22, 0, 0, 0,
    ];
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(16, 16)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    cursor[14..18].copy_from_slice(&(png.position() as u32).to_le_bytes());
    cursor.extend(png.into_inner());
    let icon = chunk(b"icon", &cursor);
    let mut body = b"ACON".to_vec();
    let header = [36u32, 2, 2, 0, 0, 0, 0, 6, 3]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
    body.extend(chunk(b"anih", &header));
    body.extend(chunk(b"seq ", &[1, 0, 0, 0, 0, 0, 0, 0]));
    body.extend(chunk(b"rate", &[3, 0, 0, 0, 6, 0, 0, 0]));
    body.extend(chunk(b"LIST", &[b"fram".as_slice(), &icon, &icon].concat()));
    let mut data = chunk(b"RIFF", &body);
    for len in [data.len() - 8, data.len()] {
        data[4..8].copy_from_slice(&(len as u32).to_le_bytes());
        assert_eq!(
            decode(&data).unwrap().steps,
            [
                (1, Duration::from_millis(50)),
                (0, Duration::from_millis(100))
            ]
        );
    }
    assert!(decode(&data[..data.len() - 1]).is_none());
}

fn tooltip(
    p: Panel,
    (x, y): (i32, i32),
    (w, h): (usize, usize),
    stream: bool,
    library: bool,
) -> &'static str {
    let right = w as i32 - x;
    let bottom = h as i32 - y;
    if y < 14 {
        return match (p, right) {
            (_, 1..=11) => "Close",
            (_, 12..=21) => "Toggle compact view",
            (Panel::Main, 22..=31) => "Minimize",
            (Panel::Main, _) if (4..=15).contains(&x) && h > 14 => "Player menu",
            _ => "",
        };
    }
    match p {
        Panel::Main => match (x, y) {
            (24..=99, 43..=58) => "Change visualization",
            (10..=18, 47..=54) => "Change player size",
            (39..=99, 26..=39) => "Elapsed or remaining time",
            (107..=174, 57..=69) => "Volume",
            (177..=214, 57..=69) => "Balance",
            (16..=263, 72..=81) => "Seek",
            (219..=241, 58..=69) => "Equalizer",
            (242..=264, 58..=69) => "Playlist",
            (164..=209, 89..=103) => "Shuffle",
            (210..=237, 89..=103) => "Repeat",
            (253..=265, 91..=105) => {
                if library {
                    "Media library"
                } else {
                    "About YarixAmp"
                }
            }
            _ => crate::button(x, y).map_or("", |i| {
                ["Previous", "Play", "Pause", "Stop", "Next", "Open files"][i]
            }),
        },
        Panel::Eq => match (x, y) {
            (14..=39, 18..=30) => "Enable or bypass equalizer",
            (40..=71, 18..=29) => "Load presets by genre",
            (217..=261, 18..=30) => "Equalizer presets",
            (_, 38..=100) => crate::view::BANDS
                .iter()
                .position(|&a| (a..a + 14).contains(&(x as usize)))
                .map_or("", |i| {
                    [
                        "Preamp", "60 Hz", "170 Hz", "310 Hz", "600 Hz", "1 kHz", "3 kHz", "6 kHz",
                        "12 kHz", "14 kHz", "16 kHz",
                    ][i]
                }),
            _ => "",
        },
        Panel::Playlist if (11..=30).contains(&bottom) => match (stream, x) {
            (true, 10..=35) => "Open stream",
            (true, 39..=64) => "Slower",
            (true, 68..=93) => "Normal speed",
            (true, 97..=122) => "Faster",
            (true, _) if (22..=47).contains(&right) => "Return to local playlist",
            (false, 10..=36) => "Add files or folders",
            (false, 39..=65) => "Remove from playlist",
            (false, 68..=94) => "Selection",
            (false, 97..=123) => "Track actions and sorting",
            (false, _) if (21..=47).contains(&right) => "Open or save playlist",
            _ => "",
        },
        _ => "",
    }
}

impl App {
    pub(crate) fn panel_hover(&mut self, p: Panel, inside: bool) {
        let pos = self.point(p);
        let active = inside
            && self.drag.is_none()
            && self.view.menu.is_none()
            && self.view.editor.dialog.is_none();
        let clutter = active
            && !self.view.modern
            && p == Panel::Main
            && (7..=21).contains(&pos.0)
            && (20..=65).contains(&pos.1);
        if self.view.hover_clutter != clutter {
            self.view.hover_clutter = clutter;
            if !self.view.display.clutter {
                self.win(Panel::Main).request_redraw();
            }
        }
        let tip = if active && self.view.display.tips {
            if self.view.modern
                && !(p == Panel::Playlist
                    && self.state.station.is_some()
                    && self.view.size(p).1 as i32 - pos.1 <= 30)
            {
                self.view.modern_hit(p, pos.0, pos.1).tip()
            } else {
                tooltip(
                    p,
                    pos,
                    self.view.size(p),
                    self.state.station.is_some(),
                    self.setup.library.bolt_library,
                )
            }
        } else {
            ""
        };
        #[cfg(target_os = "macos")]
        self.native_tip(p, tip);
        #[cfg(not(target_os = "macos"))]
        {
            if self
                .view
                .tip
                .is_some_and(|(panel, _, _, text)| panel == p && text == tip)
            {
                return;
            }
            if self.view.tip.take().is_some() {
                self.redraw();
            }
            self.cursors.pending_tip =
                (!tip.is_empty()).then(|| (p, tip, Instant::now() + Duration::from_millis(500)));
        }
    }
}

#[test]
fn tips_follow_playlist_mode_and_panel_size() {
    assert_eq!(
        tooltip(Panel::Eq, (245, 74), (275, 116), false, false),
        "16 kHz"
    );
    assert_eq!(
        tooltip(Panel::Playlist, (42, 230), (360, 250), false, false),
        "Remove from playlist"
    );
    assert_eq!(
        tooltip(Panel::Playlist, (42, 230), (360, 250), true, false),
        "Slower"
    );
    assert_eq!(
        tooltip(Panel::Eq, (233, 22), (275, 116), false, false),
        "Equalizer presets"
    );
}
