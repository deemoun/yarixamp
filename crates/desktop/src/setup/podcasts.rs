use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use url::Url;
use yarixamp_core::live::podcast::{self, Episode, Feed};

const SEARCH: [usize; 4] = [14, 35, 377, 24];
const ROWS: usize = 11;
const BOTTOM: usize = TOP + ROWS * 23;
const TOP: usize = 139;
const INDEX_LIMIT: u64 = 16 << 20;

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Library {
    feeds: Vec<Feed>,
    saved: Vec<Episode>,
    #[serde(default)]
    saved_feeds: Vec<([u8; 32], [u8; 32])>,
    #[serde(skip)]
    ids: audio::PodcastFeeds,
}

enum Task {
    Import(PathBuf),
    Export(PathBuf),
    Load,
    Subscribe(Url),
    Remove(Url),
    Download(Episode),
    Delete(Url),
    Play(Episode),
}
pub(crate) enum Update {
    Exported,
    Imported(Library, usize, usize),
    Progress(u64),
    Library(Library, Option<Url>),
    Play(Arc<list::Row>),
    Missing(Url),
    PlayError(&'static str),
    Deleted(Library, PathBuf),
}

fn location(root: &Path, episode: &Episode) -> Result<PathBuf, &'static str> {
    let dir = root.join("Podcasts");
    fs::create_dir_all(&dir).map_err(|_| "Cannot create Podcasts folder")?;
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err("Invalid Podcasts folder");
    }
    let id = audio::episode_id(&episode.url)
        .map(|b| format!("{b:02x}"))
        .concat();
    Ok(dir.join(format!(
        "{id}.{}",
        episode.extension().ok_or("Unsupported audio")?
    )))
}

fn missing(path: &Path) -> bool {
    path.symlink_metadata()
        .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

fn local(path: &Path, episode: &Episode) -> Result<playback::Track, &'static str> {
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && episode.bytes.is_none_or(|n| m.len() == n))
    {
        return Err("Missing or incomplete download");
    }
    let track = playback::Track {
        path: path.to_owned(),
        title: episode.title.clone(),
        artist: String::new(),
        start: 0.,
        end: None,
    };
    if track.decode().ok().and_then(|mut s| s.next()).is_none() {
        return Err("Cannot decode downloaded audio");
    }
    Ok(track)
}

impl Library {
    fn index_feeds(&mut self) {
        self.ids = self.saved_feeds.iter().copied().collect();
        for f in &self.feeds {
            let key = audio::episode_id(&f.url);
            for ep in &f.episodes {
                self.ids.insert(audio::episode_id(&ep.url), key);
            }
        }
        self.saved_feeds = self
            .saved
            .iter()
            .filter_map(|ep| {
                let id = audio::episode_id(&ep.url);
                Some((id, *self.ids.get(&id)?))
            })
            .collect();
    }

