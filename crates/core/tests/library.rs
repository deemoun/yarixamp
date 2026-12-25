#![cfg(feature = "library")]

use rusqlite::Connection;
use yarixamp_core::library::{Filter, Library, MIGRATIONS, Snapshot, Station};

#[test]
fn migrate_live_wal_and_preserve_counts() {
    let dir = std::env::temp_dir().join(format!("yarixamp-library-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("library.sqlite");
    {
        let old = Connection::open(&path).unwrap();
        old.execute_batch("PRAGMA journal_mode=WAL; PRAGMA user_version=1;")
            .unwrap();
        old.execute_batch(MIGRATIONS[0].1).unwrap();
        old.execute_batch(
            "INSERT INTO library_items(id,url,title,play_count,last_played_at)
             VALUES ('a','/a','A',7,42);",
        )
        .unwrap();
        let mut db = Library::open(&path).unwrap();
        let backup = Connection::open(dir.join("library.sqlite.v1.bak")).unwrap();
        assert_eq!(
            backup
                .query_row("SELECT title FROM library_items", [], |r| r
                    .get::<_, String>(0))
                .unwrap(),
            "A"
        );
        assert_eq!(
            backup
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
                .unwrap(),
            1
        );
        let mut data = db.load().unwrap();
        assert_eq!(data.items[0].modified, None);
        data.items[0].modified = Some(1.25);
        db.save(&data).unwrap();
        assert_eq!(db.load().unwrap().items[0].modified, Some(1.25));
        assert_eq!(
            old.query_row(
                "SELECT play_count,last_played_at FROM library_items",
                [],
                |r| Ok((r.get::<_, i32>(0)?, r.get::<_, f64>(1)?))
            )
            .unwrap(),
            (7, 42.0)
        );
        old.execute_batch("PRAGMA user_version=999;").unwrap();
        assert!(db.record_error("x", "stale").is_err());
        let mut reader = Library::open(&path).unwrap();
        assert!(reader.read_only);
        assert!(reader.save(&Snapshot::default()).is_err());
        assert!(reader.set_favorite("x", "y", Some(1.0)).is_err());
        assert_eq!(reader.load().unwrap().items.len(), 1);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn radio_filters_and_atomic_refresh() {
    let mut db = Library::open(std::path::Path::new(":memory:")).unwrap();
    let station:Station=serde_json::from_str(r#"{"providerId":"x","stationuuid":"1","name":"FM","url_resolved":"https://example.invalid","tags":" Indie, Pop","country":"Japan","countrycode":"jp","language":"English","codec":"aac","bitrate":128,"votes":4,"clickcount":2,"homepage":""}"#).unwrap();
    db.replace_stations("x", 5.0, std::slice::from_ref(&station))
        .unwrap();
    db.set_favorite("x", "1", Some(1.0)).unwrap();
    let matches = db
        .stations(Filter {
            favorites_only: true,
            search: "FM JAPAN".into(),
            languages: vec![" English ".into()],
            min: Some(128),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(matches[0].countrycode, "JP");
    assert!(
        db.stations(Filter {
            providers: vec!["x') OR 1=1 --".into()],
            ..Default::default()
        })
        .unwrap()
        .is_empty()
    );
    assert!(db.replace_stations("x", f64::NAN, &[station]).is_err());
    assert_eq!(db.genres(&[]).unwrap(), ["Indie"]);
    db.record_error("x", "offline").unwrap();
    assert_eq!(db.source("x").unwrap().unwrap().updated, 5.0);
}

#[test]
fn scan_batches_and_incremental_index() {
    use yarixamp_core::library::scan::{BATCH_SIZE, Index, scan};
    let root = std::env::temp_dir().join(format!("yarixamp-scan-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    for dir in ["album", ".hidden", "folder.wav"] {
        std::fs::create_dir(root.join(dir)).unwrap();
    }
    for name in [
        "album/Été.WAV",
        "album/.hidden.wav",
        ".hidden/no.wav",
        "notes.txt",
        "plugin.xyz",
    ] {
        std::fs::write(root.join(name), []).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&root, root.join("album/loop")).unwrap();
    let extensions = ["wav".into(), "xyz".into()].into_iter().collect();
    let index = Index::default();
    let mut count = 0;
    scan(
        &root,
        &extensions,
        &index,
        || false,
        |batch| {
            for file in batch {
                assert!(file.changed && file.modified.is_some());
                assert_eq!(index.upsert(&file.path, file.modified, count), count);
                count += 1;
            }
            true
        },
    )
    .unwrap();
    assert_eq!(count, 2);
    let path = root.join("plugin.xyz");
    let row = index.upsert(path.to_str().unwrap(), None, count);
    assert!(row < count);
    scan(
        &root,
        &extensions,
        &index,
        || false,
        |batch| {
            assert_eq!(batch.len(), 2);
            for file in batch {
                assert_eq!(file.changed, file.path.ends_with("plugin.xyz"));
            }
            true
        },
    )
    .unwrap();
    for n in 0..BATCH_SIZE {
        std::fs::write(root.join(format!("{n}.wav")), []).unwrap();
    }
    let mut batches = vec![];
    scan(
        &root,
        &extensions,
        &index,
        || false,
        |batch| {
            batches.push(batch.len());
            false
        },
    )
    .unwrap();
    assert_eq!(batches, [BATCH_SIZE]);
    scan(
        &root,
        &extensions,
        &index,
        || true,
        |_| panic!("Cancelled scan emitted files"),
    )
    .unwrap();
    assert!(!yarixamp_core::library::scan::missing(&path));
    std::fs::remove_dir_all(&root).unwrap();
    assert!(yarixamp_core::library::scan::missing(&path));
    assert!(scan(&root, &extensions, &index, || false, |_| true).is_err());
}

#[test]
fn saved_views_and_word_search() {
    use yarixamp_core::library::{Item, Query};
    let item: Item = serde_json::from_str(
        r#"{
        "id":"1","url":"/Music/Mix/01 live.flac","artist":"Café","title":"Солнце",
        "album":"Night","genre":"Rock","length":0,"year":"2003","trackNumber":3,
        "comment":"a.b","isVideo":false
    }"#,
    )
    .unwrap();
    for query in [
        "",
        "title LIKE 'С?Л*Е'",
        "NOT (artist != 'Cafe\u{301}')",
        "type=1 OR trackno=3 AND year>=2002",
        "filename ENDS .FLAC & length < 0",
        "genre begins ro & comment like 'a.b'",
        "album has IG",
        "length != nonsense",
    ] {
        assert!(Query::parse(query).unwrap().matches(&item), "{query}");
    }
    for query in [
        "type=0 AND (year<1999 OR trackno=4)",
        "title LIKE 'С?Е'",
        "comment LIKE 'a+b'",
        "length = 0",
    ] {
        assert!(!Query::parse(query).unwrap().matches(&item), "{query}");
    }
    for bad in [
        "unknown=1",
        "artist=",
        "album has 'x",
        "title = a |",
        "(type=1",
        "type=0 junk",
        &"!".repeat(2000),
    ] {
        assert!(Query::parse(bad).is_err(), "{bad}");
    }
    assert!(Query::search("  café СОЛ  LIVE ").matches(&item));
    assert!(!Query::search("mix").matches(&item));
}
