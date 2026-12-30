use super::*;

impl Canvas {
    pub(crate) fn preview() -> Self {
        let mut canvas = Self::new(
            yarixamp_core::skin::load_wsz(include_bytes!("../../../../resources/Afterglow.wsz"))
                .unwrap(),
        );
        if let Some(path) = std::env::var_os("YARIXAMP_PREVIEW_SKIN") {
            assert!(canvas.select(Some(path.as_ref())));
        }
        canvas
    }
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn proportional_title_scrolls_only_when_too_wide() {
    let mut canvas = Canvas::preview();
    assert!(crate::controls::music_font(0).is_some());
    let mut view = View::default();
    view.display.font_size = 11;
    let mut state = State::default();
    for (title, moves) in [
        (format!("A{}", "i".repeat(32)), false),
        (format!("A{}", "W".repeat(24)), true),
    ] {
        state.title = title;
        state.position = 0.;
        let before = canvas.draw(&state, &view, Panel::Main).to_vec();
        state.position = 0.5;
        let after = canvas.draw(&state, &view, Panel::Main);
        assert_eq!(before != after, moves);
    }
    view.display.marquee = false;
    let fixed = canvas.draw(&state, &view, Panel::Main).to_vec();
    state.position = 0.;
    assert_eq!(fixed, canvas.draw(&state, &view, Panel::Main));
}

#[test]
fn scaled_title_stays_inside_the_skin_display() {
    let mut canvas = Canvas::preview();
    let mut v = View::default();
    let mut s = State {
        title: "Кино — Звезда по имени Солнце".repeat(3),
        ..Default::default()
    };
    for id in crate::profile::DisplayOptions::TITLE_IDS {
        v.display.font = id;
        v.display.font_size = 14;
        let mut before = vec![0; 413 * 174];
        let mut after = before.clone();
        s.position = 0.;
        canvas.draw_scaled(&s, &v, Panel::Main, &mut before, 413);
        s.position = 0.75;
        canvas.draw_scaled(&s, &v, Panel::Main, &mut after, 413);
        assert_ne!(before, after);
        for (i, (a, b)) in before.iter().zip(&after).enumerate() {
            if a != b {
                assert!(
                    (168..=394).contains(&(i % 413)) && (33..=54).contains(&(i / 413)),
                    "font {id}, pixel {i}"
                );
            }
        }
    }
}

#[test]
fn widening_wayland_playlist_preserves_player_pixels() {
    let mut canvas = Canvas::preview();
    let state = State {
        title: "ЙЁgy — Апрель".into(),
        ..Default::default()
    };
    let view = View::default();
    for (width, height, stride) in [(413, 174, 414), (516, 218, 740), (826, 348, 1186)] {
        let mut expected = vec![0; width * height];
        let mut stacked = vec![u32::MAX; stride * height];
        canvas.draw_scaled(&state, &view, Panel::Main, &mut expected, width);
        canvas.draw_stacked(&state, &view, Panel::Main, &mut stacked, stride, width);
        for (a, b) in stacked
            .chunks_exact(stride)
            .zip(expected.chunks_exact(width))
        {
            assert_eq!(&a[..width], b);
            assert!(a[width..].iter().all(|&pixel| pixel == canvas.theme.bg));
        }
    }
}

#[test]
fn short_titles_center_at_every_zoom() {
    let mut canvas = Canvas::preview();
    let mut view = View::default();
    let mut state = State::default();
    for zoom in crate::SCALES {
        let w = (WIDTH as f64 * zoom).round() as usize;
        let h = (HEIGHT as f64 * zoom).round() as usize;
        let mut empty = vec![0; w * h];
        let mut frame = empty.clone();
        state.title.clear();
        canvas.draw_scaled(&state, &view, Panel::Main, &mut empty, w);
        state.title = "ЙЁgy".into();
        for id in 1..=4 {
            view.display.font = id;
            if crate::controls::music_font(view.display.title_face()).is_none() {
                continue;
            }
            for size in [8, 13, 14] {
                view.display.font_size = size;
                canvas.draw_scaled(&state, &view, Panel::Main, &mut frame, w);
                let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
                for y in 20 * h / HEIGHT..40 * h / HEIGHT {
                    for x in 105 * w / WIDTH..270 * w / WIDTH {
                        if frame[y * w + x] != empty[y * w + x] {
                            left = left.min(x);
                            top = top.min(y);
                            right = right.max(x + 1);
                            bottom = bottom.max(y + 1);
                        }
                    }
                }
                let x = (left + right) as f64 / (2. * zoom);
                let y = (top + bottom) as f64 / (2. * zoom);
                assert!(
                    (x - 187.).abs() <= 1.5 && (y - 30.).abs() <= 1.,
                    "zoom={zoom}, font={id}, size={size}, center=({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn playlist_request_previews_title_before_playback_changes() {
    let mut canvas = Canvas::preview();
    let mut view = View::default();
    let state = State::default();
    let before = canvas.draw(&state, &view, Panel::Main).to_vec();
    view.editor.opening = Some((1, "2. Next track".into()));
    assert_ne!(before, canvas.draw(&state, &view, Panel::Main));
    view.editor.opening = None;
    assert_eq!(before, canvas.draw(&state, &view, Panel::Main));
}

#[test]
fn playlist_highlight_follows_the_latest_press_before_audio_catches_up() {
    let mut canvas = Canvas::new(
        yarixamp_core::skin::load_wsz(include_bytes!("../../../../resources/Afterglow.wsz"))
            .unwrap(),
    );
    let mut view = View::default();
    let rows =
        crate::list::load((0..3).map(|i| format!("Track {i}.flac").into()).collect()).unwrap();
    view.editor.list.insert(rows, true);
    let ids: Vec<_> = view.editor.list.rows.iter().map(|r| r.id).collect();
    let mut state = State {
        current: ids[0],
        ..State::default()
    };
    let initial = canvas.draw(&state, &view, Panel::Playlist).to_vec();
    view.editor.list.select(1, false, false);
    let pressed = canvas.draw(&state, &view, Panel::Playlist).to_vec();
    assert_ne!(initial, pressed);
    view.editor.opening = Some((ids[1], "2. Track 1".into()));
    assert_ne!(pressed, canvas.draw(&state, &view, Panel::Playlist));
    view.editor.list.select(2, false, false);
    view.editor.opening = Some((ids[2], "3. Track 2".into()));
    let latest = canvas.draw(&state, &view, Panel::Playlist).to_vec();
    state.current = ids[1];
    assert_eq!(latest, canvas.draw(&state, &view, Panel::Playlist));
    view.editor.opening = None;
    state.current = ids[2];
    assert_eq!(latest, canvas.draw(&state, &view, Panel::Playlist));
}

#[test]
fn classic_window_and_panels() {
    let skin = yarixamp_core::skin::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/Afterglow.wsz"),
    )
    .unwrap();
    let mut canvas = Canvas::new(skin);
    let mut state = State::default();
    let mut view = View {
        menu: Some(Panel::Eq),
        menu_kind: Menu::Presets(0),
        ..Default::default()
    };
    let kind = view.popup_kind().unwrap();
    let (w, h) = kind.size();
    let mut first = vec![0; w * h];
    canvas.draw_popup(kind, &view, &state, &mut first, w);
    view.menu_kind = Menu::Presets(19);
    let mut second = vec![0; w * h];
    canvas.draw_popup(kind, &view, &state, &mut second, w);
    assert!(first != second);
    view.menu = None;
    view.menu_kind = Menu::Main;
    let normal = canvas.draw(&state, &view, Panel::Main).to_vec();
    assert_eq!(normal.len(), WIDTH * HEIGHT);
    canvas.text("A", 0, 0, 18, 0);
    for row in canvas.pixels.as_chunks::<WIDTH>().0.iter().take(6) {
        assert!(row[5..90].iter().all(|&px| px == 0x070c1d));
    }
    view.inactive[0] = true;
    assert_ne!(normal, canvas.draw(&state, &view, Panel::Main));
    view.inactive[0] = false;
    view.pressed = Some(1);
    assert_ne!(normal, canvas.draw(&state, &view, Panel::Main));
    view.pressed = None;
    let mut preview = Canvas::preview();
    view.modern = preview.modern();
    for (name, panel) in [
        ("main", Panel::Main),
        ("context", Panel::Main),
        ("context-playback", Panel::Main),
        ("context-options", Panel::Main),
        ("eq", Panel::Eq),
        ("presets", Panel::Eq),
        ("user-presets", Panel::Eq),
        ("name-preset", Panel::Eq),
        ("playlist", Panel::Playlist),
        ("playlist-menu", Panel::Playlist),
        ("playing", Panel::Main),
        ("repeat-one", Panel::Main),
    ] {
        view.menu_kind = match name {
            "presets" => Menu::Presets(13),
            "user-presets" => {
                state.auto_eq = true;
                view.presets = vec![yarixamp_core::audio::presets::Preset {
                    name: "Alternative Rock".into(),
                    preamp_db: 0.,
                    bands_db: [0.; 10],
                }]
                .into();
                Menu::Presets(crate::presets::USERS)
            }
            "name-preset" => {
                view.edit_name = "Рок".into();
                Menu::NamePreset
            }
            _ => Menu::Main,
        };
        view.context.dropdown = if name == "context-options" {
            if !view.modern {
                continue;
            }
            Some((modern::Heading::Options, 71))
        } else {
            None
        };
        if name == "context-playback" {
            assert!(view.context.hit(10, 28, 0));
        }
        view.editor.dialog = (name == "playlist-menu").then_some(crate::editor::Dialog::Menu(3));
        view.menu = (name.starts_with("context") || view.menu_kind != Menu::Main).then_some(panel);
        view.visible[panel as usize] = true;
        if panel != Panel::Main {
            state.status = Status::Playing;
            state.title = "1. YARIXAMP - TEST TONE".into();
            if view.editor.list.rows.is_empty() {
                let mut tracks = crate::list::load(
                    [
                        "Northbound.flac",
                        "Glass Harbour.mp3",
                        "Midnight Signal.ogg",
                        "Waves.wav",
                        "Afterglow.flac",
                    ]
                    .map(Into::into)
                    .into(),
                )
                .unwrap();
                for (t, seconds) in tracks.iter_mut().zip([212, 176, 248, 347, 159]) {
                    std::sync::Arc::make_mut(t).duration = seconds as f64;
                }
                state.current = tracks[0].id;
                view.editor.list.insert(tracks, true);
                view.editor.list.select(1, false, false);
                view.editor.list.select(2, true, false);
            }
            state.position = 83.;
            state.duration = 190.;
            state.channels = 2;
            state.bitrate = 320;
            state.rate = 44;
        }
        state.repeat_one = name == "repeat-one";
        state.repeat = state.repeat_one;
        let d = preview.scale();
        let frame = preview.draw(&state, &view, panel);
        assert_eq!(frame.len(), view.size(panel).0 * view.size(panel).1 * d * d);
        if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
            for (zoom, suffix) in [
                (1., "-1x"),
                (1.25, "-1.25x"),
                (1.5, "-1.5x"),
                (1.75, "-1.75x"),
                (2., "-2x"),
                (2.5, "-2.5x"),
                (3., ""),
                (4., "-4x"),
            ] {
                let popup = view.popup_kind();
                let (w, h) = popup.map_or(view.size(panel), |kind| kind.size());
                let zoom = popup.map_or(zoom, |_| context::popup_zoom(zoom));
                let (w, h) = (
                    (w as f64 * zoom).round() as usize,
                    (h as f64 * zoom).round() as usize,
                );
                let mut pixels = vec![0; w * h];
                if let Some(kind) = popup {
                    preview.draw_popup(kind, &view, &state, &mut pixels, w);
                } else {
                    preview.draw_scaled(&state, &view, panel, &mut pixels, w);
                }
                image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
                    let [_, r, g, b] = pixels[y as usize * w + x as usize].to_be_bytes();
                    image::Rgba([r, g, b, 255])
                })
                .save(std::path::PathBuf::from(&dir).join(format!("desktop-{name}{suffix}.png")))
                .unwrap();
            }
        }
    }

    if view.modern {
        state.bars = std::array::from_fn(|i| ((i * 7) % 19 + 1) as f32 / 20.);
        state.peaks = state.bars;
        for (name, tab, theme, short) in [
            ("normal", 0, 0, false),
            ("options", 1, 0, false),
            ("themes", 2, 1, false),
            ("expanded", 0, 0, false),
            ("compact", 0, 0, true),
        ] {
            view.large_visual = name == "expanded";
            view.shade = [short; 3];
            view.drawer_tab = tab;
            view.display.modern_theme = theme;
            let w = 708;
            let mut stack = Vec::new();
            for panel in PANELS {
                let n = stack.len();
                stack.resize(n + w * view.size(panel).1 * 2, 0);
                preview.draw_scaled(&state, &view, panel, &mut stack[n..], w);
            }
            if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
                image::RgbImage::from_fn(w as u32, (stack.len() / w) as u32, |x, y| {
                    let [_, r, g, b] = stack[y as usize * w + x as usize].to_be_bytes();
                    image::Rgb([r, g, b])
                })
                .save(std::path::PathBuf::from(dir).join(format!("modern-{name}.png")))
                .unwrap();
            }
        }
        view.shade = [false; 3];
    }
    view.modern = false;
    use crate::editor::Dialog;
    let rows = canvas.draw(&state, &view, Panel::Playlist).to_vec();
    for dialog in (0..crate::editor::MENUS.len())
        .map(Dialog::Menu)
        .chain([Dialog::Jump("glass".into())])
    {
        view.editor.dialog = Some(dialog);
        if let Some(kind) = view.popup_kind() {
            assert_eq!(rows, canvas.draw(&state, &view, Panel::Playlist));
            let (w, h) = kind.size();
            let mut pixels = vec![0; w * h];
            canvas.draw_popup(kind, &view, &state, &mut pixels, w);
            assert!(
                pixels
                    .chunks_exact(w)
                    .skip(4)
                    .take(16)
                    .any(|row| row[8..w - 8].iter().any(|&c| c != canvas.theme.face))
            );
        } else {
            assert_ne!(rows, canvas.draw(&state, &view, Panel::Playlist));
        }
    }
    view.editor.dialog = None;
    let custom =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/Afterglow.wsz");
    assert!(canvas.select(Some(&custom)));
    let expected = canvas.draw(&state, &view, Panel::Main).to_vec();
    let sheets = &mut canvas.custom.as_mut().unwrap().images;
    sheets.insert("CBUTTONS".into(), image::RgbaImage::new(1, 1));
    sheets.remove("VOLUME");
    assert_eq!(canvas.draw(&state, &view, Panel::Main), expected);
    let sheets = &mut canvas.custom.as_mut().unwrap().images;
    sheets.remove("NUMBERS");
    sheets.insert(
        "NUMS_EX".into(),
        image::RgbaImage::from_pixel(108, 13, image::Rgba([1, 2, 3, 255])),
    );
    assert_eq!(
        canvas.draw(&state, &view, Panel::Main)[26 * WIDTH + 90],
        0x010203
    );
    let sheets = &mut canvas.custom.as_mut().unwrap().images;
    sheets.insert(
        "VOLUME".into(),
        image::RgbaImage::from_pixel(68, 420, image::Rgba([4, 5, 6, 255])),
    );
    sheets.remove("BALANCE");
    let frame = canvas.draw(&state, &view, Panel::Main);
    assert!(
        frame[60 * WIDTH + 107..60 * WIDTH + 175]
            .iter()
            .all(|&px| px == 0x040506)
    );
    assert_eq!(frame[60 * WIDTH + 196], 0x040506);
    let tmp = tempfile::tempdir().unwrap();
    let hd = tmp.path().join("test.msz");
    std::fs::create_dir(&hd).unwrap();
    image::RgbaImage::new(1100, 464)
        .save(hd.join("MAIN.PNG"))
        .unwrap();
    std::fs::write(
        hd.join("PLEDIT.TXT"),
        "NormalBG=#ffffff\nNormal=#eeeeee\nCurrent=#152048\nSelectedBG=#152048",
    )
    .unwrap();
    assert!(canvas.select(Some(&hd)));
    assert_eq!(canvas.theme.bg, 0xffffff);
    assert_eq!(canvas.theme.ink, 0);
    assert_eq!(canvas.theme.accent, 0x152048);
    assert_eq!(canvas.theme.selected_text, 0xffffff);
    view.menu = Some(Panel::Main);
    let kind = view.popup_kind().unwrap();
    let (w, h) = kind.size();
    let mut menu = vec![0; w * h];
    canvas.draw_popup(kind, &view, &state, &mut menu, w);
    assert!(menu.contains(&0x152048));
    view.menu = None;
    assert!(!canvas.select(Some(&hd.with_extension("bad"))));
    assert_eq!(canvas.theme.bg, 0xffffff);
    view.extra = (50, 58);
    for p in PANELS {
        let (w, h) = view.size(p);
        assert_eq!(canvas.draw(&state, &view, p).len(), w * h * 16);
        view.shade[p as usize] = true;
        assert_eq!(canvas.draw(&state, &view, p).len(), w * 14 * 16);
    }
    assert!(canvas.select(None));
    assert_eq!(canvas.theme.accent, 0x4cfff2);
    assert_eq!(canvas.draw(&state, &view, Panel::Main).len(), WIDTH * 14);
}