    fn import_opml(&mut self, path: &Path) -> Result<(usize, usize), &'static str> {
        use std::io::Read;
        let mut xml = String::new();
        let file = fs::File::open(path).map_err(|_| "Cannot open OPML")?;
        if !file.metadata().is_ok_and(|m| m.is_file()) {
            return Err("Expected an OPML file");
        }
        file.take(INDEX_LIMIT + 1)
            .read_to_string(&mut xml)
            .map_err(|_| "Expected UTF-8 OPML")?;
        if xml.len() as u64 > INDEX_LIMIT {
            return Err("OPML file too large");
        }
        let doc = roxmltree::Document::parse_with_options(
            &xml,
            roxmltree::ParsingOptions {
                nodes_limit: 100_000,
                ..Default::default()
            },
        )
        .map_err(|_| "Invalid OPML")?;
        let root = doc.root_element();
        let body = root
            .children()
            .find(|n| root.has_tag_name("opml") && n.has_tag_name("body"))
            .ok_or("Missing OPML body")?;
        let start = self.feeds.len();
        let mut seen: std::collections::HashSet<_> =
            self.feeds.iter().map(|f| f.url.clone()).collect();
        let mut skipped = 0;
        for node in body.descendants().filter(|n| n.has_tag_name("outline")) {
            let Some(raw) = node
                .attribute("xmlUrl")
                .or_else(|| node.attribute("xmlurl"))
            else {
                continue;
            };
            let Some(url) = Url::parse(raw.trim())
                .ok()
                .filter(|url| profile::public_station(url.as_str()) && seen.insert(url.clone()))
            else {
                skipped += 1;
                continue;
            };
            if self.feeds.len() - start >= 4096 {
                return Err("Too many subscriptions in OPML");
            }
            let title = node
                .attribute("text")
                .or_else(|| node.attribute("title"))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(url.host_str().unwrap_or_default())
                .chars()
                .filter(|c| !c.is_control())
                .take(256)
                .collect();
            self.feeds.push(Feed {
                url,
                title,
                episodes: vec![],
            });
        }
        Ok((self.feeds.len() - start, skipped))
    }

    fn export_opml(&self, path: &Path) -> Result<(), &'static str> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("opml"))
        {
            return Err("Choose a .opml file");
        }
        let escape = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let mut xml = String::from(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0"><head><title>YarixAmp subscriptions</title></head><body>
"#,
        );
        for f in &self.feeds {
            xml.push_str(&format!(
                r#"  <outline type="rss" text="{}" xmlUrl="{}"/>
"#,
                escape(&f.title),
                escape(f.url.as_str())
            ));
        }
        xml.push_str("</body></opml>\n");
        if xml.len() as u64 > INDEX_LIMIT {
            return Err("OPML export too large");
        }
        profile::write(path, xml.as_bytes()).map_err(|_| "Cannot export OPML")
    }

    fn run(
        root: &Path,
        task: Task,
        progress: impl FnMut(u64) -> bool,
    ) -> Result<Update, &'static str> {
        let index = root.join("podcasts.json");
        let mut lib: Self = match fs::File::open(&index) {
            Ok(f) => {
                use std::io::Read;
                serde_json::from_reader(std::io::BufReader::new(f.take(INDEX_LIMIT + 1)))
                    .map_err(|_| "Invalid podcast cache")?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(_) => return Err("Cannot read podcast cache"),
        };
        if lib
            .feeds
            .iter()
            .any(|f| !profile::public_station(f.url.as_str()))
            || lib
                .saved
                .iter()
                .chain(lib.feeds.iter().flat_map(|f| &f.episodes))
                .any(|e| !profile::public_station(e.url.as_str()) || e.extension().is_none())
        {
            return Err("Invalid podcast cache entry");
        }
        if !matches!(task, Task::Play(_)) {
            lib.saved.retain(|ep| {
                let Ok(path) = location(root, ep) else {
                    return true;
                };
                !missing(&path)
            });
        }
        let mut imported = None;
        if matches!(task, Task::Load | Task::Subscribe(_) | Task::Remove(_)) {
            lib.index_feeds();
        }
        let mut select = None;
        let mut deleted = None;
        match task {
            Task::Load => return Ok(Update::Library(lib, None)),
            Task::Import(path) => imported = Some(lib.import_opml(&path)?),
            Task::Export(path) => {
                lib.export_opml(&path)?;
                return Ok(Update::Exported);
            }
            Task::Subscribe(url) => {
                if !profile::public_station(url.as_str()) {
                    return Err("Use a public RSS URL without query or credentials");
                }
                let mut feed = podcast::fetch(url.clone())?;
                feed.episodes
                    .retain(|e| profile::public_station(e.url.as_str()));
                if feed.episodes.is_empty() {
                    return Err("No public episode URLs without query parameters");
                }
                if let Some(old) = lib.feeds.iter_mut().find(|f| f.url == url) {
                    *old = feed
                } else {
                    lib.feeds.push(feed)
                }
                select = Some(url);
            }
            Task::Remove(url) => lib.feeds.retain(|f| f.url != url),
            Task::Play(ep) => {
                let path = location(root, &ep)?;
                if missing(&path) {
                    return Ok(Update::Missing(ep.url));
                }
                let track = local(&path, &ep)?;
                return Ok(Update::Play(Arc::new(list::Row::new(track))));
            }
            Task::Delete(url) => {
                let index = lib
                    .saved
                    .iter()
                    .position(|e| e.url == url)
                    .ok_or("Download no longer available")?;
                let ep = lib.saved.remove(index);
                let path = location(root, &ep)?;
                let meta = path
                    .symlink_metadata()
                    .map_err(|_| "Cannot inspect download")?;
                if !meta.is_file() || ep.bytes.is_some_and(|n| n != meta.len()) {
                    return Err("Download has changed. File kept.");
                }
                fs::remove_file(&path)
                    .map_err(|_| "Cannot remove download. Stop playback and retry.")?;
                deleted = Some(path);
            }
            Task::Download(mut ep) => {
                let path = location(root, &ep)?;
                if !path.try_exists().map_err(|_| "Cannot inspect download")? {
                    let mut tmp = tempfile::Builder::new()
                        .suffix(&format!(".{}", ep.extension().ok_or("Unsupported audio")?))
                        .tempfile_in(root.join("Podcasts"))
                        .map_err(|_| "Cannot create download")?;
                    ep.download(tmp.as_file_mut(), progress)?;
                    tmp.as_file()
                        .sync_all()
                        .map_err(|_| "Cannot flush download")?;
                    local(tmp.path(), &ep)?;
                    tmp.persist_noclobber(&path)
                        .map_err(|_| "Cannot publish download")?;
                } else {
                    local(&path, &ep)?;
                }
                ep.bytes = Some(
                    path.metadata()
                        .map_err(|_| "Cannot read download size")?
                        .len(),
                );
                lib.saved.retain(|e| e.url != ep.url);
                lib.saved.insert(0, ep);
            }
        }
        lib.index_feeds();
        let data = serde_json::to_vec(&lib).map_err(|_| "Cannot encode podcast cache")?;
        if data.len() as u64 > INDEX_LIMIT {
            return Err("Podcast cache full");
        }
        profile::write(&index, &data).map_err(|_| "Cannot save podcast cache")?;
        if let Some((added, skipped)) = imported {
            return Ok(Update::Imported(lib, added, skipped));
        }
        if let Some(path) = deleted {
            return Ok(Update::Deleted(lib, path));
        }
        Ok(Update::Library(lib, select))
    }
}

