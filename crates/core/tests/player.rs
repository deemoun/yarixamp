use yarixamp_core::{
    playlist::{Format::*, *},
    queue, tags,
};

#[test]
fn extinf_and_encoding() {
    assert_eq!(
        parse_extinf("#EXTINF:2.5, Тест, two"),
        Some((2.5, "Тест, two"))
    );
    assert_eq!(parse_extinf("#EXTINF:1e400,Radio"), Some((0., "Radio")));
    assert_eq!(parse_extinf("file.mp3"), None);
    let list = parse(b"\xef\xbb\xbf#EXTINF:3,Name\rfile.mp3\rsecond.mp3", M3u);
    assert_eq!(list.entries[0].title, "Name");
    assert_eq!(list.entries[1].duration, 0.);
}

#[test]
fn round_trip() {
    let mut list = parse(b"[playlist]\nFile2=b\nFile1=a\nTitle1=A\nLength1=3", Pls);
    for format in [Pls, M3u] {
        let text = export(&list.entries, format, true).unwrap();
        let back = parse(text.as_bytes(), format);
        assert_eq!(back.entries[0].location, "a");
        assert_eq!(back.entries[0].duration, 3.);
        assert_eq!(back.entries[1].location, "b");
    }
    list.entries[0].location.push_str("\nextra");
    assert!(export(&list.entries, M3u, true).is_none());
}

#[test]
fn xspf() {
    let xml=br#"<playlist xmlns="http://xspf.org/ns/0/"><trackList><track><location>a</location><duration>2350</duration><title>A &amp; B</title></track></trackList></playlist>"#;
    let list = parse(xml, Xspf);
    assert_eq!(list.entries[0].duration, 2.35);
    assert_eq!(list.entries[0].title, "A & B");
    assert!(
        parse(
            b"<!DOCTYPE playlist [<!ENTITY e 'bad'>]><track><location>&e;</location></track>",
            Xspf
        )
        .entries
        .is_empty()
    );
}

#[test]
fn cue_boundaries() {
    let list=parse(b"FILE \"an album.flac\" WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 03:02:15",Cue);
    assert_eq!(list.files, ["an album.flac"]);
    assert_eq!(list.entries[0].end, Some(182.2));
    assert_eq!(list.entries[1].end, None);
    assert_eq!(cue_seconds("00:00:75"), None);
}

#[test]
fn navigation() {
    assert_eq!(queue::step(0, None, false, true, false), None);
    assert_eq!(queue::step(3, None, false, false, false), Some(0));
    assert_eq!(queue::step(3, Some(2), false, false, false), None);
    assert_eq!(queue::step(3, Some(2), false, true, false), Some(0));
    assert_eq!(queue::step(3, Some(0), true, true, false), Some(2));
    assert_eq!(queue::step(3, Some(0), true, true, true), Some(0));
    let mut order = [0, 1, 2, 3, 4];
    queue::shuffle(&mut order, 1., 123);
    order.sort();
    assert_eq!(order, [0, 1, 2, 3, 4]);
}

#[test]
fn id3v11() {
    let mut bytes = [0; 128];
    assert!(tags::id3v1(&bytes).is_none());
    bytes[..7].copy_from_slice(b"TAG\xd2\xe5\xf1\xf2");
    bytes[33..38].copy_from_slice(b"Bj\xf6rk");
    bytes[126] = 7;
    let tag = tags::id3v1(&bytes).unwrap();
    assert_eq!(tag.title, "Тест");
    assert_eq!(tag.artist, "Björk");
    assert_eq!(tag.track_number, 7);
}

