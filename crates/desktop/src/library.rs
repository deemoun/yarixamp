//! Local catalog operations run outside the event loop and playback worker.
mod options;
pub use options::Options;
mod render;
mod ui;
use super::*;
use std::{
    collections::BTreeSet,
    fs::File,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use yarixamp_core::{
    library::{Item, Library, Query, Snapshot, View as SavedView, scan},
    metadata,
    playback::Track,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
enum Job {
    Open,
    Scan(Vec<PathBuf>),
    #[cfg(target_os = "macos")]
    Refresh(Vec<PathBuf>),
    #[cfg(target_os = "macos")]
    Ripped(Vec<PathBuf>, Option<String>),
    DeletePlaylist(String),
    Forget(String),
    Save(String),
    Delete(String),
}
pub enum Update {
    Progress(usize),
    Loaded(std::result::Result<(Arc<Snapshot>, String), String>),
    Matches(usize, std::result::Result<Vec<usize>, String>),
}

fn text(path: &Path) -> Result<String> {
    Ok(path.to_str().ok_or("Invalid path")?.to_owned())
}

fn read_item(file: &scan::File) -> Option<Item> {
    let m = metadata::read_for_playback(File::open(&file.path).ok()?, false)?;
    let (mut title, artist) = m.title_artist();
    if title.is_empty() {
        title = Path::new(&file.path).file_name()?.to_str()?.into();
    }
    let tag = |key: &str| {
        m.frames
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    let old = m.legacy.unwrap_or_default();
    Some(Item {
        id: file.path.clone(),
        url: file.path.clone(),
        title,
        artist,
        album: tag("TALB").unwrap_or(old.album),
        track_number: tag("TRCK")
            .and_then(|v| v.split('/').next()?.parse().ok())
            .unwrap_or(old.track_number as i64),
        year: tag("TYER").unwrap_or(old.year),
        genre: tag("TCON").unwrap_or_default(),
        comment: tag("COMM").unwrap_or(old.comment),
        length: m.duration,
        modified: file.modified,
        is_video: list::movie(Path::new(&file.path)),
    })
}

fn resolve_paths(data: &mut Snapshot, base: Option<&Path>) -> Result<()> {
    for path in data
        .folders
        .iter_mut()
        .chain(data.items.iter_mut().map(|i| &mut i.url))
        .chain(
            data.playlists
                .iter_mut()
                .flat_map(|p| p.tracks.iter_mut().map(|t| &mut t.url)),
        )
    {
        *path = text(&profile::resolve(Path::new(path), base)?)?;
    }
    Ok(())
}

fn update(
    db_path: &Path,
    base: Option<&Path>,
    job: Job,
    cancel: &AtomicBool,
    progress: impl Fn(usize),
) -> Result<(Arc<Snapshot>, String)> {
    let mut db = Library::open(db_path)?;
    let mut data = db.load()?;
    let mut status = String::new();
    resolve_paths(&mut data, base)?;
    if !matches!(job, Job::Open) && db.read_only {
        return Err("Library requires a newer version".into());
    }
    #[cfg(target_os = "macos")]
    let ripped = matches!(job, Job::Ripped(..));
    match job {
        Job::Open => return Ok((Arc::new(data), status)),
        #[cfg(target_os = "macos")]
        Job::Ripped(ref paths, _) | Job::Refresh(ref paths) => {
            let mut tracks = vec![];
            for path in paths {
                let current = data.items.iter_mut().find(|i| Path::new(&i.url) == path);
                if ripped || current.is_some() {
                    let item = read_item(&scan::File {
                        path: text(path)?,
                        modified: scan::modified(&path.metadata()?),
                        changed: true,
                    })
                    .ok_or("Could not read library metadata")?;
                    if ripped {
                        tracks.push(yarixamp_core::library::Track {
                            url: item.url.clone(),
                            title: item.title.clone(),
                            artist: item.artist.clone(),
                            duration: item.length,
                        });
                    }
                    if let Some(slot) = current {
                        *slot = item
                    } else {
                        data.items.push(item)
                    }
                    status = if ripped {
                        "Imported CD tracks"
                    } else {
                        "Tags updated"
                    }
                    .into();
                }
            }
            if let Job::Ripped(_, Some(name)) = job {
                data.playlists.push(yarixamp_core::library::Playlist {
                    id: uuid::Uuid::new_v4().to_string(),
                    name,
                    tracks,
                });
            }
            if status.is_empty() {
                return Ok((Arc::new(data), status));
            }
        }
        Job::Save(q) => {
            query(&q)?;
            if !data.views.iter().any(|v| v.query == q) {
                data.views.push(SavedView {
                    id: q.clone(),
                    name: q.clone(),
                    query: q,
                    artist_album_browser: false,
                });
            }
        }
        Job::DeletePlaylist(id) => data.playlists.retain(|p| p.id != id),
        Job::Delete(id) => data.views.retain(|v| v.id != id),
        Job::Forget(folder) => {
            data.folders.retain(|p| p != &folder);
            data.items.retain(|i| {
                !Path::new(&i.url).starts_with(&folder)
                    || data
                        .folders
                        .iter()
                        .any(|f| Path::new(&i.url).starts_with(f))
            });
        }
        Job::Scan(add) => {
            let mut roots = vec![];
            for path in add {
                let root = text(&profile::resolve(&path, None)?)?;
                if !Path::new(&root).is_dir() {
                    return Err("Choose local music folders".into());
                }
                if !data.folders.contains(&root) {
                    data.folders.push(root.clone());
                }
                roots.push(root);
            }
            if roots.is_empty() {
                roots = data.folders.clone();
            }
            let index = scan::Index::default();
            for (n, item) in data.items.iter().enumerate() {
                index.upsert(&item.url, item.modified, n);
            }
            let extensions = list::MEDIA_EXTENSIONS.map(String::from).into();
            let mut count = 0;
            let mut failed = 0;
            let mut unavailable = 0;
            let mut online = vec![];
            let mut offline = vec![];
            let stopped = || cancel.load(Ordering::Relaxed);
            for folder in &roots {
                let path = Path::new(folder);
                if !path.is_dir() {
                    unavailable += 1;
                    offline.push(path);
                    continue;
                }
                scan::scan(path, &extensions, &index, stopped, |batch| {
                    for file in batch {
                        if stopped() {
                            return false;
                        }
                        count += 1;
                        if !file.changed {
                            continue;
                        }
                        let Some(item) = read_item(file) else {
                            failed += 1;
                            continue;
                        };
                        let n = index.upsert(&file.path, file.modified, data.items.len());
                        if n == data.items.len() {
                            data.items.push(item)
                        } else {
                            data.items[n] = item;
                        }
                    }
                    progress(count);
                    true
                })?;
                if stopped() {
                    return Err("Scan canceled".into());
                }
                online.push(path);
            }
            data.items.retain(|i| {
                let p = Path::new(&i.url);
                !online.iter().any(|f| p.starts_with(f))
                    || offline.iter().any(|f| p.starts_with(f))
                    || !scan::missing(p)
            });
            status = format!("{count} checked, {failed} skipped, {unavailable} folders offline");
        }
    }
    for folder in &mut data.folders {
        *folder = text(&profile::stored(Path::new(folder), base)?)?;
    }
    for t in data.playlists.iter_mut().flat_map(|p| &mut p.tracks) {
        t.url = text(&profile::stored(Path::new(&t.url), base)?)?;
    }
    for item in &mut data.items {
        item.url = text(&profile::stored(Path::new(&item.url), base)?)?;
        item.id = item.url.clone();
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Scan canceled".into());
    }
    db.save(&data)?;
    resolve_paths(&mut data, base)?;
    Ok((Arc::new(data), status))
}

fn query(s: &str) -> std::result::Result<Query, String> {
    match s.trim().strip_prefix('?') {
        Some(expr) => Query::parse(expr),
        None => Ok(Query::search(s)),
    }
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Filter {
    search: String,
    folder: Option<String>,
    playlist: Option<String>,
    column: usize,
    reverse: bool,
}
impl Filter {
    fn results(&self, data: &Snapshot) -> std::result::Result<Vec<usize>, String> {
        let q = query(&self.search)?;
        let mut hits: Vec<_> = data
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                self.folder
                    .as_ref()
                    .is_none_or(|f| Path::new(&i.url).starts_with(f))
                    && (self.search.is_empty() || q.matches(i))
            })
            .map(|(n, _)| n)
            .collect();
        if let Some(id) = &self.playlist
            && let Some(p) = data.playlists.iter().find(|p| &p.id == id)
        {
            let by_path: std::collections::HashMap<_, _> =
                hits.into_iter().map(|i| (&data.items[i].url, i)).collect();
            return Ok(p
                .tracks
                .iter()
                .filter_map(|t| by_path.get(&t.url).copied())
                .collect());
        }
        hits.sort_by_cached_key(|&n| {
            let i = &data.items[n];
            let key = match self.column {
                1 => &i.title,
                2 => &i.album,
                3 => &i.genre,
                4 => &i.year,
                5 => "",
                _ => &i.artist,
            };
            (
                key.to_lowercase(),
                if self.column == 5 {
                    (i.length * 1000.) as u64
                } else {
                    0
                },
                i.artist.to_lowercase(),
                i.album.to_lowercase(),
                i.track_number,
                i.title.to_lowercase(),
            )
        });
        if self.reverse {
            hits.reverse()
        }
        Ok(hits)
    }
}

#[derive(Default)]
pub struct Browser {
    pub(crate) display: Option<Display>,
    font: Option<ab_glyph::FontVec>,
    data: Arc<Snapshot>,
    job: Option<Arc<AtomicBool>>,
    dropped: Vec<PathBuf>,
    #[cfg(target_os = "macos")]
    refresh: Vec<PathBuf>,
    #[cfg(target_os = "macos")]
    ripped: std::collections::VecDeque<(Vec<PathBuf>, Option<String>)>,
    status: String,
    filter: Filter,
    generation: usize,
    searching: bool,
    hits: Vec<usize>,
    selected: BTreeSet<usize>,
    focus: usize,
    anchor: usize,
    scroll: usize,
    sidebar: usize,
    mods: winit::keyboard::ModifiersState,
    last: Option<(usize, std::time::Instant)>,
    select_text: bool,
    drag_scroll: bool,
    pub(crate) compact: bool,
    pub(crate) column_mode: u8,
    widths: [usize; 6],
    resize: Option<(usize, [usize; 7])>,
}

impl Browser {
    #[cfg(target_os = "macos")]
    pub fn scanning(&self) -> bool {
        self.job.is_some()
    }
    pub fn ready(&self) -> bool {
        self.display.as_ref().is_some_and(|d| d.painted) && self.job.is_none() && !self.searching
    }
    pub fn owns(&self, id: WindowId) -> bool {
        self.display.as_ref().is_some_and(|d| d.window.id() == id)
    }
    pub fn redraw(&self) {
        if let Some(d) = &self.display {
            d.window.request_redraw();
        }
    }
    fn tracks(&self, all: bool) -> Vec<Arc<list::Row>> {
        self.hits
            .iter()
            .enumerate()
            .filter(|(n, _)| all || self.selected.contains(n))
            .map(|(_, &n)| {
                let i = &self.data.items[n];
                Arc::new(list::Row {
                    #[cfg(target_os = "macos")]
                    remote: None,
                    id: list::next_id(),
                    duration: i.length,
                    track: Track {
                        path: i.url.clone().into(),
                        title: i.title.clone(),
                        artist: i.artist.clone(),
                        start: 0.,
                        end: None,
                    },
                })
            })
            .collect()
    }
}

impl App {
    #[cfg(target_os = "macos")]
    pub fn library_info(&self) {
        let b = &self.library;
        if let Some(i) = b.hits.get(b.focus) {
            self.file_info(b.data.items[*i].url.clone().into(), None);
        }
    }
    #[cfg(target_os = "macos")]
    pub fn refresh_tags(&mut self, path: PathBuf) {
        if self.profile.is_some() {
            self.library.refresh.push(path);
        }
    }
    #[cfg(target_os = "macos")]
    pub fn add_ripped(&mut self, files: Vec<PathBuf>, name: Option<String>) {
        self.library.ripped.push_back((files, name));
        self.scan_dropped_folders();
    }
    pub fn scan_dropped_folders(&mut self) {
        #[cfg(target_os = "macos")]
        if self.library.job.is_none()
            && let Some((files, name)) = self.library.ripped.pop_front()
        {
            self.library_job(Job::Ripped(files, name));
        }
        #[cfg(target_os = "macos")]
        if self.library.job.is_none() && !self.library.refresh.is_empty() {
            let paths = std::mem::take(&mut self.library.refresh);
            self.library_job(Job::Refresh(paths));
        }
        if self.library.job.is_none() && !self.library.dropped.is_empty() {
            let paths = std::mem::take(&mut self.library.dropped);
            self.library_job(Job::Scan(paths));
        }
    }

    fn library_job(&mut self, job: Job) {
        let b = &mut self.library;
        if b.job.is_some() {
            return;
        }
        let Some(profile) = &self.profile else {
            profile::warn("Library requires an available desktop profile.");
            return;
        };
        let path = profile.dir.join("library.sqlite");
        let base = profile.base().map(PathBuf::from);
        let proxy = self.proxy.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        b.job = Some(cancel.clone());
        b.status = "Working...".into();
        b.redraw();
        std::thread::spawn(move || {
            let result = update(&path, base.as_deref(), job, &cancel, |n| {
                let _ = proxy.send_event(Message::Library(Update::Progress(n)));
            })
            .map_err(|e| e.to_string());
            let _ = proxy.send_event(Message::Library(Update::Loaded(result)));
        });
    }
    fn search(&mut self) {
        let b = &mut self.library;
        b.generation += 1;
        b.hits.clear();
        b.selected.clear();
        b.focus = 0;
        b.scroll = 0;
        b.anchor = 0;
        b.last = None;
        b.redraw();
        if b.searching {
            return;
        }
        b.searching = true;
        let (data, filter, g, proxy) = (
            b.data.clone(),
            b.filter.clone(),
            b.generation,
            self.proxy.clone(),
        );
        std::thread::spawn(move || {
            let _ = proxy.send_event(Message::Library(Update::Matches(g, filter.results(&data))));
        });
    }
    pub fn library_update(&mut self, update: Update) {
        let b = &mut self.library;
        match update {
            Update::Progress(n) => b.status = format!("Scanning... {n} files"),
            Update::Loaded(result) => {
                b.job = None;
                match result {
                    Ok((data, status)) => {
                        b.data = data;
                        if b.filter
                            .playlist
                            .as_ref()
                            .is_some_and(|id| !b.data.playlists.iter().any(|p| &p.id == id))
                        {
                            b.filter.playlist = None;
                        }
                        b.sidebar = b.sidebar.min(b.side_len().saturating_sub(1));
                        b.status = status;
                        if b.filter
                            .folder
                            .as_ref()
                            .is_some_and(|f| !b.data.folders.contains(f))
                        {
                            b.filter.folder = None;
                        }
                        self.search();
                        return;
                    }
                    Err(e) if self.smoke => panic!("{e}"),
                    Err(e) => b.status = e,
                }
            }
            Update::Matches(g, result) => {
                b.searching = false;
                if g != b.generation {
                    self.search();
                    return;
                }
                match result {
                    Ok(hits) => {
                        b.hits = hits;
                        if !b.hits.is_empty() {
                            b.selected.insert(0);
                        }
                    }
                    Err(e) if self.smoke => panic!("{e}"),
                    Err(e) => b.status = e,
                }
            }
        }
        b.redraw();
        if self.smoke && b.job.is_none() && !b.searching && !b.hits.is_empty() {
            self.library_play(true, false);
        }
    }
}

#[cfg(test)]
mod tests;