#[derive(Default)]
pub(super) struct Podcasts {
    pub(super) caret: controls::SearchCaret,
    input: String,
    library: Library,
    feed: usize,
    selected: usize,
    loaded: bool,
    busy: bool,
    opening: bool,
    cancel: Option<Arc<AtomicBool>>,
    active: Option<Episode>,
    pending: std::collections::VecDeque<Episode>,
    status: String,
}

impl Podcasts {
    #[cfg(test)]
    pub(super) fn preview(&mut self) {
        self.loaded = true;
        self.library.feeds.push(
            serde_json::from_value(serde_json::json!({
                "url":"https://example.org/feed.rss", "title":"Example podcast", "episodes":(0..20).map(|i|serde_json::json!({
                    "title":format!("Episode {}",1044-i), "date":"Sat, 26 Dec 2026 16:56:23 UTC",
                    "url":format!("https://example.org/episode-{}.mp3",1044-i),
                    "bytes":140043393,"format":"audio/mp3"
                })).collect::<Vec<_>>()
            }))
            .unwrap(),
        );
        self.library
            .saved
            .push(self.library.feeds[0].episodes[1].clone());
    }

    fn current(&self) -> Option<&Feed> {
        self.library.feeds.get(self.feed)
    }
    fn rows(&self) -> &[Episode] {
        self.current().map_or(&self.library.saved, |f| &f.episodes)
    }
    fn saved(&self, ep: &Episode) -> bool {
        self.library.saved.iter().any(|s| s.url == ep.url)
    }
    fn top(&self) -> usize {
        self.selected / ROWS * ROWS
    }
    pub(super) fn step(&mut self, n: isize) {
        self.caret.focused = false;
        self.selected = self
            .selected
            .saturating_add_signed(n)
            .min(self.rows().len().saturating_sub(1));
    }
    pub(super) fn switch(&mut self, delta: isize) {
        let count = self.library.feeds.len() + 1;
        self.feed = (self.feed as isize + delta).rem_euclid(count as isize) as usize;
        self.selected = 0;
        self.caret.focused = false;
        if !self.busy {
            self.status.clear();
        }
    }
    fn queued(&self, ep: &Episode) -> Option<usize> {
        self.pending.iter().position(|e| e.url == ep.url)
    }

