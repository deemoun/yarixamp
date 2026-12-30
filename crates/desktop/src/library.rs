//! Local catalog operations run outside the event loop and playback worker.
mod albums;
mod options;
pub use options::Options;
mod render;
mod ui;
#[cfg(target_os = "macos")]
mod views;
use super::*;
use std::{
    collections::BTreeSet,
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
    Refresh(Vec<PathBuf>),
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Ripped(Vec<PathBuf>, Option<String>),
    DeletePlaylist(String),
    Forget(String),
    Save(SavedView),
    Delete(String),
}
pub enum Update {
    Progress(usize),
    #[cfg(target_os = "macos")]
    Browse(usize, std::result::Result<String, String>),
    Loaded(std::result::Result<(Arc<Snapshot>, String), String>),
    Matches(
        usize,
        std::result::Result<(Vec<usize>, Vec<std::ops::Range<usize>>), String>,
    ),
    Covers(usize, Vec<(usize, Option<image::RgbImage>)>),
}

fn text(path: &Path) -> Result<String> {
    Ok(path.to_str().ok_or("Invalid path")?.to_owned())
}

fn read_item(file: &scan::File) -> Option<Item> {
    let path = Path::new(&file.path);
    let m = metadata::read_local(path, false).or_else(|| list::movie(path).then(Default::default));
    #[cfg(target_os = "macos")]
    let m = m.or_else(|| crate::plugins::decoder::lookup(path).map(|_| Default::default()));
    let m = m?;
    let (mut title, artist) = m.title_artist();
    if title.is_empty() {
        title = path.file_name()?.to_str()?.into();
    }
    Some(Item {
        id: file.path.clone(),
        url: file.path.clone(),
        title,
        artist,
        album: m.text("TALB"),
        track_number: m
            .text("TRCK")
            .split('/')
            .next()
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or_else(|| m.legacy.as_ref().map_or(0, |v| v.track_number as i64)),
        year: m.text("TYER").chars().take(4).collect(),
        genre: m.genre().to_owned(),
        comment: m.text("COMM"),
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
    #[cfg(target_os = "macos")]
    for mut view in SavedView::defaults().into_iter().rev() {
        if !data
            .views
            .iter()
            .any(|v| v.id == view.id || v.name.eq_ignore_ascii_case(&view.name))
        {
            view.query.insert(0, '?');
            data.views.insert(0, view);
        }
    }
    let mut status = String::new();
    resolve_paths(&mut data, base)?;
    if !matches!(job, Job::Open) && db.read_only {
        return Err("Library requires a newer version".into());
    }
    let ripped = matches!(job, Job::Ripped(..));
    match job {
        Job::Open => return Ok((Arc::new(data), status)),
        Job::Ripped(ref paths, _) | Job::Refresh(ref paths) => {
            let mut tracks = vec![];
            let mut indices: std::collections::HashMap<_, _> = data
                .items
                .iter()
                .enumerate()
                .map(|(n, item)| (PathBuf::from(&item.url), n))
                .collect();
            for path in paths {
                let current = indices.get(path).copied();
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
                        data.items[slot] = item
                    } else {
                        indices.insert(path.clone(), data.items.len());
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
        Job::Save(mut view) => {
            view.name = view.name.trim().to_owned();
            view.query = view.query.trim().to_owned();
            validate_view(&view, &data)?;
            if view.id.is_empty() {
                view.id = uuid::Uuid::new_v4().to_string();
                data.views.push(view);
            } else {
                let old = data
                    .views
                    .iter_mut()
                    .find(|v| v.id == view.id)
                    .ok_or("View no longer exists")?;
                *old = view;
            }
            status = "View saved".into();
        }
        Job::DeletePlaylist(id) => data.playlists.retain(|p| p.id != id),
        Job::Delete(id) => data.views.retain(|v| v.built_in() || v.id != id),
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
            let extensions = list::extensions().into_iter().collect();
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

fn validate_view(view: &SavedView, data: &Snapshot) -> Result<()> {
    if view.built_in() {
        return Err("Save a new view to customize this rule".into());
    }
    if data
        .views
        .iter()
        .any(|v| v.id != view.id && v.name.to_lowercase() == view.name.trim().to_lowercase())
    {
        return Err("Choose a different view name".into());
    }
    if view.name.trim().is_empty()
        || view.name.chars().count() > 512
        || view.name.contains(char::is_control)
        || view.query.chars().count() > 512
        || view.query.contains(char::is_control)
        || view.query.trim().trim_start_matches('?').trim().is_empty()
    {
        return Err("Enter a name and search of up to 512 characters each".into());
    }
    query(&view.query)?;
    Ok(())
}

fn query(s: &str) -> std::result::Result<Query, String> {
    match s.trim().strip_prefix('?') {
        Some(expr) => Query::parse(expr),
        None => Ok(Query::search(s)),
    }
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Filter {
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    album: Option<String>,
    search: String,
    folder: Option<String>,
    playlist: Option<String>,
    column: usize,
    reverse: bool,
}
impl Filter {
    fn active<'a>(&self, data: &'a Snapshot) -> Option<&'a SavedView> {
        self.view
            .as_ref()
            .and_then(|id| data.views.iter().find(|v| &v.id == id))
    }
    fn results(&self, data: &Snapshot) -> std::result::Result<Vec<usize>, String> {
        let q = query(&self.search)?;
        let view = self.active(data);
        let saved = view.map(|v| query(&v.query)).transpose()?;
        let browse = view.is_some_and(|v| v.artist_album_browser);
        let mut hits: Vec<_> = data
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                self.folder
                    .as_ref()
                    .is_none_or(|f| Path::new(&i.url).starts_with(f))
                    && saved.as_ref().is_none_or(|s| s.matches(i))
                    && (!browse
                        || (self.artist.as_ref().is_none_or(|a| *a == i.artist)
                            && self.album.as_ref().is_none_or(|a| *a == i.album)))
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
    refresh: Vec<PathBuf>,
    #[cfg(target_os = "macos")]
    ripped: std::collections::VecDeque<(Vec<PathBuf>, Option<String>)>,
    status: String,
    filter: Filter,
    generation: usize,
    searching: bool,
    hits: Vec<usize>,
    gallery: albums::Gallery,
    queued_hits: std::sync::Weak<Vec<Arc<list::Row>>>,
    selected: BTreeSet<usize>,
    focus: usize,
    anchor: usize,
    scroll: scroll::Scroll,
    sidebar: scroll::Scroll,
    pub plugin_sources: Vec<(uuid::Uuid, String)>,
    mods: winit::keyboard::ModifiersState,
    last: Option<(usize, std::time::Instant)>,
    select_text: bool,
    caret: controls::SearchCaret,
    drag_scroll: bool,
    compact: bool,
    text: options::LibraryText,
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
        let row = |&n: &usize| {
            let i = &self.data.items[n];
            Arc::new(list::Row {
                audio_info: None,
                song: None,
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
        };
        if all {
            self.hits.iter().map(row).collect()
        } else {
            self.selected
                .iter()
                .filter_map(|&n| self.hits.get(n))
                .map(row)
                .collect()
        }
    }
}

impl App {
    pub fn library_info(&mut self) {
        let b = &self.library;
        if b.selected.len() > 1 {
            let paths = b
                .selected
                .iter()
                .map(|&n| b.hits.get(n).map(|&i| b.data.items[i].url.clone().into()))
                .collect();
            return self.batch_info(paths);
        }
        if let Some(i) = b.hits.get(
            b.selected
                .first()
                .copied()
                .unwrap_or(b.entry(b.focus).start),
        ) {
            self.file_info(b.data.items[*i].url.clone().into(), None);
        }
    }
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
        b.gallery.albums.clear();
        b.gallery.covers.clear();
        b.queued_hits = Default::default();
        b.selected.clear();
        b.focus = 0;
        b.scroll.set(0);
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
        let tiles = b.gallery.enabled;
        std::thread::spawn(move || {
            let result = filter.results(&data).map(|mut hits| {
                let albums = if tiles {
                    albums::group(&data, &mut hits)
                } else {
                    Vec::new()
                };
                (hits, albums)
            });
            let _ = proxy.send_event(Message::Library(Update::Matches(g, result)));
        });
    }
    pub fn library_update(&mut self, update: Update) {
        let b = &mut self.library;
        match update {
            #[cfg(target_os = "macos")]
            Update::Browse(g, result) => {
                if b.generation == g && b.display.is_some() {
                    self.choose_album(result);
                }
                return;
            }
            Update::Progress(n) => b.status = format!("Scanning... {n} files"),
            Update::Loaded(result) => {
                b.job = None;
                match result {
                    Ok((data, status)) => {
                        b.data = data;
                        if !b
                            .filter
                            .active(&b.data)
                            .is_some_and(|v| v.artist_album_browser)
                        {
                            b.filter.artist = None;
                            b.filter.album = None;
                        }
                        if b.filter.active(&b.data).is_none() {
                            b.filter.view = None;
                        }
                        if b.filter
                            .playlist
                            .as_ref()
                            .is_some_and(|id| !b.data.playlists.iter().any(|p| &p.id == id))
                        {
                            b.filter.playlist = None;
                        }
                        b.sidebar.limit(b.side_len().saturating_sub(1));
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
            Update::Covers(g, images) => {
                b.gallery.loading = false;
                if g == b.generation {
                    b.gallery.covers.extend(images);
                }
                return b.redraw();
            }
            Update::Matches(g, result) => {
                b.searching = false;
                if g != b.generation {
                    self.search();
                    return;
                }
                match result {
                    Ok((hits, albums)) => {
                        b.hits = hits;
                        b.gallery.albums = albums;
                        if !b.hits.is_empty() {
                            b.selected.extend(b.entry(0));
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