#[cfg(feature = "local-playback")]
#[test]
fn local_playback() {
    use yarixamp_core::playback::add;
    let mut tracks = Vec::new();
    for input in [
        "https://example.org/song",
        "content://media/external/audio/media/42",
        "//server/share/song",
        r"\\server\share\song",
        "file://server/song",
    ] {
        assert!(add(&mut tracks, input.into()).is_err());
    }
    add(
        &mut tracks,
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/fixtures/tone.flac"
        )
        .into(),
    )
    .unwrap();
    let track = &mut tracks[0];
    assert!(track.display_name().ends_with("Test Tone"));
    track.title = "Playlist title".into();
    assert_eq!(track.display_name(), "Playlist title");
    assert_eq!(track.decode().unwrap().count(), 8000);
    track.start = 0.1;
    track.end = Some(0.3);
    let samples = track.decode().unwrap().count();
    assert_eq!(samples, 1600);
    use yarixamp_core::{
        playback::Session,
        player::{Event, Status},
    };
    let source = track.decode().unwrap();
    let (bus, mut output) = rodio::mixer::mixer(source.channels(), source.sample_rate());
    let mut session = Session::default();
    session.load_track(&bus, track, 0.).unwrap();
    let loaded = session.player().track();
    assert!((loaded.duration - 0.2).abs() < 0.00001);
    assert_eq!(session.player().poll_event(), Some(Event::Loaded(loaded)));
    assert_eq!(
        session.player().poll_event(),
        Some(Event::Status(Status::Playing))
    );
    track.path.set_file_name("missing-fixture.flac");
    assert!(session.load_track(&bus, track, 0.).is_err());
    assert_eq!(session.player().track(), loaded);
    assert_eq!(session.player().poll_event(), None);
    session.player().pause();
    assert_eq!(session.tick(0.), None);
    assert_eq!(session.player().status(), Status::Paused);
    session.player().play();
    assert_eq!(session.tick(0.), None);
    assert!(output.by_ref().take(2000).any(|sample| sample.abs() > 0.0));
    output.take(2000).count();
    assert_eq!(session.tick(0.), Some(0.));
    assert_eq!(session.player().status(), Status::Stopped);
    session.tick(0.);
    let events: Vec<_> = std::iter::from_fn(|| session.player().poll_event()).collect();
    assert_eq!(
        events,
        vec![
            Event::Status(Status::Paused),
            Event::Status(Status::Playing),
            Event::Finished {
                id: loaded.id,
                overlap: 0.
            },
            Event::Status(Status::Stopped)
        ]
    );
}

#[test]
fn batch_edits_preserve_source_order() {
    use queue::{Edit::*, edit};
    let mask = [0, 1, 1, 0, 1, 0];
    assert_eq!(edit(&mask, Remove).unwrap(), [0, 3, 5]);
    assert_eq!(edit(&mask, Crop).unwrap(), [1, 2, 4]);
    assert_eq!(edit(&mask, Move(6)).unwrap(), [0, 3, 5, 1, 2, 4]);
    assert_eq!(edit(&mask, Move(2)).unwrap(), [0, 1, 2, 4, 3, 5]);
    assert_eq!(edit(&mask, Up).unwrap(), [1, 2, 0, 4, 3, 5]);
    assert_eq!(edit(&mask, Down).unwrap(), [0, 3, 1, 2, 5, 4]);
    assert!(edit(&mask, Move(7)).is_none());
    assert!(edit(&mask[1..], Up).is_none());
    assert!(edit(&mask[..5], Down).is_none());
    assert!(edit(&[], Down).is_none());
}

#[test]
fn vorbis_comments_in_local_containers() {
    use yarixamp_core::vorbis;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures");
    for (file, title) in [
        ("tone.flac", "Test Tone"),
        ("tone.ogg", "Ogg Title"),
        ("tone.opus", "Opus Title"),
        ("replaygain.flac", "Test Tone"),
    ] {
        let tags = vorbis::read(std::fs::File::open(root.join(file)).unwrap()).unwrap();
        assert!(
            tags.iter()
                .any(|(key, value)| key == "TITLE" && value == title),
            "{file}"
        );
    }
    assert!(vorbis::read(std::io::Cursor::new(b"fLaC\x84\0\0\x08short")).is_none());
    assert!(vorbis::entries(&[0xff; 8]).is_empty());
}

