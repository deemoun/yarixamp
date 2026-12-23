use super::*;
use std::{io::Write, net::TcpListener};
use yarixamp_core::tag_edit::Edit;

fn disc() -> Result<(tempfile::TempDir, Disc)> {
    let root = tempfile::tempdir()?;
    let dir = root.path();
    fs::write(
        dir.join(".TOC.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
    <plist version="1.0"><dict><key>Format 0x02 TOC Data</key><data>AAAA</data><key>Sessions</key><array>
    <dict><key>Session Number</key><integer>1</integer><key>Leadout Block</key><integer>150</integer>
    <key>Track Array</key><array>
    <dict><key>Point</key><integer>2</integer><key>Start Block</key><integer>75</integer></dict>
    <dict><key>Point</key><integer>1</integer><key>Start Block</key><integer>0</integer><key>Data</key><false/></dict>
    </array></dict>
    <dict><key>Session Number</key><integer>2</integer><key>Leadout Block</key><integer>8000</integer>
    <key>Track Array</key><array><dict><key>Point</key><integer>3</integer><key>Start Block</key><integer>5000</integer><key>Data</key><true/></dict></array></dict>
    </array></dict></plist>"#,
    )?;
    let mut source = super::super::tests::fixture(dir);
    source.start = 0.;
    source.end = None;
    let aiff = dir.join("01 Audio Track.aiff");
    disk::encode(
        source.decode()?,
        &aiff,
        "aiff",
        256,
        &AtomicBool::new(false),
    )?;
    fs::copy(&aiff, dir.join("2 Song.AIFF"))?;
    let mut cd = Disc::read(dir.into())?;
    cd.artist = "Air".into();
    cd.album = "Moon Safari".into();
    cd.year = "1998".into();
    for song in &mut cd.songs {
        song.track.artist = cd.artist.clone()
    }
    Ok((root, cd))
}
fn options() -> Options {
    Options {
        pattern: "<Artist> - <Album>/<#> - <Title>".into(),
        playlist: "<Album>".into(),
        tags: true,
        library: true,
        collection: true,
        m3u: true,
        extended: true,
        pls: true,
    }
}

#[test]
fn disc_id_and_playback() -> Result<()> {
    assert_eq!(
        identity(
            1,
            10,
            197363,
            &[
                150, 32344, 54804, 75002, 91984, 111389, 123113, 141227, 157807, 183275
            ]
        ),
        "0x8vKwUf5D5BZmJpUrvw.hB02js-"
    );
    let (root, cd) = disc()?;
    assert_eq!(cd.toc, "1+2+300+150+225");
    assert_eq!(cd.rows().len(), 2);
    for row in cd.rows() {
        assert_eq!(row.duration, 1.);
        assert_eq!(row.track.decode()?.count(), 88200);
    }
    let toc = root.path().join(".TOC.plist");
    let data = fs::read_to_string(&toc)?;
    for bad in ["-1", "0", "2147483647", "99999999999999999999"] {
        fs::write(&toc, data.replace(">150<", &format!(">{bad}<")))?;
        assert!(!cd.current());
    }
    Ok(())
}

#[test]
fn explicit_lookup() -> Result<()> {
    let (_root, mut cd) = disc()?;
    let socket = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}", socket.local_addr()?);
    let id = cd.id.clone();
    let server = thread::spawn(move || {
        let (mut stream, _) = socket.accept().unwrap();
        let mut buf = [0; 2048];
        let n = stream.read(&mut buf).unwrap();
        assert!(
            String::from_utf8_lossy(&buf[..n])
                .starts_with(&format!("GET /{id}?toc=1+2+300+150+225&"))
        );
        let json=serde_json::json!({"releases":[{"title":"Test","date":"2001-03","media":[{"discs":[{"id":id}],"tracks":[{"position":2,"title":"All I Need","artist-credit":[{"name":"Air","joinphrase":" feat. "},{"name":"Beth Hirsch"}]}]}]}]}).to_string();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            json.len(),
            json
        )
        .unwrap();
    });
    cd.lookup(&url)?;
    server.join().unwrap();
    assert_eq!(cd.year, "2001");
    assert_eq!(cd.songs[1].track.artist, "Air feat. Beth Hirsch");
    Ok(())
}
fn verify(codecs: &[&'static str]) -> Result<()> {
    let (_root, cd) = disc()?;
    for &codec in codecs {
        let dest = tempfile::tempdir()?;
        let output = Output {
            folder: dest.path().into(),
            codec,
            kbps: 192,
        };
        let mut files = vec![];
        let summary = cd.rip(&options(), &output, 2, &AtomicBool::new(false), |msg| {
            if let Message::Ripped(paths, name) = msg {
                assert_eq!(name.as_deref(), Some("Air - Moon Safari"));
                files = paths
            }
        })?;
        assert_eq!(files.len(), 2, "{codec} {summary}");
        let folder = dest.path().join("Air - Moon Safari");
        assert!(fs::read_to_string(folder.join("Moon Safari.m3u"))?.contains("./01 - Track 1."));
        assert!(fs::read_to_string(folder.join("Moon Safari.pls"))?.contains("NumberOfEntries=2"));
        for (song, path) in cd.songs.iter().zip(files) {
            let edit = Edit::open(&path)?;
            assert_eq!(edit.values[2], "Moon Safari");
            assert_eq!(edit.values[5], song.number.to_string());
            if !matches!(codec, "aac" | "ogg" | "mp3") {
                let actual = Track {
                    path,
                    ..song.track.clone()
                }
                .decode()?
                .collect::<Vec<_>>();
                assert!(actual == song.track.decode()?.collect::<Vec<_>>());
            }
        }
    }
    Ok(())
}
#[test]
fn native_rip() -> Result<()> {
    verify(&["flac", "alac", "aac", "wav", "aiff"])
}
#[test]
#[ignore = "Requires signed offline helpers and FFmpeg"]
fn sandboxed_rip() -> Result<()> {
    verify(&["ogg", "mp3"])
}
#[test]
fn partial_cancel_and_paths() -> Result<()> {
    let (_root, mut cd) = disc()?;
    let dest = tempfile::tempdir()?;
    let output = Output {
        folder: dest.path().into(),
        codec: "wav",
        kbps: 256,
    };
    let mut opts = options();
    cd.album = "..".into();
    fs::OpenOptions::new()
        .write(true)
        .open(&cd.songs[0].track.path)?
        .set_len(15000)?;
    let run = |opts: &Options, stop| cd.rip(opts, &output, 2, &AtomicBool::new(stop), |_| {});
    assert!(run(&opts, true)?.starts_with("Canceled"));
    assert!(run(&opts, false)?.contains("Saved 1 of 2"));
    let folder = dest.path().join("Air - Audio CD");
    assert_eq!(fs::read_dir(&folder)?.count(), 1);
    run(&opts, false)?;
    assert!(folder.join("02 - Track 2 (2).wav").exists());
    opts.pattern = "../<#>".into();
    assert!(run(&opts, false)?.contains("Saved 0"));
    let other = tempfile::tempdir()?;
    std::os::unix::fs::symlink(other.path(), dest.path().join("link"))?;
    opts.pattern = "link/<Title>".into();
    assert!(run(&opts, false)?.contains("Saved 0"));
    assert_eq!(fs::read_dir(other.path())?.count(), 0);
    Ok(())
}

#[test]
fn selected_tracks_and_playlist_template() -> Result<()> {
    let (_root, mut cd) = disc()?;
    let dest = tempfile::tempdir()?;
    let output = Output {
        folder: dest.path().into(),
        codec: "flac",
        kbps: 256,
    };
    let mut opts = options();
    opts.playlist = "Lists/<year> - <Album>".into();
    opts.extended = false;
    let stop = AtomicBool::new(false);
    let mut imported = 0;
    cd.rip(&opts, &output, 2, &stop, |_| {})?;
    let playlist = fs::read_to_string(dest.path().join("Lists/1998 - Moon Safari.m3u"))?;
    assert!(playlist.starts_with("../Air - Moon Safari/01 - Track 1.flac"));
    cd.songs.remove(0);
    cd.rip(&opts, &output, 2, &stop, |e| {
        if let Message::Ripped(paths, name) = e {
            imported = paths.len();
            assert!(name.is_none());
            assert!(paths[0].ends_with("02 - Track 2 (2).flac"));
        }
    })?;
    assert_eq!(imported, 1);
    assert_eq!(fs::read_dir(dest.path().join("Lists"))?.count(), 2);
    Ok(())
}

#[test]
fn aac_bitrate_changes_size() -> Result<()> {
    let (_root, cd) = disc()?;
    let dest = tempfile::tempdir()?;
    let size = |kbps| -> Result<u64> {
        let out = Output {
            folder: dest.path().into(),
            codec: "aac",
            kbps,
        };
        Ok(out
            .write(
                &cd.songs[0].track,
                &AtomicBool::new(false),
                Path::new("unused"),
            )?
            .metadata()?
            .len())
    };
    assert!(size(320)? > size(128)?);
    Ok(())
}
