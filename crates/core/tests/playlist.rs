use yarixamp_core::{
    playlist::{Format::*, cue_seconds, export, parse},
    queue::{self, Edit::*},
};

#[test]
fn extended_titles_and_finite_durations() {
    let text = "#EXTINF:12.5, Björk, live 🎵\na.mp3\n#EXTINF:inf, Radio\nb.mp3\n#EXTINF:42\nc.mp3";
    let mut rows = parse(text.as_bytes(), M3u).entries;
    assert_eq!(
        rows.iter().map(|r| r.duration).collect::<Vec<_>>(),
        [12.5, 0., 42.]
    );
    assert_eq!(rows[0].title, "Björk, live 🎵");
    for kind in [M3u, Pls] {
        let text = export(&rows, kind, true).unwrap();
        let back = parse(text.as_bytes(), kind).entries;
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].title, rows[0].title);
        assert_eq!(back[1].duration, 0.);
        assert_eq!(back[2].location, "c.mp3");
    }
    rows[0].location.push_str("\nother.mp3");
    for kind in [M3u, Pls] {
        assert!(export(&rows, kind, true).is_none());
    }
}

#[test]
fn cue_frames_and_invalid_numbers() {
    assert_eq!(cue_seconds("01:02:15"), Some(62.2));
    for bad in [
        "0:60:00",
        "00:00:75",
        "-1:00:00",
        "00:00:00:00",
        "99999999999999999999999:1:1",
    ] {
        assert_eq!(cue_seconds(bad), None);
    }
    let text=b"FILE \"a.flac\" WAVE\n TRACK 01 AUDIO\n INDEX 01 00:00:00\n TRACK 02 AUDIO\n INDEX 01 01:02:15";
    let rows = parse(text, Cue).entries;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].end, Some(62.2));
    assert_eq!(rows[1].start, rows[0].end);
}
#[test]
fn large_edits_keep_original_indices() {
    let mut selected = vec![0; 100_000];
    selected[1..4].fill(1);
    selected[99_999] = 1;
    assert_eq!(queue::edit(&selected, Crop).unwrap(), [1, 2, 3, 99_999]);
    let rest = queue::edit(&selected, Remove).unwrap();
    assert_eq!(rest.len(), 99_996);
    assert_eq!(rest[..2], [0, 4]);
    let moved = queue::edit(&selected, Move(0)).unwrap();
    assert_eq!(moved[..5], [1, 2, 3, 99_999, 0]);
    let mut sorted = moved;
    queue::shuffle(&mut sorted, 1., 42);
    sorted.sort_unstable();
    assert!(sorted.into_iter().eq(0..100_000));
}

#[test]
fn legacy_m3u_and_vlc_xspf_keep_cyrillic_titles() {
    let (bytes, _, _) = encoding_rs::WINDOWS_1251.encode("#EXTINF:245,Кино - Звезда\r\nsong.mp3");
    let xml = r#"<playlist xmlns="http://xspf.org/ns/0/"><trackList>
        <track><location>mp3/%232%20song.mp3</location><title>Звезда</title>
        <creator>Кино</creator><duration>245000</duration></track>
        </trackList></playlist>"#;
    let m3u = parse(&bytes, M3u);
    let xspf = parse(xml.as_bytes(), Xspf);
    assert_eq!(m3u.entries[0].title, "Кино - Звезда");
    assert_eq!(xspf.entries[0].title, m3u.entries[0].title);
    assert_eq!(xspf.entries[0].duration, m3u.entries[0].duration);
    assert_eq!(xspf.entries[0].location, "mp3/%232%20song.mp3");
}