#[test]
fn opus_comment_across_pages() {
    use yarixamp_core::vorbis;
    let mut packet = b"OpusTags".to_vec();
    packet.extend(235u32.to_le_bytes());
    packet.resize(247, b'x');
    packet.extend(2u32.to_le_bytes());
    for entry in ["title=A=B", "TITLE=Тест"] {
        packet.extend((entry.len() as u32).to_le_bytes());
        packet.extend(entry.as_bytes());
    }
    let mut pages = Vec::new();
    for (sizes, body) in [
        (&[1, 255][..], &packet[..255]),
        (&[(packet.len() - 255) as u8][..], &packet[255..]),
    ] {
        pages.extend(b"OggS");
        pages.extend([0; 22]);
        pages.push(sizes.len() as u8);
        pages.extend(sizes);
        if sizes.len() == 2 {
            pages.push(1);
        }
        pages.extend(body);
    }
    let tags = vorbis::read(std::io::Cursor::new(&pages)).unwrap();
    assert_eq!(
        tags,
        [
            ("TITLE".into(), "A=B".into()),
            ("TITLE".into(), "Тест".into())
        ]
    );
    pages.pop();
    assert!(vorbis::read(std::io::Cursor::new(pages)).is_none());
}

#[test]
fn insertion_sort_and_unique() {
    assert_eq!(queue::insertion(3, Some(1), 1, 2), Some((1, 3)));
    assert_eq!(queue::insertion(3, Some(1), 99, 2), Some((3, 1)));
    assert_eq!(queue::insertion(0, None, 5, 3), Some((0, 0)));
    assert_eq!(queue::insertion(usize::MAX, None, 0, 1), None);
    assert_eq!(queue::insertion(1, None, 0, 0), None);
    let keys = ["b", "a", "a", "c"];
    let mut order = [0; 4];
    queue::sort(&mut order, |a, b| keys[a].cmp(keys[b]));
    assert_eq!(order, [1, 2, 0, 3]);
    assert_eq!(
        queue::unique(&["a#t=0".into(), "a#t=1".into(), "a#t=0".into()]),
        [0, 1]
    );
}

#[test]
fn id3v2_versions_and_invalid_lengths() {
    for version in 2..=4 {
        let mut body = match version {
            2 => b"TT2\0\0\x05".to_vec(),
            _ => b"TIT2\0\0\0\x05\0\0".to_vec(),
        };
        body.extend(b"\x01\xff\xfe\x16\x04");
        let mut data = b"ID3".to_vec();
        data.extend([version, 0, 0, 0, 0, 0, body.len() as u8]);
        data.extend(body);
        assert_eq!(
            tags::id3v2(data.as_slice()).unwrap(),
            [("TIT2".into(), "Ж".into())]
        );
        data.pop();
        assert!(tags::id3v2(data.as_slice()).is_none());
    }
    assert!(tags::id3v2(&b"ID3\x03\0\0\0\0\0\x0aTIT2\xff\xff\xff\xff\0\0"[..]).is_none());
    assert!(tags::id3v2(&b"ID3\x04\0\0\xff\0\0\0"[..]).is_none());
    assert!(tags::id3v2(&b"ID3\x04\0\0\x7f\x7f\x7f\x7f"[..]).is_none());
}

#[cfg(feature = "local-playback")]
#[test]
fn picker_file_uses_owned_handle_and_latest_request() {
    use std::{io::Write, sync::atomic::AtomicBool};
    use yarixamp_core::playback::Session;

    let open = || {
        let mut file = tempfile::tempfile().unwrap();
        // No path to reopen. The decoder must also rewind the handle.
        file.write_all(include_bytes!("../../../scripts/fixtures/tone.flac"))
            .unwrap();
        file
    };
    let (bus, mut output) = rodio::mixer::mixer(2.try_into().unwrap(), 8000.try_into().unwrap());
    let mut session = Session::default();
    let active = &AtomicBool::new(false);
    assert!(session.prepare_file(open(), "flac")(&AtomicBool::new(true)).is_err());
    assert!(session.prepare_file(tempfile::tempfile().unwrap(), "flac")(active).is_err());
    let stale = session.prepare_file(open(), "flac");
    let ready =
        session.prepare_file_at(open(), std::time::Duration::from_millis(100), ".FLAC")(active)
            .unwrap();
    session.play_prepared(&bus, ready, 0.).unwrap();
    assert!((session.position() - 0.1).abs() < 0.001);
    assert!(
        session
            .play_prepared(&bus, stale(active).unwrap(), 0.)
            .is_err()
    );
    assert!(
        output
            .by_ref()
            .take(1024)
            .any(|sample| sample.abs() > 0.001)
    );
}