#[test]
fn spectrum_waveform_and_off() {
    use crate::audio::Visual;
    let mut canvas = Canvas::new(
        yarixamp_core::skin::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/Afterglow.wsz"),
        )
        .unwrap(),
    );
    let mut s = State {
        status: Status::Playing,
        title: "YarixAmp - Spectrum".into(),
        rate: 44,
        bitrate: 320,
        channels: 2,
        duration: 190.,
        position: 83.,
        ..Default::default()
    };
    s.bars = [
        0.55, 0.86, 0.74, 0.63, 0.85, 0.48, 0.58, 0.33, 0.45, 0.72, 0.62, 0.41, 0.35, 0.29, 0.52,
        0.42, 0.19, 0.31, 0.14,
    ];
    s.peaks = s.bars.map(|v| (v + 0.13).min(1.));
    let v = View::default();
    let spectrum = canvas.draw(&s, &v, Panel::Main).to_vec();
    s.sound.visual = Visual::Waveform;
    let wave = canvas.draw(&s, &v, Panel::Main).to_vec();
    s.sound.visual = Visual::Off;
    let off = canvas.draw(&s, &v, Panel::Main);
    assert_ne!(spectrum, wave);
    assert_ne!(wave, off);
    for (n, (&a, &b)) in spectrum.iter().zip(off).enumerate() {
        if a != b {
            assert!((24..100).contains(&(n % WIDTH)) && (43..59).contains(&(n / WIDTH)));
        }
    }
    if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
        image::RgbImage::from_fn((WIDTH * 3) as u32, (HEIGHT * 3) as u32, |x, y| {
            let [_, r, g, b] = spectrum[y as usize / 3 * WIDTH + x as usize / 3].to_be_bytes();
            image::Rgb([r, g, b])
        })
        .save(std::path::PathBuf::from(dir).join("desktop-spectrum.png"))
        .unwrap();
    }
}

