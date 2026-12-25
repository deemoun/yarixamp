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
    canvas.load_title_font(1);
    assert!(canvas.title_font.is_some());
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
    let first = canvas.draw(&state, &view, Panel::Eq).to_vec();
    view.menu_kind = Menu::Presets(19);
    assert_ne!(first, canvas.draw(&state, &view, Panel::Eq));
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
    for (name, panel) in [
        ("main", Panel::Main),
        ("context", Panel::Main),
        ("eq", Panel::Eq),
        ("presets", Panel::Eq),
        ("user-presets", Panel::Eq),
        ("name-preset", Panel::Eq),
        ("playlist", Panel::Playlist),
        ("playing", Panel::Main),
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
        view.menu = (name == "context" || view.menu_kind != Menu::Main).then_some(panel);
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
        let d = preview.scale();
        let frame = preview.draw(&state, &view, panel);
        assert_eq!(frame.len(), WIDTH * HEIGHT * d * d);
        if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
            for (zoom, suffix) in [
                (1., "-1x"),
                (1.25, "-1.25x"),
                (1.5, "-1.5x"),
                (1.75, "-1.75x"),
                (2., "-2x"),
                (2.5, "-2.5x"),
                (3., ""),
            ] {
                let (w, h) = (
                    (WIDTH as f64 * zoom).round() as usize,
                    (HEIGHT as f64 * zoom).round() as usize,
                );
                let mut pixels = vec![0; w * h];
                crate::windows::scale_pixels(frame, WIDTH * d, &mut pixels, w);
                image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
                    let [_, r, g, b] = pixels[y as usize * w + x as usize].to_be_bytes();
                    image::Rgba([r, g, b, 255])
                })
                .save(std::path::PathBuf::from(&dir).join(format!("desktop-{name}{suffix}.png")))
                .unwrap();
            }
        }
    }

    use crate::editor::Dialog;
    let rows = canvas.draw(&state, &view, Panel::Playlist).to_vec();
    for dialog in (0..5).map(Dialog::Menu).chain([
        Dialog::Jump("glass".into()),
        #[cfg(not(target_os = "macos"))]
        Dialog::Tags {
            index: 1,
            title: "Glass Harbour".into(),
            artist: "Test".into(),
            field: 1,
            replace: true,
        },
    ]) {
        view.editor.dialog = Some(dialog);
        assert_ne!(rows, canvas.draw(&state, &view, Panel::Playlist));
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
    let menu = canvas.draw(&state, &view, Panel::Main);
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
        title: "02. NIGHT CIRCUIT - AFTERGLOW".into(),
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
    let mut stack = Vec::new();
    for panel in [Panel::Main, Panel::Eq, Panel::Playlist] {
        let frame = canvas.draw(&state, &view, panel);
        assert_eq!(frame.len(), WIDTH * HEIGHT);
        let title = &frame[6 * WIDTH + 118..6 * WIDTH + 157];
        assert!(title.iter().any(|&px| px != title[0]));
        stack.extend_from_slice(frame);
        view.shade[panel as usize] = true;
        assert_eq!(canvas.draw(&state, &view, panel).len(), WIDTH * 14);
        view.shade[panel as usize] = false;
    }
    if let Some(dir) = std::env::var_os("YARIXAMP_SNAPSHOT_DIR") {
        let zoom = 3;
        image::RgbImage::from_fn((WIDTH * zoom) as u32, (HEIGHT * zoom * 3) as u32, |x, y| {
            let [_, r, g, b] = stack[y as usize / zoom * WIDTH + x as usize / zoom].to_be_bytes();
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
    let skin = yarixamp_core::skin::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/Afterglow.wsz"),
    )
    .unwrap();
    let mut canvas = Canvas::new(skin);
    for remaining in [false, true] {
        view.remaining = remaining;
        let preview = canvas.draw(&state, &view, Panel::Main).to_vec();
        state.position = 61.;
        assert_eq!(preview, canvas.draw(&state, &view, Panel::Main));
        view.seek_preview = None;
        assert_ne!(preview, canvas.draw(&state, &view, Panel::Main));
        state.position = 109.5;
        assert_eq!(preview, canvas.draw(&state, &view, Panel::Main));
        view.preview_seek(129., grab);
    }
    assert_eq!(view.preview_seek(-1., grab), 0.);
    assert_eq!(view.preview_seek(300., grab), 1.);
    state.status = Status::Stopped;
    assert!(view.seek_grab(&state, 100.).is_none());
    state.status = Status::Playing;
    state.station = Some(("radio".into(), String::new()));
    assert!(view.seek_grab(&state, 100.).is_none());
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
    for height in [0, 29, 58, 580] {
        v.extra.1 = height;
        v.scroll.set(0);
        let old = canvas.draw(&state, &v, Panel::Playlist).to_vec();
        let area = v.playlist_area();
        for step in 1..=11 {
            let delta = winit::event::MouseScrollDelta::PixelDelta(
                winit::dpi::PhysicalPosition::new(0., -4.),
            );
            assert!(v.scroll.wheel(delta, 4., 11, 1, v.max_scroll()));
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
