//! Session-only media servers. Opening the panel has no network side effects.
pub mod stream;
mod subsonic;
mod upnp;
use super::*;
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use url::Url;
use yarixamp_core::playback::Track;

type Result<T> = std::result::Result<T, &'static str>;
type Response = ureq::http::Response<ureq::Body>;
const LIMIT: u64 = 8 * 1024 * 1024;
const MAX: usize = 10000;

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(6)))
        .timeout_resolve(Some(Duration::from_secs(6)))
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(concat!("YarixAmp/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}
fn bytes(mut response: Response) -> Result<Vec<u8>> {
    if !response.status().is_success() {
        return Err("The server redirected or rejected the request");
    }
    response
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .read_to_vec()
        .map_err(|_| "Server reply too large or incomplete")
}
fn web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}
struct Connection {
    active: AtomicBool,
    account: Mutex<Option<subsonic::Account>>,
    agent: ureq::Agent,
}
impl Connection {
    fn new(account: Option<subsonic::Account>) -> Arc<Self> {
        Arc::new(Self {
            active: AtomicBool::new(true),
            account: Mutex::new(account),
            agent: agent(),
        })
    }
    fn close(&self) {
        self.active.store(false, Ordering::Release);
        self.account.lock().unwrap().take();
    }
    fn check(&self) -> Result<()> {
        if self.active.load(Ordering::Acquire) {
            Ok(())
        } else {
            Err("Disconnected")
        }
    }
    fn get(&self, url: &Url) -> Result<Vec<u8>> {
        self.check()?;
        let response = self
            .agent
            .get(url.as_str())
            .call()
            .map_err(|_| "Cannot read from server")?;
        bytes(response)
    }
}
enum Resource {
    Plugin(uuid::Uuid, String),
    Song(String, Option<String>),
    File(Url, Option<Url>),
}
pub struct Media {
    connection: Arc<Connection>,
    resource: Resource,
    pub album: String,
    artwork: Mutex<Option<Url>>,
}
fn art_url(reply: &Value) -> Option<Url> {
    Url::parse(reply["art"].as_str()?).ok().filter(web)
}
impl Media {
    pub(crate) fn owned_url(&self, owner: uuid::Uuid) -> Option<&str> {
        match &self.resource {
            Resource::Plugin(token, url) if *token == owner => Some(url),
            _ => None,
        }
    }
    pub fn plugin_info(&self) -> Option<Value> {
        let Resource::Plugin(token, url) = &self.resource else {
            return None;
        };
        self.connection.check().ok()?;
        let reply = plugins::Request::send(*token, json!({"event":"track_info","url":url})).ok()?;
        self.connection.check().ok()?;
        for field in [
            "track",
            "disc",
            "year",
            "channels",
            "bitrate",
            "size",
            "sampleRate",
        ] {
            if reply.get(field).is_some_and(|v| !v.is_u64()) {
                return None;
            }
        }
        for field in ["title", "artist", "album", "genre", "format", "path", "art"] {
            if reply.get(field).is_some_and(|v| !v.is_string()) {
                return None;
            }
        }
        if reply
            .get("duration")
            .is_some_and(|v| v.as_f64().is_none_or(|d| d < 0.))
        {
            return None;
        }
        if let Some(art) = art_url(&reply) {
            *self.artwork.lock().unwrap() = Some(art)
        }
        Some(reply)
    }
    fn audio(self: &Arc<Self>) -> Result<Url> {
        self.connection.check()?;
        match &self.resource {
            Resource::Plugin(token, url) => {
                let reply = plugins::Request::send(*token, json!({"event":"resolve","url":url}))?;
                let stream = reply["stream"]
                    .as_str()
                    .and_then(|u| Url::parse(u).ok())
                    .filter(web)
                    .ok_or("Invalid plug-in stream")?;
                self.connection.check()?;
                *self.artwork.lock().unwrap() = art_url(&reply);
                macos::dispatch(Message::PluginArt(self.clone()));
                Ok(stream)
            }
            Resource::Song(id, _) => self
                .connection
                .url("stream", &[("id", id), ("format", "raw")]),
            Resource::File(url, _) => Ok(url.clone()),
        }
    }
    pub fn cover(&self) -> Result<Vec<u8>> {
        let url = match &self.resource {
            Resource::Song(_, Some(id)) => self
                .connection
                .url("getCoverArt", &[("id", id), ("size", "800")])?,
            Resource::File(_, Some(url)) => url.clone(),
            Resource::Plugin(..) => match self.artwork.lock().unwrap().clone() {
                Some(url) => url,
                None => return Ok(vec![]),
            },
            _ => return Ok(vec![]),
        };
        self.connection.get(&url)
    }
    pub fn connected(&self) -> bool {
        self.connection.check().is_ok()
    }
}
#[derive(Clone)]
enum Page {
    Plugin(uuid::Uuid, String, bool),
    Artists,
    Artist(String),
    Album(String),
    Lists,
    List(String),
    Search(String),
    Discover,
    Device(Url),
    Folder(upnp::Server, String),
}
struct Entry {
    label: String,
    target: Target,
}
enum Target {
    Open(Page),
    Track(Arc<list::Row>),
}
fn folder(label: &str, page: Page) -> Entry {
    Entry {
        label: format!("▸  {label}"),
        target: Target::Open(page),
    }
}
fn song(
    connection: &Arc<Connection>,
    resource: Resource,
    title: &str,
    artist: &str,
    album: &str,
    duration: f64,
) -> Entry {
    let id = list::next_id();
    let duration = if (0.0..86400.).contains(&duration) {
        duration
    } else {
        0.
    };
    let row = list::Row {
        audio_info: None,
        song: None,
        id,
        duration,
        remote: Some(Arc::new(Media {
            connection: connection.clone(),
            resource,
            album: album.into(),
            artwork: Mutex::default(),
        })),
        track: Track {
            // A non-file identity for queue deduplication. Never put request URLs in Track.
            path: format!("/dev/null/remote-{id}").into(),
            title: if title.is_empty() {
                "Unknown track".into()
            } else {
                title.into()
            },
            artist: artist.into(),
            start: 0.,
            end: None,
        },
    };
    let mut label = row.label();
    if !album.is_empty() {
        label.push_str(&format!("   ·   {album}"))
    }
    if duration > 0. {
        label.push_str(&format!(
            "   {:02}:{:02}",
            duration as u64 / 60,
            duration as u64 % 60
        ))
    }
    Entry {
        label,
        target: Target::Track(Arc::new(row)),
    }
}
impl Page {
    fn load(&self, c: &Arc<Connection>) -> Result<Vec<Entry>> {
        c.check()?;
        match self {
            Self::Plugin(token, value, search) => plugin_page(c, *token, value, *search),
            Self::Discover => upnp::discover(c),
            Self::Device(location) => upnp::device(c, location),
            Self::Folder(server, id) => upnp::browse(c, server, id),
            _ => subsonic::browse(c, self),
        }
    }
}
unsafe extern "C" {
    fn servers_open();
    fn servers_show(json: *const c_char);
}
#[derive(serde::Deserialize)]
pub struct Action {
    action: String,
    #[serde(default)]
    server: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    query: String,
    #[serde(default)]
    rows: Vec<usize>,
}
#[unsafe(no_mangle)]
unsafe extern "C" fn desktop_servers(input: *const c_char) {
    if !input.is_null()
        && let Ok(action) = serde_json::from_slice(unsafe { CStr::from_ptr(input) }.to_bytes())
    {
        macos::dispatch(Message::ServerAction(action));
    }
}
#[derive(Default)]
pub struct Browser {
    connection: Option<Arc<Connection>>,
    history: Vec<(String, Vec<Entry>)>,
    rows: Vec<Entry>,
    title: String,
    busy: bool,
    subsonic: bool,
    pub plugin: Option<uuid::Uuid>,
}
pub struct Update(Arc<Connection>, String, Result<Vec<Entry>>, bool);
impl Browser {
    pub(crate) fn plugin_row(
        &mut self,
        token: uuid::Uuid,
        url: Url,
        v: &Value,
    ) -> Result<Arc<list::Row>> {
        if self.connection.is_some() && self.plugin != Some(token) {
            return Err("denied");
        }
        let resource = if url.scheme() == "plugin" {
            Resource::Plugin(token, v["url"].as_str().ok_or("invalid")?.into())
        } else if web(&url) {
            Resource::File(url.clone(), None)
        } else {
            return Err("invalid");
        };
        let title = v["title"].as_str().unwrap_or_else(|| {
            if url.scheme() == "plugin" {
                url.path().trim_start_matches('/')
            } else {
                url.host_str().unwrap_or("Stream")
            }
        });
        let artist = v["artist"].as_str().unwrap_or_default();
        let duration = v["duration"].as_f64().unwrap_or_default();
        if title.chars().count() > 200
            || artist.chars().count() > 200
            || !(0.0..86400.).contains(&duration)
        {
            return Err("invalid");
        }
        self.plugin = Some(token);
        let connection = self.connection.get_or_insert_with(|| Connection::new(None));
        let Target::Track(row) = song(connection, resource, title, artist, "", duration).target
        else {
            unreachable!()
        };
        Ok(row)
    }

    fn render(&self, status: &str) {
        let labels: Vec<_> = self.rows.iter().map(|r| &r.label).collect();
        let json = json!({"title":self.title,"status":status,"rows":labels,"busy":self.busy,"back":!self.history.is_empty(),"plugin":self.plugin.is_some(),"account":self.subsonic,"connected":self.connection.is_some()});
        unsafe { servers_show(CString::new(json.to_string()).unwrap().as_ptr()) }
    }
    pub fn reload_plugin(&mut self, token: uuid::Uuid) {
        if self.plugin == Some(token) && !self.busy {
            self.load(
                Page::Plugin(token, String::new(), false),
                "Library".into(),
                true,
            )
        }
    }
    pub fn disconnect(&mut self) {
        if let Some(c) = self.connection.take() {
            c.close()
        }
        *self = Self::default();
    }
    fn load(&mut self, page: Page, title: String, root: bool) {
        let Some(c) = self.connection.clone() else {
            return;
        };
        self.busy = true;
        self.render("Loading…");
        thread::spawn(move || {
            let result = page.load(&c);
            macos::dispatch(Message::ServerUpdate(Update(c, title, result, root)));
        });
    }
    pub fn update(&mut self, Update(c, title, result, root): Update) {
        if !self.connection.as_ref().is_some_and(|v| Arc::ptr_eq(v, &c)) {
            return;
        }
        self.busy = false;
        match result {
            Ok(rows) => {
                if root {
                    self.history.clear()
                } else {
                    if self.history.len() >= 16 {
                        self.history.remove(0);
                    }
                    self.history.push((
                        std::mem::take(&mut self.title),
                        std::mem::take(&mut self.rows),
                    ));
                }
                self.rows = rows;
                self.title = title;
                self.render(&format!("{} items", self.rows.len()));
            }
            Err(e) => {
                if root && self.rows.is_empty() {
                    self.disconnect()
                }
                self.render(e)
            }
        }
    }
}
impl App {
    pub fn plugin_source(&mut self, token: uuid::Uuid, title: String) {
        self.open_servers();
        if self.servers.connection.is_some() && self.servers.plugin != Some(token) {
            if !profile::confirm(
                "Disconnect the current server and remove its tracks from the queue?",
            ) {
                return;
            }
            self.disconnect_source();
        }
        let b = &mut self.servers;
        if b.busy {
            return;
        }
        b.connection.get_or_insert_with(|| Connection::new(None));
        b.plugin = Some(token);
        b.load(Page::Plugin(token, String::new(), false), title, true);
    }
    pub fn open_servers(&self) {
        unsafe { servers_open() }
    }
    pub fn disconnect_source(&mut self) {
        self.servers.disconnect();
        if self
            .view
            .editor
            .list
            .rows
            .iter()
            .any(|r| r.id == self.state.current && r.remote.is_some())
        {
            self.send(Command::Stop)
        }
        let list = &mut self.view.editor.list;
        if list.rows.iter().any(|r| r.remote.is_some()) {
            let order: Vec<_> = list
                .rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.remote.is_none())
                .map(|(i, _)| i)
                .collect();
            list.apply(order);
            self.changed(false);
            self.redraw();
        }
        self.servers.render("Offline");
    }
    pub fn server_action(&mut self, action: Action) {
        let cmd = action.action.as_str();
        if matches!(cmd, "Disconnect" | "Connect" | "Discover") {
            self.disconnect_source();
            if cmd == "Disconnect" {
                return;
            }
        }
        let b = &mut self.servers;
        if b.busy {
            return;
        }
        match cmd {
            "Connect" => {
                let account =
                    match subsonic::Account::new(&action.server, action.user, action.password) {
                        Ok(a) => a,
                        Err(e) => return b.render(e),
                    };
                b.connection = Some(Connection::new(Some(account)));
                b.subsonic = true;
                b.load(Page::Artists, "Artists".into(), true)
            }
            "Discover" => {
                b.connection = Some(Connection::new(None));
                b.load(Page::Discover, "UPnP / DLNA".into(), true)
            }
            "Artists" if b.subsonic => b.load(Page::Artists, "Artists".into(), true),
            "Playlists" if b.subsonic => b.load(Page::Lists, "Playlists".into(), true),
            "Search" if b.plugin.is_some() && !action.query.trim().is_empty() => b.load(
                Page::Plugin(b.plugin.unwrap(), action.query, true),
                "Search results".into(),
                false,
            ),
            "Search" if b.subsonic && !action.query.trim().is_empty() => {
                b.load(Page::Search(action.query), "Search results".into(), false)
            }
            "Back" => {
                if let Some((title, rows)) = b.history.pop() {
                    b.title = title;
                    b.rows = rows;
                    b.render("")
                }
            }
            "Open" | "Play" | "Enqueue" => {
                if action.rows.len() == 1
                    && let Some(Entry {
                        label,
                        target: Target::Open(page),
                    }) = b.rows.get(action.rows[0])
                {
                    return b.load(page.clone(), label.clone(), false);
                }
                let rows: Vec<_> = action
                    .rows
                    .iter()
                    .filter_map(|&i| match &b.rows.get(i)?.target {
                        Target::Track(row) => {
                            let mut item = (**row).clone();
                            item.id = list::next_id();
                            Some(Arc::new(item))
                        }
                        _ => None,
                    })
                    .collect();
                if rows.is_empty() {
                    return b.render("Select tracks or open one folder");
                }
                if self.view.editor.busy {
                    return b.render("Wait for the current import");
                }
                b.render(&format!("{} tracks sent to player", rows.len()));
                self.imported(Ok(rows), cmd != "Enqueue");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;

fn plugin_page(
    c: &Arc<Connection>,
    token: uuid::Uuid,
    value: &str,
    search: bool,
) -> Result<Vec<Entry>> {
    let mut rows = vec![];
    for _ in 0..128 {
        c.check()?;
        let mut query = if search {
            json!({"event":"search","query":value})
        } else {
            json!({"event":"browse","folder":value})
        };
        query["offset"] = json!(rows.len());
        let reply = plugins::Request::send(token, query)?;
        let items = reply["items"]
            .as_array()
            .ok_or("Invalid library response")?;
        if rows.len() + items.len() > MAX {
            return Err("Too many results. Narrow the search");
        }
        for item in items {
            let text = |key: &str| {
                item[key]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(200)
                    .collect::<String>()
            };
            let title = text("title");
            if title.is_empty() {
                return Err("Missing title");
            }
            rows.push(
                if let Some(id) = item["folder"]
                    .as_str()
                    .filter(|s| !s.is_empty() && s.len() <= 1024)
                {
                    folder(&title, Page::Plugin(token, id.to_owned(), false))
                } else {
                    let url = item["url"].as_str().ok_or("Missing plug-in URL")?;
                    song(
                        c,
                        Resource::Plugin(token, url.into()),
                        &title,
                        &text("artist"),
                        &text("album"),
                        item["duration"].as_f64().unwrap_or_default(),
                    )
                },
            );
        }
        if reply["more"] != true || items.is_empty() {
            return Ok(rows);
        }
    }
    Err("Too many library pages")
}