#[test]
fn movie_frame_falls_back_by_sheet_and_density() {
    let base = yarixamp_core::skin::load_wsz(include_bytes!("../../../../resources/Afterglow.wsz"))
        .unwrap();
    let mut canvas = Canvas::new(base);
    let mut skin = Skin {
        scale: 4,
        ..Default::default()
    };
    skin.images
        .insert("VIDEO".into(), image::RgbaImage::new(234, 119));
    canvas.custom = Some(skin);
    assert_eq!(canvas.movie_sheet().unwrap().1, 1);
    canvas
        .custom
        .as_mut()
        .unwrap()
        .images
        .insert("MB".into(), image::RgbaImage::new(936, 476));
    assert_eq!(canvas.movie_sheet().unwrap().1, 4);
    assert!(canvas.movie_sheet().unwrap().2);
    canvas
        .custom
        .as_mut()
        .unwrap()
        .images
        .insert("VIDEO".into(), image::RgbaImage::new(940, 476));
    assert_eq!(canvas.movie_sheet().unwrap().0.width(), 940);
    assert!(!canvas.movie_sheet().unwrap().2);
}

#[test]
fn afterglow_is_default_and_reversible() {
    let base = yarixamp_core::skin::load_wsz(include_bytes!("../../../../resources/Afterglow.wsz"))
        .unwrap();
    let mut canvas = Canvas::new(base);
    let mut view = View {
        visible: [true; 3],
        ..Default::default()
    };
    let mut tracks = crate::list::load(
        [
            "Night Circuit.flac",
            "Afterglow.flac",
            "Glass Skyline.flac",
            "Phase Shift.flac",
            "Signal Lost.flac",
        ]
        .map(Into::into)
        .into(),
    )
    .unwrap();
    for (t, duration) in tracks.iter_mut().zip([204, 287, 191, 367, 232]) {
        std::sync::Arc::make_mut(t).duration = duration as f64;
    }
    let bars = [
        0.45, 0.65, 0.85, 0.7, 0.56, 0.28, 0.4, 0.65, 0.5, 0.35, 0.69, 0.91, 0.59, 0.46, 0.24,
        0.62, 0.45, 0.3, 0.12,
    ];
    let state = State {
        status: Status::Playing,
        current: tracks[1].id,
        title: "02. Afterglow".into(),
        position: 103.,
        duration: 287.,
        rate: 48,
        channels: 2,
        bitrate: 320,
        volume: 0.72,
        eq: true,
        shuffle: true,
        bars,
        peaks: bars.map(|v| v + 0.06),
        gains: [0., 5., 8., 4., 0., -3., -5., -1., 3., 6., 4.],
        ..Default::default()
    };
    view.editor.list.insert(tracks, true);
    view.editor.list.select(1, false, false);
    let default = canvas.draw(&state, &view, Panel::Main).to_vec();
    assert!(canvas.afterglow() && canvas.selection().is_none());
    let custom =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/Afterglow.wsz");
    assert!(canvas.select(Some(&custom)));
    assert!(!canvas.select(Some(std::path::Path::new(""))));
    assert_eq!(canvas.selection(), Some(custom.as_path()));
    assert!(canvas.select(None));
    assert_eq!(canvas.draw(&state, &view, Panel::Main), default);
    let panels = [Panel::Main, Panel::Eq, Panel::Playlist];
    for panel in panels {
        let frame = canvas.draw(&state, &view, panel);
        assert_eq!(frame.len(), WIDTH * HEIGHT);
        let title = &frame[6 * WIDTH + 118..6 * WIDTH + 157];
        assert!(title.iter().any(|&px| px != title[0]));
        view.shade[panel as usize] = true;
        assert_eq!(canvas.draw(&state, &view, panel).len(), WIDTH * 14);
        view.shade[panel as usize] = false;
    }
    if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
        // Render at 1.5× on a 2× display so text uses the actual display resolution.
        view.extra = (0, 29);
        let w = WIDTH * 3;
        let mut stack = Vec::new();
        for panel in panels {
            let start = stack.len();
            stack.resize(start + w * view.size(panel).1 * 3, 0);
            canvas.draw_scaled(&state, &view, panel, &mut stack[start..], w);
        }
        image::RgbImage::from_fn(w as u32, (stack.len() / w) as u32, |x, y| {
            let [_, r, g, b] = stack[y as usize * w + x as usize].to_be_bytes();
            image::Rgb([r, g, b])
        })
        .save(std::path::PathBuf::from(dir).join("afterglow.png"))
        .unwrap();
    }
}