    pub(super) fn render(&self, p: &mut Paint, state: &State) {
        self.caret.draw(
            p,
            SEARCH,
            ["Podcast feed", "Enter a public RSS URL"],
            &self.input,
            false,
            !self.input.is_empty(),
        );
        if self.loaded && !self.busy {
            p.button(397, 35, 95, "Subscribe");
        }
        p.button(14, 70, 34, "<");
        p.button(54, 70, 34, ">");
        let title = self.current().map_or("Downloads", |f| &f.title);
        p.label(97, 70, 273, title, p.theme.label);
        if !self.library.feeds.is_empty() {
            p.button(
                376,
                70,
                116,
                if self.current().is_some() {
                    "Downloads"
                } else {
                    "Feeds"
                },
            );
        }
        if let Some(f) = self.current() {
            p.label(
                14,
                104,
                256,
                f.url.host_str().unwrap_or_default(),
                p.theme.label,
            );
            if self.active.is_some() {
                p.button(373, 104, 119, "Stream...");
            } else if !self.busy {
                p.button(275, 104, 92, "Refresh");
                p.button(373, 104, 119, "Unsubscribe");
            }
        } else {
            p.label(
                14,
                104,
                478,
                &format!(
                    "Files: {}   {:.1} MB stored locally",
                    self.library.saved.len(),
                    self.library
                        .saved
                        .iter()
                        .map(|e| e.bytes.unwrap_or_default() as f64)
                        .sum::<f64>()
                        / 1e6
                ),
                p.theme.label,
            );
        }
        p.rect(14, TOP, 478, ROWS * 23, p.theme.bg);
        let rows = self.rows();
        if rows.is_empty() {
            p.label(
                24,
                TOP + 12,
                450,
                if self.current().is_some() {
                    "Refresh to fetch episodes."
                } else {
                    "No downloads. Subscribe to a feed to browse episodes."
                },
                p.theme.label,
            );
        }
        for (i, e) in rows.iter().enumerate().skip(self.top()).take(ROWS) {
            let y = TOP + (i - self.top()) * 23;
            #[cfg(target_os = "macos")]
            if let Some(tree) = p.access.as_deref_mut() {
                tree.click(&e.title, [14, y, 478, 23]);
            }
            let color = if self.selected == i {
                p.rect(14, y, 478, 23, p.theme.selected);
                p.theme.selected_text
            } else {
                p.theme.ink
            };
            let id = audio::episode_id(&e.url);
            let pos = if state.episode == Some(id) {
                Some(state.position)
            } else {
                state.saved_position(id)
            };
            let progress = if state.listened.contains(&id) && state.episode != Some(id) {
                "Played".into()
            } else if let Some(t) = pos.filter(|v| *v >= 1.) {
                let t = t as u64;
                if t >= 3600 {
                    format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
                } else {
                    format!("{}:{:02}", t / 60, t % 60)
                }
            } else {
                String::new()
            };
            p.label(20, y, 293, &e.title, color);
            p.label(317, y, 80, &progress, color);
            if self.active.as_ref().is_some_and(|a| a.url == e.url) {
                p.label(401, y, 86, "Saving", color)
            } else if let Some(n) = self.queued(e) {
                p.label(401, y, 86, &format!("Queue {}", n + 1), color)
            } else if self.current().is_some() && self.saved(e) {
                p.label(401, y, 86, "Offline", color)
            } else if let Some(n) = e.bytes {
                p.label(
                    401,
                    y,
                    86,
                    &format!("{} MB", (n as f64 / 1_000_000.).round() as u64),
                    color,
                )
            }
        }
        if self.loaded && !self.busy {
            p.button(14, 402, 118, "Import OPML");
            if !self.library.feeds.is_empty() {
                p.button(138, 402, 118, "Export OPML");
            }
        }
        if state.episode.is_some() && state.sound.output_mode != playback::OutputMode::BitPerfect {
            p.button(275, 402, 37, "-");
            p.button(
                318,
                402,
                130,
                &format!("Speed {}%", state.sound.speed_percent),
            );
            p.button(454, 402, 38, "+");
        }
        if let Some(e) = rows.get(self.selected) {
            p.label(
                15,
                445,
                336,
                &format!(
                    "{} / {}   {}   {}",
                    self.selected + 1,
                    rows.len(),
                    e.date
                        .split_whitespace()
                        .take_while(|part| !part.contains(':'))
                        .collect::<Vec<_>>()
                        .join(" "),
                    e.url.host_str().unwrap_or_default()
                ),
                p.theme.label,
            );
        }
        if let Some(ep) = rows.get(self.selected) {
            let played = state.listened.contains(&audio::episode_id(&ep.url));
            p.button(
                355,
                445,
                137,
                if played {
                    "Mark unplayed"
                } else {
                    "Mark played"
                },
            );
        }
        p.label(
            15,
            476,
            477,
            if self.status.is_empty() {
                "Enter an RSS URL to subscribe. Refresh is manual."
            } else {
                &self.status
            },
            if self.status.is_empty() {
                p.theme.label
            } else {
                p.theme.highlight
            },
        );
        if self.top() > 0 {
            p.button(14, FOOTER, 39, "<");
        }
        if self.top() + ROWS < rows.len() {
            p.button(59, FOOTER, 39, ">");
        }
        if self.cancel.is_some() {
            p.button(107, FOOTER, 148, "Cancel active");
            if let Some(ep) = rows.get(self.selected)
                && self.active.as_ref().is_none_or(|a| a.url != ep.url)
            {
                p.button(
                    263,
                    FOOTER,
                    143,
                    if self.saved(ep) {
                        "Play offline"
                    } else if self.queued(ep).is_some() {
                        "Unqueue"
                    } else {
                        "Queue..."
                    },
                );
            }
        } else if !self.busy
            && let Some(e) = rows.get(self.selected)
        {
            if self.current().is_some() {
                p.button(107, FOOTER, 148, "Stream...");
            } else {
                p.button(107, FOOTER, 148, "Delete copy...");
            }
            p.button(
                263,
                FOOTER,
                143,
                if self.saved(e) {
                    "Play offline"
                } else {
                    "Download..."
                },
            );
        }
    }
}

