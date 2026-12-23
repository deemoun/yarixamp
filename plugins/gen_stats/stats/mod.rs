mod chart;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{self, BufRead},
    path::Path,
    sync::mpsc,
    thread,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use yarixamp_core::{metadata, tag_edit};

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
fn address(v: &Value) -> &str {
    v["file"]
        .as_str()
        .or_else(|| v["url"].as_str())
        .unwrap_or("")
}
fn counts(seconds: f64, duration: f64) -> bool {
    if duration > 0. {
        duration >= 30. && seconds >= (duration / 2.).min(240.)
    } else {
        seconds >= 30.
    }
}
fn cover(path: &Path) -> Option<Vec<u8>> {
    let embedded = metadata::read_local(path, true)
        .map(|m| m.cover)
        .unwrap_or_default();
    let data = if embedded.is_empty() {
        tag_edit::folder_art(path.parent()?)?
    } else {
        embedded
    };
    if data.len() > 20 << 20 {
        return None;
    }
    let mut reader = image::ImageReader::new(io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 << 20);
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(96, 96).to_rgb8();
    let mut jpeg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
        .encode_image(&img)
        .ok()?;
    Some(jpeg)
}
#[derive(Default)]
struct Listen {
    track: Value,
    heard: f64,
    id: Option<i64>,
}
#[derive(Default)]
struct Stats {
    listen: Listen,
    since: Option<Instant>,
    stations: HashMap<String, String>,
    paths: HashMap<String, String>,
    playlist: HashMap<String, u64>,
    pending: Option<String>,
    shown: bool,
    view: String,
    period: String,
    rows: Vec<String>,
    sent: HashMap<String, Value>,
}
impl Stats {
    fn checkpoint(&mut self, db: &Connection) -> rusqlite::Result<()> {
        let l = &mut self.listen;
        if let Some(t) = &mut self.since {
            l.heard += t.elapsed().as_secs_f64();
            *t = Instant::now();
        }
        let e = &l.track;
        let url = address(e);
        if url.is_empty() || l.heard < 1. {
            return Ok(());
        }
        let text = |k: &str| e[k].as_str().unwrap_or("").trim();
        let (title, artist, album) = (text("title"), text("artist"), text("album"));
        let stream = e["stream"] == true;
        if l.id.is_none() {
            let key = if !artist.is_empty() && !title.is_empty() {
                format!("{}\u{1f}{}", artist.to_lowercase(), title.to_lowercase())
            } else if stream {
                format!("{url}\u{1f}{}", title.to_lowercase())
            } else {
                url.into()
            };
            let station = self.stations.get(url).map(String::as_str).unwrap_or(title);
            db.execute("INSERT INTO tracks(key,title,artist,album,url,stream,station) VALUES(?,?,?,?,?,?,?)
 ON CONFLICT(key) DO UPDATE SET title=excluded.title,artist=excluded.artist,album=excluded.album,url=excluded.url,stream=excluded.stream,station=excluded.station WHERE tracks.stream OR NOT excluded.stream",params![key,title,artist,album,url,stream,station])?;
            let (track, missing): (i64, bool) = db.query_row(
                "SELECT id,art IS NULL FROM tracks WHERE key=?",
                [key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            db.execute(
                "INSERT INTO listens(track,at,seconds,counted) VALUES(?,?,0,0)",
                params![track, now() - l.heard],
            )?;
            l.id = Some(db.last_insert_rowid());
            if missing
                && !stream
                && Path::new(url).is_absolute()
                && Path::new(url).is_file()
                && let Some(jpeg) = cover(Path::new(url))
            {
                let hash = ring::digest::digest(&ring::digest::SHA256, &jpeg)
                    .as_ref()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>();
                db.execute(
                    "INSERT OR IGNORE INTO art(hash,jpeg) VALUES(?,?)",
                    params![hash, jpeg],
                )?;
                db.execute(
                    "UPDATE tracks SET art=(SELECT id FROM art WHERE hash=?) WHERE id=?",
                    params![hash, track],
                )?;
            }
        }
        let counted = (!stream || !artist.is_empty())
            && counts(l.heard, e["duration"].as_f64().unwrap_or_default());
        db.execute(
            "UPDATE listens SET seconds=?,counted=? WHERE id=?",
            params![l.heard, counted, l.id],
        )?;
        Ok(())
    }
    fn play(&mut self, url: &str) {
        if let Some(index) = self.playlist.get(url) {
            println!("{}", json!({"cmd":"play","index":index}));
            self.pending = None;
        } else if Path::new(url).is_file()
            && let Ok(file) = url::Url::from_file_path(url)
        {
            self.pending = Some(url.into());
            println!("{}", json!({"cmd":"enqueue","url":file.as_str()}))
        }
    }
    fn handle(&mut self, db: &Connection, e: Value) -> rusqlite::Result<()> {
        match e["event"].as_str().unwrap_or("") {
            "hello" | "settings" => {
                let s = &e["settings"];
                if let Some(v @ ("Tracks" | "Artists" | "Stations")) = s["view"].as_str() {
                    self.view = v.into()
                }
                if let Some(v @ ("3 days" | "Week" | "Month")) = s["period"].as_str() {
                    self.period = v.into()
                }
            }
            "track" => {
                if let (Some(id), Some(path)) = (e["url"].as_str(), e["file"].as_str()) {
                    self.paths.insert(id.into(), path.into());
                    if let Some(i) = self.playlist.get(id).copied() {
                        self.playlist.entry(path.into()).or_insert(i);
                    }
                }
                if address(&e) == address(&self.listen.track)
                    && e["title"] == self.listen.track["title"]
                    && e["artist"] == self.listen.track["artist"]
                {
                    return Ok(());
                }
                if e["stream"] == true
                    && let Some(title) = e["title"].as_str()
                {
                    self.stations
                        .entry(address(&e).into())
                        .or_insert_with(|| title.into());
                }
                self.listen = Listen {
                    track: e,
                    ..Default::default()
                };
            }
            "state" => {
                self.since = (e["state"] == "playing").then(Instant::now);
            }
            "window_shown" | "window_hidden" if e["window"] == "@skin" => {
                self.shown = e["event"] == "window_shown";
                self.sent.clear();
            }
            "button" if e["key"] == "reset" => {
                let tx = db.unchecked_transaction()?;
                tx.execute_batch("DELETE FROM listens;DELETE FROM tracks;DELETE FROM art;")?;
                tx.commit()?;
                self.listen.id = None;
                self.listen.heard = 0.;
                self.sent.clear();
                self.pending = None;
                db.execute_batch("VACUUM")?;
            }
            "playlist" => {
                if e["offset"].as_u64().unwrap_or_default() == 0 {
                    self.playlist.clear()
                }
                for entry in e["tracks"].as_array().into_iter().flatten() {
                    let Some(i) = entry["index"].as_u64() else {
                        continue;
                    };
                    let url = address(entry);
                    self.playlist.entry(url.into()).or_insert(i);
                    if entry["stream"] == true
                        && let Some(name) = entry["title"].as_str()
                    {
                        self.stations.insert(url.into(), name.into());
                    }
                    if let Some(path) = self.paths.get(url) {
                        self.playlist.entry(path.clone()).or_insert(i);
                    }
                }
                if let Some(url) = self.pending.clone()
                    && self.playlist.contains_key(&url)
                {
                    self.play(&url)
                }
            }
            "skin_click" => {
                if let Some(i) = e["id"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("play"))
                    .and_then(|s| s.parse::<usize>().ok())
                    && let Some(url) = self.rows.get(i).cloned()
                {
                    self.play(&url)
                }
            }
            _ => {}
        }
        Ok(())
    }
}
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let path = if let Ok(v) = std::env::var("YARIXAMP_STATS_DB") {
        v.into()
    } else {
        let folder = std::env::home_dir()
            .ok_or("Missing home")?
            .join("Library/Application Support/YarixAmp/Plugins/com.yarixamp.plugin.stats");
        fs::create_dir_all(&folder)?;
        folder.join("stats.sqlite")
    };
    let db = Connection::open(path)?;
    db.execute_batch(include_str!("../schema.sql"))?;
    let mut state = Stats {
        period: "Week".into(),
        view: "Tracks".into(),
        ..Default::default()
    };
    let (tx, rx) = mpsc::sync_channel(16);
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(e) = serde_json::from_str::<Value>(&line)
                && tx.send(e).is_err()
            {
                break;
            }
        }
    });
    loop {
        let event = if state.since.is_some() {
            match rx.recv_timeout(std::time::Duration::from_secs(10)) {
                Ok(e) => Some(e),
                Err(mpsc::RecvTimeoutError::Timeout) => Some(Value::Null),
                Err(_) => None,
            }
        } else {
            rx.recv().ok()
        };
        state.checkpoint(&db)?;
        let Some(e) = event else { break };
        if e["event"] == "quit" {
            break;
        }
        state.handle(&db, e)?;
        if state.shown {
            state.draw(&db)?
        }
    }
    Ok(())
}