#[test]
fn seek_preview_follows_pointer_and_ignores_playback_ticks() {
    let mut view = View::default();
    let mut state = State {
        title: "Кино — Звезда по имени Солнце".repeat(2),
        duration: 219.,
        position: 60.,
        status: Status::Paused,
        ..Default::default()
    };
    let grab = view.seek_grab(&state, 79.5).unwrap();
    view.preview_seek(79.5, grab);
    assert!((view.position(&state) - 60.).abs() < 1e-6);
    view.preview_seek(129., grab);
    assert_eq!(view.position(&state), 109.5);
    let mut canvas = Canvas::preview();
    for remaining in [false, true] {
        view.remaining = remaining;
        let preview = canvas.draw(&state, &view, Panel::Main).to_vec();
        state.position = 61.;
        assert_eq!(preview, canvas.draw(&state, &view, Panel::Main));
        view.seek_preview = None;
        assert_ne!(preview, canvas.draw(&state, &view, Panel::Main));
        state.position = 109.5;
        let scale = canvas.scale();
        let released = canvas.draw(&state, &view, Panel::Main);
        // Only the seek handle can change when released at the preview position.
        for (i, (&before, &after)) in preview.iter().zip(released).enumerate() {
            if before != after {
                assert!((126..155).contains(&(i / scale % WIDTH)));
                assert!((72..82).contains(&(i / (WIDTH * scale * scale))));
            }
        }
        view.preview_seek(129., grab);
    }
    assert_eq!(view.preview_seek(-1., grab), 0.);
    assert_eq!(view.preview_seek(300., grab), 1.);
    state.status = Status::Stopped;
    assert!(view.seek_grab(&state, 100.).is_none());
    state.status = Status::Playing;
    state.station = Some(("radio".into(), String::new()));
    assert!(view.seek_grab(&state, 100.).is_some());
    state.duration = 0.;
    assert!(view.seek_grab(&state, 100.).is_none());
}

