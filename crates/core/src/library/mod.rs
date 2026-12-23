//! SQLite storage shared by native frontends. Paths and timestamps retain the v2 disk format.

mod query;
pub use query::Query;
mod radio;
pub mod scan;
pub use radio::*;
use rusqlite::{Connection, Result, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::Duration};

pub const MIGRATIONS: &[(i32, &str)] = &[
    (1, include_str!("v1.sql")),
    (2, "ALTER TABLE library_items ADD COLUMN modified REAL;"),
];

pub struct Library {
    db: Connection,
    pub version: i32,
    pub read_only: bool,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Snapshot {
    pub items: Vec<Item>,
    pub folders: Vec<String>,
    pub views: Vec<View>,
    pub playlists: Vec<Playlist>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub url: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub length: f64,
    pub track_number: i64,
    pub genre: String,
    pub year: String,
    pub comment: String,
    pub is_video: bool,
    pub modified: Option<f64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub name: String,
    pub query: String,
    pub artist_album_browser: bool,
}
impl View {
    pub fn defaults() -> [Self; 2] {
        ["Audio", "Video"].map(|name| {
            let kind = u8::from(name == "Video");
            Self {
                id: format!("45207654-0400-4a43-b9c7-dd98e0c78b0{kind}"),
                name: name.into(),
                query: format!("type = {kind}"),
                artist_album_browser: kind == 0,
            }
        })
    }
    pub fn built_in(&self) -> bool {
        Self::defaults().iter().any(|v| v.id == self.id)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
}
#[derive(Serialize, Deserialize)]
pub struct Track {
    pub url: String,
    pub title: String,
    pub artist: String,
    pub duration: f64,
}

fn backup(db: &Connection, path: &Path, version: i32) -> Result<()> {
    let dest = path.with_extension(format!("sqlite.v{version}.bak"));
    let tmp = dest.with_extension(format!("{}.tmp", std::process::id()));
    fs::File::create_new(&tmp).map_err(|_| rusqlite::Error::InvalidPath(tmp.clone()))?;
    let result = db
        .backup(rusqlite::MAIN_DB, &tmp, rusqlite::backup::NO_PROGRESS)
        .and_then(|_| fs::rename(&tmp, &dest).map_err(|_| rusqlite::Error::InvalidPath(dest)));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result?;
    let Some(dir) = path.parent() else {
        return Ok(());
    };
    let prefix = format!(
        "{}.sqlite.v",
        path.file_stem().unwrap_or_default().to_string_lossy()
    );
    let mut copies: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            name.to_str()?
                .strip_prefix(&prefix)?
                .strip_suffix(".bak")?
                .parse::<i32>()
                .ok()?;
            Some((entry.metadata().ok()?.modified().ok()?, entry.path()))
        })
        .collect();
    copies.sort_unstable();
    for (_, old) in copies.into_iter().rev().skip(3) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

impl Library {
    pub fn open(path: &Path) -> Result<Self> {
        Self::with_migrations(path, MIGRATIONS)
    }