#[cfg(feature = "local-playback")]
#[test]
fn only_latest_prepared_track_can_start_on_its_own_player() {
    use yarixamp_core::playback::{Session, add};
    let mut tracks = Vec::new();
    add(
        &mut tracks,
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/fixtures/tone.flac"
        )
        .into(),
    )
    .unwrap();
    let track = tracks.pop().unwrap();
    let source = track.decode().unwrap();
    let (bus, mut output) = rodio::mixer::mixer(source.channels(), source.sample_rate());
    let mut session = Session::default();
    let other = Session::default();
    use std::sync::atomic::AtomicBool;
    let active = &AtomicBool::new(false);
    let foreign = other.prepare_track(track.clone());
    let slow = session.prepare_track(track.clone());
    assert!(
        session
            .play_prepared(&bus, foreign(active).unwrap(), 0.)
            .is_err()
    );
    let cancelled = session.prepare_track(track.clone());
    assert!(cancelled(&AtomicBool::new(true)).is_err());
    let latest = session.prepare_track(track);
    session
        .play_prepared(&bus, latest(active).unwrap(), 0.)
        .unwrap();
    let id = session.player().track().id;
    assert!(
        session
            .play_prepared(&bus, slow(active).unwrap(), 0.)
            .is_err()
    );
    assert_eq!(session.player().track().id, id);
    assert!(output.next().is_some());
    assert!(session.position() > 0.);
}

#[cfg(feature = "local-playback")]
#[test]
fn gapless_picker_files_preserve_the_boundary_and_independent_gain() {
    use rodio::Source;
    use std::sync::atomic::AtomicBool;
    use yarixamp_core::playback::Session;
    let open = || {
        std::fs::File::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/fixtures/tone.flac"
        ))
        .unwrap()
    };
    let source = yarixamp_core::audio::decode(open()).unwrap();
    let (bus, mut output) = rodio::mixer::mixer(source.channels(), source.sample_rate());
    let expected: Vec<_> = source.collect();
    let mut session = Session::default();
    let prepare =
        |session: &Session| session.prepare_file(open(), "flac")(&AtomicBool::new(false)).unwrap();
    session.play_prepared(&bus, prepare(&session), 0.).unwrap();
    let stale = prepare(&session);
    let second = prepare(&session);
    assert!(session.append_file(stale).is_some());
    second.set_gain_db(-6.020599913);
    assert!(session.append_file(second).is_none());
    // Give the bounded producers time to fill both blocks of the one-second fixture.
    std::thread::sleep(std::time::Duration::from_millis(25));
    assert_eq!(
        output.by_ref().take(expected.len()).collect::<Vec<_>>(),
        expected
    );
    for sample in expected.iter().take(64) {
        assert!((output.next().unwrap() - sample * 0.5).abs() < 1e-6);
    }
    assert_eq!(session.tick(0.), Some(0.));
    assert!(session.advance_file());
    assert_eq!(session.tick(0.), None);
}

