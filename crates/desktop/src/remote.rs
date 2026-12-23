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
    Song(String, Option<String>),
    File(Url, Option<Url>),
}
pub struct Media {
    connection: Arc<Connection>,
    resource: Resource,
    pub album: String,
}
impl Media {
    fn audio(&self) -> Result<Url> {
        self.connection.check()?;
        match &self.resource {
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
        id,
        duration,
        remote: Some(Arc::new(Media {
            connection: connection.clone(),
            resource,
            album: album.into(),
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
}
pub struct Update(Arc<Connection>, String, Result<Vec<Entry>>, bool);
impl Browser {
    fn render(&self, status: &str) {
        let labels: Vec<_> = self.rows.iter().map(|r| &r.label).collect();
        let json = json!({"title":self.title,"status":status,"rows":labels,"busy":self.busy,"back":!self.history.is_empty(),"account":self.subsonic,"connected":self.connection.is_some()});
        unsafe { servers_show(CString::new(json.to_string()).unwrap().as_ptr()) }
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
    pub fn open_servers(&self) {
        unsafe { servers_open() }
    }
    pub fn server_action(&mut self, action: Action) {
        let cmd = action.action.as_str();
        if matches!(cmd, "Disconnect" | "Connect" | "Discover") {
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