#[test]
fn playlist_font_choices_render_at_fractional_scale() {
    #[cfg(target_os = "linux")]
    if crate::controls::music_font(0).is_none() {
        return;
    }
    let mut canvas = Canvas::preview();
    let mut view = View::default();
    let rows = crate::list::load(vec![
        "Кино — Апрель.flac".into(),
        "Pink Floyd — Time.mp3".into(),
    ])
    .unwrap();
    view.editor.list.insert(rows, true);
    let state = State::default();
    let mut pixels = vec![0; 413 * 174];
    for (index, name) in crate::controls::LIST_FONTS.iter().enumerate() {
        view.display.playlist_font = index;
        let font = crate::controls::music_font(index).unwrap();
        for c in "Кино…01:23".chars() {
            assert_ne!(font.glyph_id(c).0, 0, "{name}: {c}");
        }
        for size in [11, 15, 18] {
            view.display.playlist_size = size;
            canvas.draw_scaled(&state, &view, Panel::Playlist, &mut pixels, 413);
            assert!(
                pixels
                    .as_chunks::<413>()
                    .0
                    .iter()
                    .skip(33)
                    .take(size * 3 / 2)
                    .any(|r| r[35..250].iter().any(|&c| c != r[35]))
            );
            if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
                for zoom in crate::SCALES {
                    let w = (WIDTH as f64 * zoom).round() as usize;
                    let h = (HEIGHT as f64 * zoom).round() as usize;
                    let mut frame = vec![0; w * h];
                    canvas.draw_scaled(&state, &view, Panel::Playlist, &mut frame, w);
                    let suffix = if zoom == 1.5 {
                        String::new()
                    } else {
                        format!("-{zoom}x")
                    };
                    image::RgbImage::from_fn(w as u32, h as u32, |x, y| {
                        let [_, r, g, b] = frame[y as usize * w + x as usize].to_be_bytes();
                        image::Rgb([r, g, b])
                    })
                    .save(
                        std::path::Path::new(&dir)
                            .join(format!("playlist-{name}-{size}{suffix}.png")),
                    )
                    .unwrap();
                }
            }
        }
    }
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn playlist_text_uses_device_pixels_without_scaling_the_skin_differently() {
    let mut canvas = Canvas::new(
        yarixamp_core::skin::load_wsz(include_bytes!("../../../../resources/Afterglow.wsz"))
            .unwrap(),
    );
    let mut view = View::default();
    view.editor.list.insert(
        crate::list::load(vec!["Кино — Test.flac".into()]).unwrap(),
        true,
    );
    let state = State::default();
    let mut nearest = vec![0; 413 * 174];
    let mut native = nearest.clone();
    crate::windows::scale_pixels(
        canvas.draw(&state, &view, Panel::Playlist),
        WIDTH,
        &mut nearest,
        413,
    );
    canvas.draw_scaled(&state, &view, Panel::Playlist, &mut native, 413);
    let start = 33 * 413;
    let end = (22 + view.display.playlist_size) * 3 / 2 * 413;
    assert_eq!(nearest[..start], native[..start]);
    assert_ne!(nearest[start..end], native[start..end]);
    assert_eq!(nearest[end + 413..], native[end + 413..]);
}