#[test]
fn history_and_chart() -> Result<(), Box<dyn std::error::Error>> {
    assert!(
        !counts(29., 29.)
            && counts(15., 30.)
            && counts(240., 900.)
            && counts(30., 0.)
            && !counts(29., 0.)
    );
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("song.mp3");
    fs::write(&file, b"x")?;
    image::RgbImage::new(160, 160).save(dir.path().join("cover.png"))?;
    let db = Connection::open_in_memory()?;
    db.execute_batch(include_str!("../schema.sql"))?;
    let mut state = Stats::default();
    for (i, (name, stream, artist, heard)) in [
        ("Song", false, "DJ", 55.),
        ("Other", false, "DJ", 4.),
        ("Radio", true, "", 10.),
        ("Live", true, "Band", 60.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut e = json!({"event":"track","url":if stream{"yarixamp://track/2"}else{"yarixamp://track/1"},"artist":artist,"title":name,"stream":stream,"duration":100});
        if !stream {
            e["file"] = json!(file)
        }
        state.handle(&db, e)?;
        state.listen.heard = heard;
        state.checkpoint(&db)?;
        state.checkpoint(&db)?;
        assert_eq!(
            db.query_row("SELECT count(*) FROM listens", [], |r| r.get::<_, usize>(0))?,
            i + 1
        );
    }
    assert_eq!(
        db.query_row("SELECT sum(counted) FROM listens", [], |r| r
            .get::<_, usize>(0))?,
        2
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM art", [], |r| r.get::<_, usize>(0))?,
        1
    );
    state.handle(
        &db,
        json!({"event":"playlist","tracks":[{"index":3,"url":"yarixamp://track/1"}]}),
    )?;
    assert_eq!(state.playlist[file.to_str().unwrap()], 3);
    for (view, period, n) in [
        ("Tracks", "3 days", 3),
        ("Artists", "Week", 2),
        ("Stations", "Month", 1),
    ] {
        state.handle(
            &db,
            json!({"event":"settings","settings":{"view":view,"period":period}}),
        )?;
        state.draw(&db)?;
        assert_eq!(state.rows.len(), n);
        assert_eq!(state.sent["tick0"]["visible"], true);
    }
    assert_eq!(state.sent["name0"]["text"], "Radio");
    state.handle(&db, json!({"event":"button","key":"reset"}))?;
    state.draw(&db)?;
    assert!(state.rows.is_empty());
    assert_eq!(
        db.query_row("SELECT count(*) FROM art", [], |r| r.get::<_, usize>(0))?,
        0
    );
    Ok(())
}
