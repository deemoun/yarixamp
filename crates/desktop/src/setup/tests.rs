use super::*;

#[test]
fn controls_and_preview() {
    let mut s = Sound::default();
    for i in 1..Y.len() {
        for limit in [range(i).0, range(i).1] {
            s = set(s, i, limit);
            assert_eq!(value(s, i), limit);
            assert!(s.valid());
        }
    }
    let state = State {
        output_hz: Some(192000),
        sound: Sound {
            speed_percent: 115,
            pitch_semitones: -2,
            reverb_percent: 24,
            room: 4,
            fade_in: 1.2,
            fade_out: 3.,
            crossfade: 5.,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut setup = Setup::default();
    setup.outputs(Ok(vec![("1".into(), "Test output".into())]), &state);
    assert!(setup.selected_id().is_none());
    setup.selected = 1;
    assert_eq!(setup.selected_id().as_deref(), Some("1"));
    setup.outputs(Ok(vec![]), &state);
    assert!(setup.selected_id().is_none());
    let Some(font) = controls::font() else { return };
    let theme = Canvas::preview().theme;

    for (page, name) in [
        "general",
        "audio",
        "radio",
        #[cfg(target_os = "macos")]
        "video",
        "display",
        "playback",
        #[cfg(any(windows, target_os = "linux"))]
        "file-types",
        #[cfg(any(windows, target_os = "linux"))]
        "midi-lists",
        #[cfg(target_os = "macos")]
        "library-options",
        #[cfg(target_os = "macos")]
        "interface",
        #[cfg(target_os = "macos")]
        "bookmarks",
        #[cfg(target_os = "macos")]
        "radio-filters",
        #[cfg(not(target_os = "macos"))]
        "plugins",
        "catalog",
    ]
    .iter()
    .enumerate()
    {
        setup.page = page;
        if page == 2 {
            setup.radio.edit("Рок");
            setup.radio.caret.tick(std::time::Instant::now(), true);
        }
        crate::controls::panel_preview(
            &format!("desktop-{name}"),
            theme,
            &font,
            WIDTH,
            HEIGHT,
            |p| {
                setup.render(p, &state, &View::default(), 1.5);
                assert!(p.pixels.contains(&theme.accent));
            },
        );
    }
}