#[cfg(feature = "local-playback")]
#[test]
fn gapless_cue_preserves_every_sample_and_adopts_once() {
    use yarixamp_core::{
        playback::{Session, add},
        player::Event,
    };
    let mut tracks = Vec::new();
    add(
        &mut tracks,
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/fixtures/tone.flac"
        )
        .into(),
    )
    .unwrap();
    let track = &mut tracks[0];
    let original = track.decode().unwrap();
    let (bus, mut output) = rodio::mixer::mixer(original.channels(), original.sample_rate());
    let expected: Vec<_> = original.collect();
    let mut session = Session::default();
    track.end = Some(0.5);
    session.load_track(&bus, track, 0.).unwrap();
    let first = session.player().track().id;
    track.start = 0.5;
    track.end = None;
    session.prepare_next(track).unwrap();
    session.prepare_next(track).unwrap();
    let boundary = expected.len() / 2 + 16;
    assert_eq!(
        output.by_ref().take(boundary).collect::<Vec<_>>(),
        expected[..boundary]
    );
    assert_eq!(session.tick(0.), Some(0.));
    session.load_track(&bus, track, 0.).unwrap();
    assert_ne!(session.player().track().id, first);
    assert_eq!(
        output
            .by_ref()
            .take(expected.len() - boundary)
            .collect::<Vec<_>>(),
        expected[boundary..]
    );
    output.next();
    assert_eq!(session.tick(0.), Some(0.));
    let finished = std::iter::from_fn(|| session.player().poll_event())
        .filter(|e| matches!(e, Event::Finished { .. }))
        .count();
    assert_eq!(finished, 2);
}

#[cfg(feature = "local-playback")]
#[test]
fn fades_follow_stereo_frames() {
    use yarixamp_core::playback::Session;
    let rate = 8000.try_into().unwrap();
    let channels = 2.try_into().unwrap();
    let (bus, output) = rodio::mixer::mixer(channels, rate);
    let mut session = Session::default();
    session.set_fades(0.25, 0.25);
    let source = rodio::buffer::SamplesBuffer::new(channels, rate, vec![1.; 16000]);
    session.load(&bus, Box::new(source), false, 0.).unwrap();
    let samples: Vec<_> = output.take(16000).collect();
    assert!(
        samples
            .as_chunks::<2>()
            .0
            .iter()
            .all(|pair| pair[0] == pair[1])
    );
    assert_eq!(
        (
            samples[0],
            samples[2000],
            samples[8000],
            samples[13999],
            samples[15999]
        ),
        (0., 0.5, 1., 0.5, 0.)
    );
}

#[cfg(feature = "local-playback")]
#[test]
fn deleting_preloaded_row_finishes_only_the_current_track() {
    use yarixamp_core::playback::{Session, add};
    let mut tracks = vec![];
    add(
        &mut tracks,
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/fixtures/tone.flac"
        )
        .into(),
    )
    .unwrap();
    let track = &mut tracks[0];
    track.end = Some(0.5);
    let expected = track.decode().unwrap();
    let (bus, mut output) = rodio::mixer::mixer(expected.channels(), expected.sample_rate());
    let mut session = Session::default();
    session.load_track(&bus, track, 0.).unwrap();
    session.prepare_next(track).unwrap();
    session.cancel_preload();
    let samples: Vec<_> = expected.collect();
    assert_eq!(
        output.by_ref().take(samples.len()).collect::<Vec<_>>(),
        samples
    );
    assert!(output.take(512).all(|s| s == 0.));
    assert_eq!(session.tick(0.), Some(0.));
}