impl App {
    pub(crate) fn load_podcasts(&mut self) {
        if !self.setup.podcasts.loaded {
            self.podcast_job(Task::Load)
        }
    }
    fn podcast_job(&mut self, task: Task) {
        let state = &mut self.setup.podcasts;
        let playing = matches!(task, Task::Play(_));
        if (state.busy && !(playing && state.active.is_some()))
            || (state.opening && (playing || matches!(task, Task::Delete(_))))
            || (!state.loaded && !matches!(task, Task::Load))
        {
            return;
        }
        let Some(profile) = &self.profile else {
            state.status = "Profile unavailable".into();
            return;
        };
        let root = profile.dir.clone();
        if playing {
            state.opening = true;
        } else {
            state.busy = true;
            state.status = match task {
                Task::Subscribe(_) => "Fetching RSS...",
                Task::Download(_) => "Downloading...",
                _ => "Reading profile...",
            }
            .into();
        }
        let cancel = Arc::new(AtomicBool::new(false));
        if let Task::Download(ep) = &task {
            state.active = Some(ep.clone());
            state.cancel = Some(cancel.clone())
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let mut last = 0;
            let result = Library::run(&root, task, |bytes| {
                let mb = bytes / 1_000_000;
                if mb != last {
                    last = mb;
                    if proxy
                        .send_event(Message::Podcasts(Ok(Update::Progress(mb))))
                        .is_err()
                    {
                        return false;
                    }
                }
                !cancel.load(Ordering::Relaxed)
            });
            let result = match result {
                Err(e) if playing => Ok(Update::PlayError(e)),
                other => other,
            };
            let _ = proxy.send_event(Message::Podcasts(result));
        });
    }
    pub(crate) fn podcasts_ready(&mut self, result: Result<Update, &'static str>) {
        let s = &mut self.setup.podcasts;
        let playing = matches!(
            result,
            Ok(Update::Play(_) | Update::Missing(_) | Update::PlayError(_))
        );
        let done = !playing && !matches!(result, Ok(Update::Progress(_)));
        let finished = s.active.is_some() && done;
        if playing {
            s.opening = false;
        }
        if done {
            s.active = None;
            s.busy = false;
            s.cancel = None;
            s.status.clear();
        }
        let mut result = result;
        if let Ok(Update::Library(lib, _) | Update::Deleted(lib, _) | Update::Imported(lib, ..)) =
            &mut result
        {
            let _ = self
                .tx
                .send(Command::PodcastFeeds(std::mem::take(&mut lib.ids)));
        }
        match result {
            Ok(Update::Exported) => s.status = "Subscriptions exported".into(),
            Ok(Update::Imported(lib, added, skipped)) => {
                if added > 0 {
                    s.feed = lib.feeds.len() - added;
                    s.selected = 0;
                }
                s.library = lib;
                s.status = format!("{added} added, {skipped} skipped. Refresh feeds manually.");
            }
            Err(e) | Ok(Update::PlayError(e)) => s.status = e.into(),
            Ok(Update::Progress(n)) => {
                if let Some(ep) = &s.active {
                    let total = ep
                        .bytes
                        .map(|v| format!(" / {:.1}", v as f64 / 1e6))
                        .unwrap_or_default();
                    s.status = format!(
                        "{n}{total} MB  ·  {} queued  ·  {}",
                        s.pending.len(),
                        ep.title
                    );
                }
            }
            Ok(Update::Deleted(lib, path)) => {
                s.library = lib;
                s.step(0);
                s.status = "Local copy removed".into();
                let list = &mut self.view.editor.list;
                let keep: Vec<_> = list
                    .rows
                    .iter()
                    .enumerate()
                    .filter_map(|(i, r)| (r.track.path != path).then_some(i))
                    .collect();
                if keep.len() != list.rows.len() {
                    list.apply(keep);
                    self.changed(false);
                    self.redraw();
                }
            }
            Ok(Update::Library(lib, url)) => {
                if let Some(url) = url {
                    s.feed = lib
                        .feeds
                        .iter()
                        .position(|f| f.url == url)
                        .unwrap_or_default();
                    s.input.clear();
                    s.caret.focused = false;
                    s.selected = 0;
                    s.status = "Feed updated".into();
                } else if lib.saved.len() > s.library.saved.len() && s.loaded {
                    s.status = "Saved for offline playback".into();
                }
                s.loaded = true;
                s.library = lib;
                s.feed = s.feed.min(s.library.feeds.len());
                s.step(0);
            }
            Ok(Update::Missing(url)) => {
                s.library.saved.retain(|ep| ep.url != url);
                s.step(0);
                s.status = "File missing. Download it again from the feed.".into();
            }
            Ok(Update::Play(row)) => {
                let rows = &self.view.editor.list.rows;
                if let Some(i) = rows.iter().position(|r| r.track.path == row.track.path) {
                    self.play_row(i)
                } else {
                    self.insert_tracks(vec![row], false, Some(rows.len()))
                }
                self.redraw();
            }
        }
        if finished && let Some(next) = self.setup.podcasts.pending.pop_front() {
            self.podcast_job(Task::Download(next));
        }
        self.setup.redraw();
    }
    fn subscribe(&mut self) {
        let s = &mut self.setup.podcasts;
        if s.busy {
            return;
        }
        match yarixamp_core::live::address(s.input.trim()) {
            Ok(url) if profile::public_station(url.as_str()) => {
                if profile::confirm(format!(
                    "Fetch this public RSS feed and store its URLs and titles in your profile? Redirects may contact other hosts.\n{url}"
                )) {
                    self.podcast_job(Task::Subscribe(url))
                }
            }
            _ => s.status = "Use a public HTTP(S) URL without credentials or query".into(),
        }
    }
    fn podcast_action(&mut self, stream: bool, download: bool) {
        let s = &self.setup.podcasts;
        let Some(ep) = s.rows().get(s.selected) else {
            return;
        };
        if stream && s.current().is_some() {
            return self.open_radio(ep.url.as_str());
        }
        if let Some(file) = s.library.saved.iter().find(|e| e.url == ep.url) {
            return self.podcast_job(Task::Play(file.clone()));
        }
        if s.busy {
            if download && s.active.as_ref().is_some_and(|a| a.url != ep.url) {
                if let Some(i) = s.queued(ep) {
                    self.setup.podcasts.pending.remove(i);
                } else if s.pending.len() >= 32 {
                    self.setup.podcasts.status = "Download queue full".into();
                } else if profile::confirm(format!(
                    "Queue this download (up to 512 MiB)? Redirects may contact other hosts.\n{}",
                    ep.url
                )) {
                    let ep = ep.clone();
                    self.setup.podcasts.pending.push_back(ep);
                }
            }
            return;
        }
        if download
            && profile::confirm(format!(
                "Download up to 512 MiB to your profile? Redirects may contact other hosts.\n{}",
                ep.url
            ))
        {
            self.podcast_job(Task::Download(ep.clone()))
        }
    }
    pub(super) fn podcast_click(&mut self, x: usize, y: usize) {
        let s = &mut self.setup.podcasts;
        s.caret.focused = false;
        match (x, y) {
            (14..391, 35..59) => {
                if x >= controls::clear_rect(SEARCH)[0] {
                    s.input.clear()
                }
                s.caret.reset()
            }
            (397..492, 35..59) => self.subscribe(),
            (14..48, 70..94) => s.switch(-1),
            (54..88, 70..94) => s.switch(1),
            (376..492, 70..94) => {
                s.feed = if s.current().is_some() {
                    s.library.feeds.len()
                } else {
                    0
                };
                s.switch(0)
            }
            (275..367, 104..128) if !s.busy => {
                if let Some(f) = s.current() {
                    let url = f.url.clone();
                    self.podcast_job(Task::Subscribe(url))
                }
            }
            (373..492, 104..128) if s.active.is_some() && s.current().is_some() => {
                self.podcast_action(true, false)
            }
            (373..492, 104..128) if !s.busy => {
                if let Some(f) = s.current()
                    && profile::confirm(format!(
                        "Unsubscribe from {}? Downloads will be kept.",
                        f.title
                    ))
                {
                    let url = f.url.clone();
                    self.podcast_job(Task::Remove(url))
                }
            }
            (14..132, 402..426) if s.loaded && !s.busy => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("OPML", &["opml", "xml"])
                    .pick_file()
                {
                    self.podcast_job(Task::Import(path));
                }
            }
            (138..256, 402..426) if !s.busy && !s.library.feeds.is_empty() => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("OPML", &["opml"])
                    .set_file_name("subscriptions.opml")
                    .save_file()
                {
                    self.podcast_job(Task::Export(path));
                }
            }
            (275..312 | 318..448 | 454..492, 402..426)
                if self.state.episode.is_some()
                    && self.state.sound.output_mode != playback::OutputMode::BitPerfect =>
            {
                self.adjust_speed(if x < 312 {
                    -10
                } else if x >= 454 {
                    10
                } else {
                    0
                });
            }
            (14..492, TOP..BOTTOM) => {
                let i = s.top() + (y - TOP) / 23;
                if i < s.rows().len() {
                    s.selected = i
                }
            }
            (14..53, FOOTER..FOOTER_END) if s.top() > 0 => s.step(-(ROWS as isize)),
            (59..98, FOOTER..FOOTER_END) if s.top() + ROWS < s.rows().len() => {
                s.step(ROWS as isize)
            }
            (355..492, 445..469) => {
                if let Some(ep) = s.rows().get(s.selected) {
                    let id = audio::episode_id(&ep.url);
                    self.send(Command::MarkPlayed(id, !self.state.listened.contains(&id)));
                }
            }
            (107..255, FOOTER..FOOTER_END) => {
                if let Some(cancel) = &s.cancel {
                    cancel.store(true, Ordering::Relaxed);
                    s.status = "Canceling...".into();
                } else if s.current().is_some() {
                    self.podcast_action(true, false)
                } else if !s.busy
                    && let Some(ep) = s.rows().get(s.selected)
                {
                    if self.state.station.is_none()
                        && self.state.episode == Some(audio::episode_id(&ep.url))
                    {
                        s.status = "Stop offline playback before deleting this copy.".into();
                    } else if profile::confirm(format!(
                        "Delete this offline file and remove it from the local playlist? Listening history will be kept.\n{}",
                        ep.title
                    )) {
                        let url = ep.url.clone();
                        self.podcast_job(Task::Delete(url))
                    }
                }
            }
            (263..406, FOOTER..FOOTER_END) => self.podcast_action(false, true),
            _ => {}
        }
        self.setup.redraw();
    }
    pub(super) fn podcast_key(&mut self, key: Key<&str>, repeat: bool) {
        use NamedKey::*;
        let s = &mut self.setup.podcasts;
        #[cfg(target_os = "macos")]
        if self.setup.mods.super_key() && key == Key::Character("v") {
            if !repeat
                && let Some(value) = macos::feed_paste()
                && !value.contains(char::is_control)
            {
                s.input = value;
                s.caret.reset();
            }
            return;
        }
        match key {
            Key::Named(ArrowUp) => s.step(-1),
            Key::Named(ArrowDown) => s.step(1),
            Key::Named(PageUp) => s.step(-(ROWS as isize)),
            Key::Named(PageDown) => s.step(ROWS as isize),
            Key::Named(ArrowLeft) => s.switch(-1),
            Key::Named(ArrowRight) => s.switch(1),
            Key::Named(Backspace) => {
                s.input.pop();
                s.caret.reset()
            }
            Key::Named(Enter) if !repeat => {
                if s.caret.focused {
                    self.subscribe()
                } else {
                    let stream = s.rows().get(s.selected).is_some_and(|e| !s.saved(e));
                    self.podcast_action(stream, false)
                }
            }
            Key::Character(c)
                if s.input.len() + c.len() <= 8192 && !c.contains(char::is_control) =>
            {
                s.input.push_str(c);
                s.caret.reset()
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const RADIO_T: &str = "https://radio-t.com/podcast.rss";

    #[test]
    fn opml_merges_without_fetching_and_exports_subscriptions_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("feeds.opml");
        let run = |task| Library::run(dir.path(), task, |_| true);
        fs::write(
            &path,
            r#"<opml version="2.0"><body><outline text="Folder">
            <outline title="Музыка &amp; &quot;News&quot;" xmlUrl="https://example.org/feed"/>
            <outline xmlUrl="https://example.org/feed"/>
            <outline xmlUrl="file:///tmp/example"/>
            <outline xmlUrl="https://example.org/feed?token=private"/>
            <outline xmlUrl="https://user:pass@example.org/feed"/>
            <outline xmlUrl="https://example.org/second"/>
            </outline></body></opml>"#,
        )
        .unwrap();
        let Update::Imported(lib, 2, 4) = run(Task::Import(path.clone())).unwrap() else {
            panic!()
        };
        assert!(lib.feeds.iter().all(|f| f.episodes.is_empty()));
        assert_eq!(lib.feeds[0].title, "Музыка & \"News\"");
        run(Task::Export(path.clone())).unwrap();
        let xml = fs::read_to_string(&path).unwrap();
        assert!(!xml.contains("private") && !xml.contains("pass"));
        assert!(matches!(
            run(Task::Import(path.clone())),
            Ok(Update::Imported(_, 0, 2))
        ));
        let index = dir.path().join("podcasts.json");
        let before = fs::read(&index).unwrap();
        fs::write(
            &path,
            "<!DOCTYPE opml [<!ENTITY bad 'x'>]><opml><body>&bad;</body></opml>",
        )
        .unwrap();
        assert!(run(Task::Import(path)).is_err());
        assert_eq!(fs::read(index).unwrap(), before);
    }

    #[test]
    fn new_profile_has_no_preset_feeds() {
        let dir = tempfile::tempdir().unwrap();
        let Update::Library(lib, None) = Library::run(dir.path(), Task::Load, |_| true).unwrap()
        else {
            panic!()
        };
        assert!(lib.feeds.is_empty() && lib.saved.is_empty());
        assert!(Podcasts::default().input.is_empty());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn navigate_and_reject_incomplete_download() {
        let mut page = Podcasts::default();
        page.preview();
        page.pending
            .extend(page.library.feeds[0].episodes.iter().take(2).cloned());
        assert_eq!(page.queued(&page.rows()[1]), Some(1));
        page.pending.pop_front();
        assert_eq!(page.queued(&page.rows()[1]), Some(0));
        page.step(ROWS as isize);
        assert_eq!(page.top(), ROWS);
        page.switch(1);
        assert_eq!(page.rows().len(), 1);
        assert_eq!(page.selected, 0);
        page.switch(-1);
        let dir = tempfile::tempdir().unwrap();
        for cancel in [true, false] {
            let mut ep = page.rows()[0].clone();
            ep.url = Url::parse(&crate::download::serve("200 OK", b"short")).unwrap();
            assert!(Library::run(dir.path(), Task::Download(ep), |_| !cancel).is_err());
            assert_eq!(
                fs::read_dir(dir.path().join("Podcasts")).unwrap().count(),
                0
            );
            assert!(!dir.path().join("podcasts.json").exists());
        }
    }
    #[test]
    fn delete_only_managed_copy() {
        let mut page = Podcasts::default();
        page.preview();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let run = |task| Library::run(root, task, |_| true);
        let ep = page.library.saved[0].clone();
        let path = location(root, &ep).unwrap();
        fs::write(&path, b"other").unwrap();
        assert!(run(Task::Delete(ep.url.clone())).is_err());
        let store = |library: &Library| {
            profile::write(
                &root.join("podcasts.json"),
                &serde_json::to_vec(library).unwrap(),
            )
            .unwrap()
        };
        store(&page.library);
        assert!(run(Task::Delete(ep.url.clone())).is_err());
        assert!(path.exists());
        page.library.saved[0].bytes = Some(5);
        store(&page.library);
        let Update::Deleted(lib, deleted) = run(Task::Delete(ep.url)).unwrap() else {
            panic!()
        };
        assert_eq!(deleted, path);
        assert!(!deleted.exists());
        assert_eq!(lib.feeds.len(), 1);
        assert!(lib.saved.is_empty());
        let Update::Library(lib, _) = run(Task::Load).unwrap() else {
            panic!()
        };
        assert!(lib.saved.is_empty());
    }

    fn roundtrip(url: Url, real: bool) {
        let dir = tempfile::tempdir().unwrap();
        let run = |task| Library::run(dir.path(), task, |_| true).unwrap();
        let Update::Library(mut lib, _) = run(Task::Subscribe(url.clone())) else {
            panic!()
        };
        let ep = lib.feeds.remove(0).episodes.remove(0);
        if real {
            assert_eq!(ep.url.host_str(), Some("cdn.radio-t.com"));
        } else {
            assert!(Library::run(dir.path(), Task::Subscribe(url.clone()), |_| true).is_err());
            let Update::Library(old, _) = run(Task::Load) else {
                panic!()
            };
            assert_eq!(old.feeds[0].episodes[0].url, ep.url);
        }
        run(Task::Download(ep.clone()));
        let feed_id = audio::episode_id(&url);
        run(Task::Remove(url));
        let Update::Library(lib, _) = run(Task::Load) else {
            panic!()
        };
        assert!(lib.feeds.is_empty());
        assert_eq!(lib.saved.len(), 1);
        assert_eq!(lib.ids.get(&audio::episode_id(&ep.url)), Some(&feed_id));
        let Update::Play(row) = run(Task::Play(lib.saved[0].clone())) else {
            panic!()
        };
        assert_eq!(row.track.title, ep.title);
        if real {
            let size = row.track.path.metadata().unwrap().len();
            let source = row.track.decode().unwrap();
            eprintln!("{}: {size} bytes, {:?}", ep.title, source.total_duration());
            assert!(source.take(96000).any(|v| v != 0.));
        } else {
            fs::remove_file(&row.track.path).unwrap();
            assert!(matches!(run(Task::Play(ep)), Update::Missing(_)));
            let Update::Library(old, _) = run(Task::Load) else {
                panic!()
            };
            assert!(old.saved.is_empty());
        }
    }
    #[test]
    fn offline_after_unsubscribe() {
        let audio = crate::download::serve(
            "200 OK",
            include_bytes!("../../../../scripts/fixtures/tone.flac"),
        );
        let xml = format!(
            r#"<rss><channel><item><title>Episode</title><enclosure url="{audio}/tone.flac"/></item></channel></rss>"#
        );
        roundtrip(
            Url::parse(&crate::download::serve("200 OK", xml.as_bytes())).unwrap(),
            false,
        );
    }
    #[test]
    #[ignore = "Explicit Radio-T stream only"]
    fn radio_t_stream() {
        if std::env::var("YARIXAMP_TEST_RADIO_T").as_deref() != Ok("1") {
            return;
        }
        let feed = podcast::fetch(Url::parse(RADIO_T).unwrap()).unwrap();
        let ep = &feed.episodes[0];
        assert_eq!(ep.url.host_str(), Some("cdn.radio-t.com"));
        let mut tuner = yarixamp_core::live::Tuner::desktop(ep.url.as_str(), 60.);
        let source = loop {
            if let Some(source) = tuner.poll().unwrap() {
                break source;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let clock = tuner.timeline().unwrap();
        eprintln!(
            "{} episodes, {} at {} / {} seconds, {} kbps",
            feed.episodes.len(),
            ep.title,
            clock.position,
            clock.duration,
            tuner.info().bitrate
        );
        assert!(!clock.live && clock.position >= 59. && clock.duration > 60.);
        assert!(source.take(96000).any(|v| v != 0.));
    }
    #[test]
    #[ignore = "Explicit live download only"]
    fn radio_t() {
        if std::env::var("YARIXAMP_TEST_RADIO_T").as_deref() == Ok("1") {
            roundtrip(Url::parse(RADIO_T).unwrap(), true);
        }
    }
}