#[test]
fn playlist_resize_fits_work_area_and_preserves_skin_edges() {
    let mut canvas = Canvas::preview();
    let mut view = View::default();
    assert_eq!(playlist_extra(-1, 0), (0, 0));
    assert!(!valid_playlist_extra((0, usize::MAX)));
    assert!(valid_playlist_extra(playlist_extra(i32::MAX, i32::MAX)));
    for (w, h) in [(275, 929), (276, 930), (1920, 1040)] {
        view.extra = playlist_extra(w, h);
        assert!(valid_playlist_extra(view.extra));
        assert_eq!(view.size(Panel::Playlist), (w as usize, h as usize));
        for shade in [false, true] {
            view.shade[2] = shade;
            let (width, height) = view.size(Panel::Playlist);
            assert_eq!(
                canvas.draw(&State::default(), &view, Panel::Playlist).len(),
                width * height * canvas.scale().pow(2)
            );
        }
        view.shade[2] = false;
    }
}

#[test]
fn playlist_scroll_moves_content_without_moving_the_frame() {
    let skin = yarixamp_core::skin::load_wsz(include_bytes!("../../../../resources/Afterglow.wsz"))
        .unwrap();
    let mut canvas = Canvas::new(skin);
    let mut v = View::default();
    let rows =
        crate::list::load((0..80).map(|i| format!("Track {i}.flac").into()).collect()).unwrap();
    v.editor.list.insert(rows, true);
    let state = State::default();
    for (height, size) in [(0, 11), (29, 12), (58, 15), (580, 17), (731, 18)] {
        v.display.playlist_size = size;
        v.extra.1 = height;
        v.scroll.set(0);
        let old = canvas.draw(&state, &v, Panel::Playlist).to_vec();
        let area = v.playlist_area();
        for step in 1..=size {
            let delta = winit::event::MouseScrollDelta::PixelDelta(
                winit::dpi::PhysicalPosition::new(0., -4.),
            );
            assert!(v.scroll.wheel(delta, 4., size, 1, v.max_scroll()));
            let new = canvas.draw(&state, &v, Panel::Playlist);
            for y in 0..area.start {
                let row = y * WIDTH..(y + 1) * WIDTH - if y >= 20 { 20 } else { 0 };
                assert!(old[row.clone()] == new[row], "header {y}, step {step}");
            }
            assert!(old[area.end * WIDTH..] == new[area.end * WIDTH..]);
            for y in area.start..area.end - step {
                let from = (y + step) * WIDTH + 13;
                let to = y * WIDTH + 13;
                assert!(
                    old[from..from + WIDTH - 34] == new[to..to + WIDTH - 34],
                    "row {y}, step {step}"
                );
            }
        }
    }
}

