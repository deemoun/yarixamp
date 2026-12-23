use std::{fs::File, path::Path};
use yarixamp_core::{
    bookmarks::{Bookmark, Candidate, Edit},
    metadata,
};

fn read(name: &str) -> metadata::Metadata {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures")
        .join(name);
    metadata::read(File::open(path).unwrap(), true)
        .unwrap_or_else(|| panic!("No metadata for {name}"))
}

#[test]
fn local_streams_and_mpeg_headers() {
    for (name, rate, channels) in [
        ("tone.mp3", 8000, 1),
        ("tone.mp2", 44100, 2),
        ("tone.flac", 8000, 1),
        ("tone.ogg", 44100, 2),
        ("tone.opus", 48000, 1),
        ("replaygain.m4a", 8000, 1),
        ("tone.au", 8000, 1),
        ("clip.mp4", 44100, 2),
    ] {
        let m = read(name);
        assert_eq!((m.sample_rate, m.channels), (rate, channels), "{name}");
        assert!(m.bitrate > 0 && (0.9..2.2).contains(&m.duration), "{name}");
    }
    let m = read("tone.mp3");
    assert_eq!(m.format, "MPEG 2.5 layer 3");
    assert_eq!(m.mpeg.unwrap().samples, 576);
    assert_eq!(read("tone.mp2").mpeg.unwrap().samples, 1152);
    for name in ["tone.mp3", "tone.flac"] {
        let m = read(name);
        assert_eq!(m.title_artist(), ("Test Tone".into(), "MacAmp".into()));
        assert!(m.frames.contains(&("TYER".into(), "2026".into())));
        assert!(m.frames.contains(&("TRCK".into(), "1".into())));
    }
    assert_eq!(read("tone.ogg").title_artist().0, "Ogg Title");
    assert_eq!(read("tone.opus").title_artist().1, "Opus Artist");
}

#[test]
fn midi_time_excludes_renderer_tail() {
    for name in ["tune.mid", "tune.rmi"] {
        assert_eq!(read(name).duration, 2.0);
    }
}

#[test]
fn bookmark_edits_keep_session_identity_and_order() {
    let entry = |id: &str, url: &str| Candidate {
        display: "Artist - Song".into(),
        bookmark: Bookmark {
            id: id.into(),
            title: "Song".into(),
            url: url.into(),
        },
    };
    let mut rows = vec![];
    let file = "file:///Music/a%20b.mp3";
    let radio = "https://example.invalid/stream";
    Edit::Add(vec![entry("1", file), entry("2", radio), entry("3", file)]).apply(&mut rows);
    Edit::Add(vec![entry("4", radio)]).apply(&mut rows);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].title, "Artist - Song");
    assert_eq!(rows[1].title, "Song");
    Edit::Update(entry("missing", file).bookmark).apply(&mut rows);
    let mut update = entry("2", radio).bookmark;
    update.title = "Radio".into();
    Edit::Update(update).apply(&mut rows);
    Edit::Remove(["1".into()].into_iter().collect()).apply(&mut rows);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "2");
    assert_eq!(rows[0].title, "Radio");
}

#[test]
fn tempo_change_and_invalid_headers() {
    let path = std::env::temp_dir().join(format!("yarixamp-timing-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    let file = path.join("sample");
    let probe = |bytes: &[u8]| {
        std::fs::write(&file, bytes).unwrap();
        metadata::read(File::open(&file).unwrap(), false)
    };
    // An embedded audio stream does not make an EBML container an MP3.
    let mut ebml = b"\x1a\x45\xdf\xa3".to_vec();
    ebml.extend_from_slice(include_bytes!("../../../scripts/fixtures/tone.mp3"));
    assert!(probe(&ebml).is_none());
    // Two quarter notes at 96 ticks per beat, first 120 BPM and then 60 BPM.
    let music =
        b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0b\x60\xff\x51\x03\x0f\x42\x40\x60\xff\x2f\0";
    assert_eq!(probe(music).unwrap().duration, 1.5);
    assert!(probe(b"RIFF\0\0\0\x20RMIDdata\xff\xff\xff\xff").is_none());
    assert!(probe(b".snd\0\0\0\x18").is_none());
    assert!(probe(b"ID3\x04\0\0\x7f\x7f\x7f\x7f").is_none());
    std::fs::remove_dir_all(path).unwrap();
}