#[cfg(feature = "local-playback")]
#[test]
fn surround_files_reach_stereo_in_speaker_order() {
    use yarixamp_core::playback::{Session, Track};
    let dir = tempfile::tempdir().unwrap();
    for channels in [6u16, 8] {
        let mut track = Track {
            path: dir.path().join("speakers.wav"),
            start: 0.,
            end: None,
            title: String::new(),
            artist: String::new(),
        };
        // Each speaker plays alone for 100 ms, followed by all speakers at full scale.
        let mut writer = hound::WavWriter::create(
            &track.path,
            hound::WavSpec {
                channels,
                sample_rate: 48000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for slot in 0..=channels {
            for i in 0..4800 {
                let tone = (16000. * (std::f32::consts::TAU * i as f32 / 600.).sin()) as i16;
                for ch in 0..channels {
                    writer
                        .write_sample(if slot == channels {
                            i16::MIN
                        } else if ch == slot {
                            tone
                        } else {
                            0
                        })
                        .unwrap();
                }
            }
        }
        writer.finalize().unwrap();
        let wav = track.path.clone();
        let mut paths = vec![wav.clone()];
        if let Some(ffmpeg) = std::env::var_os("YARIXAMP_TEST_FFMPEG") {
            let layout = if channels == 6 { "5.1" } else { "7.1" };
            for (ext, codec) in [
                ("flac", "flac"),
                ("opus", "libopus"),
                ("m4a", "alac"),
                #[cfg(target_os = "macos")]
                ("aac.m4a", "aac"),
                ("f32.wav", "pcm_f32le"),
            ] {
                let path = wav.with_extension(ext);
                let layout = if codec == "alac" && channels == 8 {
                    "7.1(wide)"
                } else {
                    layout
                };
                let status = std::process::Command::new(&ffmpeg)
                    .args([
                        "-nostdin",
                        "-v",
                        "error",
                        "-y",
                        "-channel_layout",
                        layout,
                        "-i",
                    ])
                    .arg(&wav)
                    .args(["-c:a", codec, "-channel_layout", layout])
                    .arg(&path)
                    .status()
                    .unwrap();
                assert!(status.success(), "Failed to generate {layout} {codec}");
                paths.push(path);
            }
        }
        for path in paths {
            track.path = path;
            let (bus, output) =
                rodio::mixer::mixer(2.try_into().unwrap(), 48000.try_into().unwrap());
            let mut session = Session::default();
            session.load_track(&bus, &track, 0.).unwrap();
            let pcm: Vec<_> = output.take((channels as usize + 1) * 9600).collect();
            eprintln!(
                "{} channels {:?}: {} samples",
                channels,
                track.path,
                pcm.len()
            );
            assert_eq!(pcm.len(), (channels as usize + 1) * 9600);
            assert!(pcm.iter().all(|v| v.is_finite() && v.abs() <= 1.));
            let loud = &pcm[channels as usize * 9600 + 2400..][..4800];
            assert!(
                loud.iter().any(|v| v.abs() > 0.3),
                "{:?}: missing final frame block",
                track.path
            );
            for ch in 0..channels as usize {
                let slot = &pcm[ch * 9600 + 2400..ch * 9600 + 7200];
                let peaks = [0, 1].map(|side| {
                    slot.iter()
                        .skip(side)
                        .step_by(2)
                        .map(|v| v.abs())
                        .fold(0., f32::max)
                });
                let expected = match ch {
                    2 | 3 => [true, true],
                    0 | 4 | 6 => [true, false],
                    _ => [false, true],
                };
                assert_eq!(
                    peaks.map(|v| v > 0.03),
                    expected,
                    "{:?} channel {ch}: {peaks:?}",
                    track.path
                );
            }
        }
    }
}

#[cfg(feature = "local-playback")]
#[test]
fn picker_cue_ranges_keep_pcm_and_resume_relative_to_track() {
    use rodio::Source;
    use std::io::Write;
    use std::{sync::atomic::AtomicBool, time::Duration};
    use yarixamp_core::playback::Session;
    let bytes = include_bytes!("../../../scripts/fixtures/tone.flac");
    let source = yarixamp_core::audio::decode(
        std::fs::File::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/fixtures/tone.flac"
        ))
        .unwrap(),
    )
    .unwrap();
    // An album re-encoded without updating its seek points still has valid audio.
    let open = || {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&bytes[..42]).unwrap();
        file.write_all(&[3, 0, 0, 18]).unwrap();
        file.write_all(&0u64.to_be_bytes()).unwrap();
        file.write_all(&999999u64.to_be_bytes()).unwrap();
        file.write_all(&512u16.to_be_bytes()).unwrap();
        file.write_all(&bytes[42..]).unwrap();
        file
    };
    let (bus, mut output) = rodio::mixer::mixer(source.channels(), source.sample_rate());
    let expected: Vec<_> = source.collect();
    let mut s = Session::default();
    let active = &AtomicBool::new(false);
    let boundary = Duration::from_secs_f64(30. / 75.);
    let zero = Duration::ZERO;
    assert!(s.prepare_file_range(open(), zero, "flac", boundary, Some(zero))(active).is_err());
    let a = s.prepare_file_range(open(), zero, "flac", zero, Some(boundary))(active).unwrap();
    s.play_prepared(&bus, a, 0.).unwrap();
    let b = s.prepare_file_range(open(), zero, "flac", boundary, None)(active).unwrap();
    assert!(s.append_file(b).is_none());
    std::thread::sleep(Duration::from_millis(25));
    let actual = output.by_ref().take(expected.len()).collect::<Vec<_>>();
    assert_eq!(actual.iter().zip(&expected).position(|(x, y)| x != y), None);
    assert_eq!(actual.len(), expected.len());
    let ready = s.prepare_file_range(
        open(),
        Duration::from_millis(100),
        "flac",
        boundary,
        Some(Duration::from_millis(800)),
    )(active)
    .unwrap();
    s.play_prepared(&bus, ready, 0.).unwrap();
    assert!((s.position() - 0.1).abs() < 0.001);
    assert!((s.player().duration() - 0.4).abs() < 0.001);
}