#[test]
fn stream_playlist_hides_local_rows_without_changing_selection() {
    let mut canvas = Canvas::preview();
    let mut v = View::default();
    v.editor
        .list
        .insert(crate::list::load(vec!["local.flac".into()]).unwrap(), true);
    v.editor.list.select(0, false, false);
    let mut s = State::default();
    let local = canvas.draw(&s, &v, Panel::Playlist).to_vec();
    s.station = Some(("radio".into(), "Test FM".into()));
    s.streams = std::sync::Arc::new(vec!["Test FM".into(), "Episode".into()]);
    s.title = "Test FM".into();
    s.status = Status::Playing;
    s.duration = 45.;
    s.position = 25.;
    let normal = canvas.draw(&s, &v, Panel::Playlist).to_vec();
    s.sound.speed_percent = 175;
    s.stream_speed = 175;
    let radio = canvas.draw(&s, &v, Panel::Playlist).to_vec();
    assert_ne!(normal, radio);
    if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
        let w = WIDTH * 2;
        let h = HEIGHT * 2;
        let mut frame = vec![0; w * h];
        canvas.draw_scaled(&s, &v, Panel::Playlist, &mut frame, w);
        image::RgbImage::from_fn(w as u32, h as u32, |x, y| {
            let [_, r, g, b] = frame[y as usize * w + x as usize].to_be_bytes();
            image::Rgb([r, g, b])
        })
        .save(std::path::PathBuf::from(dir).join("stream-queue.png"))
        .unwrap();
    }
    assert_ne!(local, radio);
    let empty = View::default();
    assert_eq!(radio, canvas.draw(&s, &empty, Panel::Playlist));
    s.station = None;
    s.status = Status::Stopped;
    s.position = 0.;
    assert_eq!(local, canvas.draw(&s, &v, Panel::Playlist));
}
