use super::*;
use std::fs;

fn wave(path: &Path) -> Result<()> {
    let mut wav=b"RIFF\x24\x01\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x40\x1f\x00\x00\x80\x3e\x00\x00\x02\x00\x10\x00data\x00\x01\x00\x00".to_vec();
    wav.resize(300, 0);
    fs::write(path, wav)?;
    Ok(())
}

#[test]
fn local_movies_are_read_only_and_indexed_as_video() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures");
    for (name, ext) in [
        ("open-dual.mp4", "MP4"),
        ("open-dual.mov", "mov"),
        ("open-dual.mp4", "m4v"),
    ] {
        let path = tmp.path().join(format!("movie.{ext}"));
        fs::copy(fixtures.join(name), &path)?;
        let file = scan::File {
            path: path.to_str().unwrap().into(),
            modified: None,
            changed: true,
        };
        assert!(read_item(&file).unwrap().is_video);
        assert!(!list::can_preload(&path));
    }
    let rows = list::load(vec![tmp.path().to_owned()])?;
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert!(list::write_tags(&row).is_err());
        #[cfg(not(target_os = "macos"))]
        {
            let mut source = row.track.decode()?;
            assert!((source.total_duration().unwrap().as_secs_f64() - 2.).abs() < 0.06);
            source.try_seek(std::time::Duration::from_secs(1))?;
            assert!(source.next().is_some());
        }
    }
    Ok(())
}

#[test]
fn scan_relocate_search_and_forget() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let base = tmp.path().join("portable");
    let dir = base.join("Music");
    let sub = dir.join("Disc 1");
    fs::create_dir_all(&sub)?;
    wave(&sub.join("Зима.wav"))?;
    wave(&dir.join("Another.wav"))?;
    wave(&dir.join(".hidden.wav"))?;
    let run = |base: &Path, job| {
        update(
            &base.join("library.sqlite"),
            Some(base),
            job,
            &AtomicBool::new(false),
            |_| {},
        )
        .map(|(d, _)| d)
    };
    let data = run(&base, Job::Scan(vec![dir.clone()]))?;
    assert_eq!(data.items.len(), 2);
    let data = run(&base, Job::Scan(vec![sub.clone()]))?;
    assert_eq!(data.items.len(), 2);
    let raw = Library::open(&base.join("library.sqlite"))?.load()?;
    assert!(raw.items.iter().all(|i| Path::new(&i.url).is_relative()));
    let mut f = Filter {
        search: "зИмА".into(),
        ..Default::default()
    };
    let found = f.results(&data)?;
    assert_eq!(found.len(), 1);
    f.search = "?title HAS зима AND length < 10".into();
    assert_eq!(f.results(&data)?, found);
    let save = |q: String| {
        Job::Save(SavedView {
            id: String::new(),
            name: "Winter".into(),
            query: q,
            artist_album_browser: true,
        })
    };
    run(&base, save(f.search.clone()))?;
    assert!(run(&base, save("?year >".into())).is_err());
    let moved = tmp.path().join("moved");
    fs::rename(&base, &moved)?;
    let data = run(&moved, Job::Open)?;
    let mut view = data
        .views
        .iter()
        .find(|v| v.name == "Winter")
        .unwrap()
        .clone();
    assert_eq!(view.query, f.search);
    f.view = Some(view.id.clone());
    f.search.clear();
    assert_eq!(f.results(&data)?, found);
    f.search = "another".into();
    assert!(f.results(&data)?.is_empty());
    f.search.clear();
    view.name = "Summer".into();
    view.query = "another".into();
    let changed = run(&moved, Job::Save(view.clone()))?;
    assert_ne!(f.results(&changed)?, found);
    assert_eq!(f.active(&changed).unwrap().name, "Summer");
    assert!(
        f.active(run(&moved, Job::Delete(view.id))?.as_ref())
            .is_none()
    );
    let mut b = Browser {
        hits: f.results(&data)?,
        data,
        selected: [0].into(),
        ..Default::default()
    };
    let row = b.tracks(false)[0].clone();
    assert_eq!(row.track.path, moved.join("Music/Disc 1/Зима.wav"));
    assert_ne!(row.id, b.tracks(false)[0].id);
    b.hits = vec![1, 0, 1];
    b.selected = [1, 2].into();
    let selected = b.tracks(false);
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[0].track.path, Path::new(&b.data.items[0].url));
    assert_eq!(selected[1].track.path, Path::new(&b.data.items[1].url));
    assert_eq!(b.tracks(true).len(), 3);
    let data = run(&moved, Job::Forget(text(&moved.join("Music"))?))?;
    assert_eq!(data.items.len(), 1);
    assert!(moved.join("Music/Another.wav").exists());
    fs::rename(moved.join("Music"), moved.join("offline"))?;
    assert_eq!(run(&moved, Job::Scan(vec![]))?.items.len(), 1);
    fs::rename(moved.join("offline"), moved.join("Music"))?;
    fs::remove_file(&row.track.path)?;
    assert!(run(&moved, Job::Scan(vec![]))?.items.is_empty());
    Ok(())
}