    pub(crate) fn with_migrations(path: &Path, migrations: &[(i32, &str)]) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(3))?;
        let version: i32 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let target = migrations.last().ok_or(rusqlite::Error::InvalidQuery)?.0;
        if version > target {
            db.pragma_update(None, "query_only", true)?;
            return Ok(Self {
                db,
                version,
                read_only: true,
            });
        }
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
        if version < target {
            if version > 0 {
                backup(&db, path, version)?;
            }
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut current: i32 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
            for &(v, sql) in migrations {
                if v > current {
                    tx.execute_batch(sql)?;
                    tx.pragma_update(None, "user_version", v)?;
                    current = v;
                }
            }
            if current != target {
                return Err(rusqlite::Error::InvalidQuery);
            }
            tx.commit()?;
        }
        Ok(Self {
            db,
            version: target,
            read_only: false,
        })
    }

    pub fn load(&mut self) -> Result<Snapshot> {
        let tx = self.db.transaction()?;
        let sql = "SELECT id,url,title,artist,album,length,track_number,genre,year,comment,is_video,modified
                   FROM library_items ORDER BY rowid";
        let items = tx
            .prepare(sql)?
            .query_map([], |r| {
                Ok(Item {
                    id: r.get(0)?,
                    url: r.get(1)?,
                    title: r.get(2)?,
                    artist: r.get(3)?,
                    album: r.get(4)?,
                    length: r.get(5)?,
                    track_number: r.get(6)?,
                    genre: r.get(7)?,
                    year: r.get(8)?,
                    comment: r.get(9)?,
                    is_video: r.get(10)?,
                    modified: r.get(11)?,
                })
            })?
            .collect::<Result<_>>()?;
        let folders = tx
            .prepare("SELECT path FROM library_folders ORDER BY path")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_>>()?;
        // A missing views table must not hide the user's tracks during recovery.
        let views = if tx.table_exists(None, "library_views")? {
            tx.prepare(
                "SELECT id,name,query,artist_album_browser FROM library_views ORDER BY position",
            )?
            .query_map([], |r| {
                Ok(View {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    query: r.get(2)?,
                    artist_album_browser: r.get(3)?,
                })
            })?
            .collect::<Result<_>>()?
        } else {
            Vec::new()
        };
        let mut playlists = tx
            .prepare("SELECT id,name FROM library_playlists ORDER BY position")?
            .query_map([], |r| {
                Ok(Playlist {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    tracks: vec![],
                })
            })?
            .collect::<Result<Vec<_>>>()?;
        {
            let mut tracks = tx.prepare(
                "SELECT url,title,artist,duration FROM library_playlist_tracks WHERE playlist_id=? ORDER BY position")?;
            for p in &mut playlists {
                p.tracks = tracks
                    .query_map([&p.id], |r| {
                        Ok(Track {
                            url: r.get(0)?,
                            title: r.get(1)?,
                            artist: r.get(2)?,
                            duration: r.get(3)?,
                        })
                    })?
                    .collect::<Result<_>>()?;
            }
        }
        tx.commit()?;
        Ok(Snapshot {
            items,
            folders,
            views,
            playlists,
        })
    }

    fn write_transaction(&mut self) -> Result<rusqlite::Transaction<'_>> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i32 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version != self.version {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok(tx)
    }

    pub fn save(&mut self, data: &Snapshot) -> Result<()> {
        let tx = self.write_transaction()?;
        tx.execute_batch(
            "CREATE TEMP TABLE counts AS
            SELECT id,play_count,last_played_at FROM library_items
            WHERE play_count!=0 OR last_played_at IS NOT NULL;
            CREATE INDEX counts_id ON counts(id);
            DELETE FROM library_items; DELETE FROM library_folders; DELETE FROM library_views;
            DELETE FROM library_playlist_tracks; DELETE FROM library_playlists;",
        )?;
        {
            let mut insert = tx.prepare(
                "INSERT OR REPLACE INTO library_items(
                    id,url,title,artist,album,length,track_number,genre,year,comment,is_video,
                    modified,play_count,last_played_at)
                VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,
                    COALESCE((SELECT play_count FROM counts WHERE id=?1),0),(SELECT last_played_at FROM counts WHERE id=?1))")?;
            for i in &data.items {
                insert.execute(params![
                    i.id,
                    i.url,
                    i.title,
                    i.artist,
                    i.album,
                    i.length,
                    i.track_number,
                    i.genre,
                    i.year,
                    i.comment,
                    i.is_video,
                    i.modified
                ])?;
            }
            let mut folder =
                tx.prepare("INSERT OR IGNORE INTO library_folders(path) VALUES (?)")?;
            for path in &data.folders {
                folder.execute([path])?;
            }
            let mut view = tx.prepare(
                "INSERT OR REPLACE INTO library_views(id,name,query,artist_album_browser,position) VALUES (?,?,?,?,?)")?;
            for (pos, v) in data.views.iter().enumerate() {
                view.execute(params![v.id, v.name, v.query, v.artist_album_browser, pos])?;
            }
            let mut playlist = tx.prepare(
                "INSERT OR REPLACE INTO library_playlists(id,name,position) VALUES (?,?,?)",
            )?;
            let mut track = tx.prepare(
                "INSERT INTO library_playlist_tracks(playlist_id,position,url,title,artist,duration) VALUES (?,?,?,?,?,?)")?;
            for (pos, p) in data.playlists.iter().enumerate() {
                playlist.execute(params![p.id, p.name, pos])?;
                for (n, t) in p.tracks.iter().enumerate() {
                    track.execute(params![p.id, n, t.url, t.title, t.artist, t.duration])?;
                }
            }
        }
        tx.execute_batch("DROP TABLE temp.counts")?;
        tx.commit()
    }
}