#[cfg(feature = "local-playback")]
#[test]
fn direct_wav_keeps_native_rate_and_integer_samples() {
    use yarixamp_core::playback::{Session, Track};
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::default();
    session.set_bit_perfect(true);
    session.set_output_channels(2.try_into().unwrap());
    session.player().set_volume(1.);
    for (sample_rate, bits) in [(44100, 16), (96000, 24), (48000, 24), (192000, 24)] {
        let track = Track {
            path: dir.path().join(format!("{sample_rate}.wav")),
            start: 0.,
            end: None,
            title: String::new(),
            artist: String::new(),
        };
        let mut wav = hound::WavWriter::create(
            &track.path,
            hound::WavSpec {
                channels: 2,
                sample_rate,
                bits_per_sample: bits,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        let scale = 1i32 << (bits - 1);
        let samples = [-scale, scale - 1, 1, -1, 12345, -5432].repeat(2048);
        for &sample in &samples {
            wav.write_sample(sample).unwrap();
        }
        wav.finalize().unwrap();
        let mut files = vec![track];
        if let Some(ffmpeg) = std::env::var_os("YARIXAMP_TEST_FFMPEG") {
            let mut flac = files[0].clone();
            flac.path.set_extension("flac");
            assert!(
                std::process::Command::new(ffmpeg)
                    .args(["-v", "error", "-nostdin", "-i"])
                    .arg(&files[0].path)
                    .arg(&flac.path)
                    .status()
                    .unwrap()
                    .success()
            );
            files.push(flac);
        }
        for track in files {
            let ready =
                session.prepare_track(track)(&std::sync::atomic::AtomicBool::new(false)).unwrap();
            let (channels, rate) = ready.format();
            assert_eq!((channels.get(), rate.get()), (2, sample_rate));
            let (bus, mut source) = rodio::mixer::mixer(channels, rate);
            session.set_output_channels(channels);
            ready.set_gain_db(-9.);
            session.play_prepared(&bus, ready, 0.).unwrap();
            for &sample in &samples {
                assert_eq!(source.next(), Some(sample as f32 / scale as f32));
            }
        }
    }
}

#[cfg(feature = "local-playback")]
#[test]
#[ignore = "Requires the two-hour stereo FLAC described in PERFORMANCE.md"]
fn long_flac_playback() {
    use yarixamp_core::playback::{Session, add};
    let mut tracks = Vec::new();
    add(&mut tracks, std::env::var("YARIXAMP_LONG_FLAC").unwrap()).unwrap();
    let mut session = Session::default();
    session.set_bit_perfect(true);
    session.set_output_channels(2.try_into().unwrap());
    session.player().set_volume(1.);
    let (bus, mut output) = rodio::mixer::mixer(2.try_into().unwrap(), 44100.try_into().unwrap());
    session.load_track(&bus, &tracks[0], 0.).unwrap();
    for second in 1..=7200 {
        for frame in 0..44100 {
            assert_eq!(
                (output.next(), output.next()),
                (Some(0.125), Some(-0.125)),
                "second {second}, frame {frame}"
            );
        }
        assert!((session.position() - f64::from(second)).abs() < 0.004);
        assert_eq!(session.tick(0.), None);
        while session.player().poll_event().is_some() {}
    }
    output.next();
    assert_eq!(session.tick(0.), Some(0.));
}