#[test]
fn cancellation_and_unsafe_paths_leave_database_intact() -> Result<()> {
    let root = tempfile::tempdir()?;
    let db = root.path().join("library.sqlite");
    wave(&root.path().join("track.wav"))?;
    let cancel = AtomicBool::new(false);
    assert!(
        update(
            &db,
            None,
            Job::Scan(vec![root.path().into()]),
            &cancel,
            |_| cancel.store(true, Ordering::Relaxed)
        )
        .is_err()
    );
    let mut library = Library::open(&db)?;
    assert!(library.load()?.items.is_empty());
    let mut data = Snapshot::default();
    data.folders.push("https://example.invalid/tracks".into());
    library.save(&data)?;
    assert!(update(&db, None, Job::Open, &AtomicBool::new(false), |_| {}).is_err());
    assert_eq!(library.load()?.folders, data.folders);
    Ok(())
}

#[test]
fn rescan_updates_tags_without_duplicate_rows() -> Result<()> {
    let root = tempfile::tempdir()?;
    let db = root.path().join("library.sqlite");
    let path = root.path().join("first.wav");
    wave(&path)?;
    wave(&root.path().join("second.wav"))?;
    std::fs::File::options()
        .write(true)
        .open(&path)?
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000))?;
    let run = |job| update(&db, None, job, &AtomicBool::new(false), |_| {}).map(|(d, _)| d);
    run(Job::Scan(vec![root.path().into()]))?;
    let mut row = (*list::load(vec![path.clone()])?[0]).clone();
    row.track.title = "New title".into();
    row.track.artist = "Тест".into();
    list::write_tags(&row)?;
    let data = run(Job::Scan(vec![]))?;
    assert_eq!(data.items.len(), 2);
    let mut filter = Filter {
        search: "ТЕСТ title".into(),
        ..Default::default()
    };
    let hits = filter.results(&data)?;
    assert_eq!(hits.len(), 1);
    assert_eq!(Path::new(&data.items[hits[0]].url), path);
    filter.search.clear();
    filter.column = 1;
    let asc = filter.results(&data)?;
    filter.reverse = true;
    let desc = filter.results(&data)?;
    assert_eq!(asc[0], desc[1]);
    assert_eq!(asc[1], desc[0]);
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn tag_refresh_updates_only_indexed_file_and_search() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("song.flac");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/tone.flac"),
        &path,
    )?;
    let db = root.path().join("library.sqlite");
    let run =
        |job| update(&db, Some(root.path()), job, &AtomicBool::new(false), |_| {}).map(|(s, _)| s);
    run(Job::Scan(vec![root.path().into()]))?;
    let initial = run(Job::Save(SavedView {
        id: String::new(),
        name: "Live jazz".into(),
        query: "?genre HAS jazz AND year = 1997".into(),
        artist_album_browser: true,
    }))?;
    let mut smart = Filter {
        view: Some(
            initial
                .views
                .iter()
                .find(|v| v.name == "Live jazz")
                .unwrap()
                .id
                .clone(),
        ),
        ..Default::default()
    };
    assert!(smart.results(&initial)?.is_empty());
    let mut edit = yarixamp_core::tag_edit::Edit::open(&path)?;
    for (n, text) in [
        (0, "Changed"),
        (2, "Новый альбом"),
        (4, "1997-07-11"),
        (5, "8"),
        (9, "Jazz"),
        (11, "Live"),
    ] {
        edit.values[n] = text.into();
    }
    edit.save(|tmp| crate::file_info::verify(&path, tmp))?;
    let other = root.path().join("new.wav");
    wave(&other)?;
    run(Job::Refresh(vec![path, other]))?;
    let data = run(Job::Open)?;
    assert_eq!(data.items.len(), 1);
    assert_eq!(smart.results(&data)?, [0]);
    smart.album = Some("Новый альбом".into());
    assert_eq!(smart.results(&data)?, [0]);
    smart.artist = Some("Other".into());
    assert!(smart.results(&data)?.is_empty());
    let item = &data.items[0];
    assert_eq!(
        (
            &*item.title,
            &*item.album,
            &*item.year,
            item.track_number,
            &*item.genre,
            &*item.comment
        ),
        ("Changed", "Новый альбом", "1997", 8, "Jazz", "Live")
    );
    assert_eq!(
        Filter {
            search: "новый".into(),
            ..Default::default()
        }
        .results(&data)?,
        [0]
    );
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn cd_playlist_keeps_disc_order_and_only_imports_ripped_tracks() -> Result<()> {
    let root = tempfile::tempdir()?;
    let db = root.path().join("library.sqlite");
    let apply =
        |job| update(&db, Some(root.path()), job, &AtomicBool::new(false), |_| {}).map(|(d, _)| d);
    let track = |name: &str| root.path().join(name);
    for name in ["B.wav", "A.wav", "unrelated.wav"] {
        wave(&track(name))?
    }
    apply(Job::Ripped(
        vec![track("B.wav"), track("A.wav")],
        Some("Audio CD".into()),
    ))?;
    let data = apply(Job::Open)?;
    assert_eq!(data.items.len(), 2);
    assert!(data.folders.is_empty());
    let id = data.playlists[0].id.clone();
    let filter = Filter {
        playlist: Some(id.clone()),
        ..Default::default()
    };
    let rows = filter.results(&data)?;
    assert_eq!(rows.len(), 2);
    assert!(data.items[rows[0]].url.ends_with("B.wav"));
    let data = apply(Job::DeletePlaylist(id))?;
    assert!(data.playlists.is_empty());
    assert_eq!(data.items.len(), 2);
    assert!(track("A.wav").exists());
    Ok(())
}
