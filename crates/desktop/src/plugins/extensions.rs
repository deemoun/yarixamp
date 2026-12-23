use super::*;
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
unsafe extern "C" {
    fn desktop_extension_menu(json: *const c_char, popup: bool);
}

pub struct Request {
    token: Uuid,
    event: Value,
    tx: mpsc::Sender<Value>,
    at: Instant,
}
impl Request {
    pub fn send(token: Uuid, event: Value) -> std::result::Result<Value, &'static str> {
        let timeout = if event["event"] == "track_info" {
            2
        } else {
            12
        };
        let (tx, rx) = mpsc::channel();
        macos::dispatch(Message::PluginRequest(Self {
            token,
            event,
            tx,
            at: Instant::now(),
        }));
        rx.recv_timeout(Duration::from_secs(timeout))
            .ok()
            .filter(|v| v["error"].is_null())
            .ok_or("Plug-in unavailable. Check settings and network access.")
    }
}

#[derive(Default)]
pub(super) struct Extensions {
    source: bool,
    resolve: bool,
    owner: String,
    menu: bool,
    items: Vec<(String, String)>,
    selection: bool,
    last: Option<Vec<u64>>,
    serial: u64,
    requests: Vec<Request>,
    changed: bool,
    pub windows: BTreeMap<String, String>,
}
pub(super) fn valid(id: &str, len: usize) -> bool {
    !id.is_empty()
        && id.len() <= len
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
fn menu(v: &Value) -> Option<Vec<(String, String)>> {
    let mut items = vec![];
    for item in v["items"].as_array()? {
        let id = item["id"].as_str()?;
        let title = item["title"].as_str()?.trim();
        if items.len() == 8
            || !valid(id, 64)
            || title.is_empty()
            || items.iter().any(|(key, _): &(String, String)| key == id)
        {
            return None;
        }
        items.push((id.into(), title.chars().take(80).collect()))
    }
    Some(items)
}
impl Extensions {
    pub fn reset_selection(&mut self) {
        self.last = None
    }
    pub fn configure(&mut self, p: &Package, requires: &[String]) {
        let has = |s: &str| requires.iter().any(|r| r == s);
        self.resolve = has("track.resolve");
        self.source = has("library.source") && self.resolve;
        self.owner = format!("plugin://{}/", p.id);
        self.menu = has("menu.items");
        self.selection = has("playlist.selection");
    }
    pub(super) fn owns(&self, url: &Value) -> bool {
        url.as_str().is_some_and(|u| {
            !self.owner.is_empty()
                && u.len() <= 2048
                && u.strip_prefix(&self.owner).is_some_and(|s| {
                    let path = if let Some((p, n)) = s.split_once("?copy=") {
                        if n.starts_with('0')
                            || !n.bytes().all(|b| b.is_ascii_digit())
                            || n.parse::<u32>().is_err()
                        {
                            return false;
                        }
                        p
                    } else {
                        s
                    };
                    !path.is_empty() && !path.contains(['?', '#', '\0'])
                })
        })
    }
}
impl App {
    pub(super) fn plugin_enqueue(&mut self, token: Uuid, v: &Value) {
        let Some(h) = self
            .plugins
            .entries
            .iter_mut()
            .filter_map(|e| e.host.as_mut())
            .find(|h| h.token == token)
        else {
            return;
        };
        let list = &self.view.editor.list;
        if self.view.editor.busy || list.rows.len() >= 100_000 {
            return h.reject(v, "limit");
        }
        let Some(raw) = v["url"].as_str().filter(|s| s.len() <= 8192) else {
            return h.reject(v, "invalid");
        };
        let Ok(url) = url::Url::parse(raw) else {
            return h.reject(v, "invalid");
        };
        let row = match url.scheme() {
            "file" => {
                let Ok(path) = url.to_file_path() else {
                    return h.reject(v, "invalid");
                };
                // Only duplicate user-opened files. Never probe arbitrary paths on a tool's behalf.
                let Some(source) = list.rows.iter().find(|r| r.local() && r.track.path == path)
                else {
                    return h.reject(v, "denied");
                };
                let mut copy = (**source).clone();
                copy.id = crate::list::next_id();
                std::sync::Arc::new(copy)
            }
            "http" | "https" | "plugin" => {
                if !h.online
                    || (url.scheme() == "plugin"
                        && !(h.api.ext.resolve && h.api.ext.owns(&v["url"])))
                {
                    return h.reject(v, "denied");
                }
                match self.servers.plugin_row(token, url, v) {
                    Ok(row) => row,
                    Err(code) => return h.reject(v, code),
                }
            }
            _ => return h.reject(v, "invalid"),
        };
        self.insert_tracks(vec![row], false, None);
        self.redraw();
    }
}
impl Manager {
    pub fn request(&mut self, mut req: Request) {
        let Some(h) = self
            .entries
            .iter_mut()
            .filter_map(|e| e.host.as_mut())
            .find(|h| h.token == req.token)
        else {
            return;
        };
        let ext = &mut h.api.ext;
        ext.requests.retain(|r| r.at.elapsed().as_secs() < 12);
        let allowed = match req.event["event"].as_str() {
            Some("resolve" | "track_info") => ext.resolve,
            Some("browse" | "search") => ext.source,
            _ => false,
        };
        if !allowed || req.at.elapsed().as_secs() >= 12 || ext.requests.len() >= 8 {
            return;
        }
        if matches!(req.event["event"].as_str(), Some("resolve" | "track_info"))
            && (!h.online || !ext.owns(&req.event["url"]))
        {
            return;
        }
        if req.event["event"] != "resolve" {
            ext.serial += 1;
            req.event["request"] = json!(ext.serial);
        }
        let event = req.event.clone();
        ext.requests.push(req);
        h.post(event);
    }
}
impl Host {
    pub(super) fn extension_reply(&mut self, v: &Value) {
        let ext = &mut self.api.ext;
        match v["cmd"].as_str() {
            Some("menu") if ext.menu => {
                if let Some(items) = menu(v) {
                    ext.items = items
                } else {
                    self.reject(v, "invalid")
                }
            }
            Some("library_changed") if ext.source => ext.changed = true,
            Some("items" | "resolved" | "track_info") => {
                let Some(i) = ext.requests.iter().position(|r| {
                    if v["cmd"] != "resolved" {
                        if (v["cmd"] == "track_info") != (r.event["event"] == "track_info") {
                            return false;
                        }
                        r.event["request"].is_u64() && r.event["request"] == v["request"]
                    } else {
                        r.event["event"] == "resolve" && r.event["url"] == v["url"]
                    }
                }) else {
                    return;
                };
                let req = ext.requests.remove(i);
                if v["items"].as_array().is_some_and(|rows| {
                    rows.iter()
                        .any(|r| !r["folder"].is_string() && !ext.owns(&r["url"]))
                }) {
                    return;
                }
                let _ = req.tx.send(v.clone());
            }
            _ => {}
        }
    }
}

fn selection(owner: Uuid, list: &crate::list::List, mut event: Value) -> Value {
    let mut tracks = vec![];
    let mut size = 0;
    for (i, (row, _)) in list
        .rows
        .iter()
        .zip(&list.selected)
        .enumerate()
        .filter(|(_, (_, flag))| **flag != 0)
    {
        let mut track = json!({"index":i+1,"title":row.track.title,"artist":row.track.artist,"duration":row.duration,"stream":!row.local(),"url":row_url(row,owner)});
        if row.local() {
            track["file"] = json!(row.track.path);
            track["url"] = track["file"].clone()
        }
        size += track.to_string().len() + 1;
        if size > 60000 {
            event["truncated"] = json!(true);
            break;
        }
        tracks.push(track);
    }
    event["tracks"] = json!(tracks);
    event
}
impl App {
    pub(crate) fn plugin_selection(&mut self) {
        let list = &self.view.editor.list;
        for h in self
            .plugins
            .entries
            .iter_mut()
            .filter_map(|e| e.host.as_mut())
            .filter(|h| h.api.ext.selection)
        {
            let ids = list
                .rows
                .iter()
                .zip(&list.selected)
                .filter(|(_, flag)| **flag != 0)
                .map(|(r, _)| r.id)
                .collect::<Vec<_>>();
            if h.api.ext.last.as_ref() != Some(&ids) {
                h.api.ext.last = Some(ids);
                h.post(selection(h.token, list, json!({"event":"selection"})))
            }
        }
    }
    pub(super) fn extension_action(&mut self, name: &str) -> bool {
        let Some(rest) = name.strip_prefix("plugins-ext:") else {
            return false;
        };
        let Some((token, id)) = rest.split_once(':') else {
            return true;
        };
        let Some(e) = self.plugins.entries.iter_mut().find(|e| {
            e.host
                .as_ref()
                .is_some_and(|h| h.token.to_string() == token)
        }) else {
            return true;
        };
        let h = e.host.as_mut().unwrap();
        if id == "@source" && h.api.ext.source {
            let token = h.token;
            let title = e.package.as_ref().unwrap().title.clone();
            self.plugin_source(token, title)
        } else if let Some(key) = id.strip_prefix("@window:") {
            if key == "@skin" {
                h.show_skin()
            } else {
                h.ui(&json!({"cmd":"window_show","window":key}))
            }
        } else if h.api.ext.items.iter().any(|(k, _)| k == id) {
            h.post(selection(
                h.token,
                &self.view.editor.list,
                json!({"event":"menu_click","id":id}),
            ))
        }
        true
    }
    pub(crate) fn plugin_popup(&self) {
        self.extension_menu(true)
    }
    fn extension_menu(&self, popup: bool) {
        let mut items = vec![];
        for e in &self.plugins.entries {
            let Some(h) = &e.host else { continue };
            let mut add = |id: &str, title: &str| {
                items.push(json!([title, format!("plugins-ext:{}:{id}", h.token)]))
            };
            if !popup {
                if h.api.ext.source {
                    add(
                        "@source",
                        &format!("Library — {}", e.package.as_ref().unwrap().title),
                    )
                }
                for (key, title) in &h.api.ext.windows {
                    add(&format!("@window:{key}"), title)
                }
            }
            for (key, title) in &h.api.ext.items {
                add(key, title)
            }
        }
        let json = CString::new(json!(items).to_string()).unwrap();
        unsafe { desktop_extension_menu(json.as_ptr(), popup) }
    }
    pub(crate) fn extension_menus(&mut self) {
        let sources = self
            .plugins
            .entries
            .iter()
            .filter_map(|e| {
                let h = e.host.as_ref()?;
                h.api
                    .ext
                    .source
                    .then(|| (h.token, e.package.as_ref().unwrap().title.clone()))
            })
            .collect::<Vec<_>>();
        if sources != self.library.plugin_sources {
            self.library.plugin_sources = sources;
            self.library.redraw();
        }
        if let Some(token) = self.servers.plugin {
            if let Some(h) = self
                .plugins
                .entries
                .iter_mut()
                .filter_map(|e| e.host.as_mut())
                .find(|h| h.token == token)
            {
                if std::mem::take(&mut h.api.ext.changed) {
                    self.servers.reload_plugin(token)
                }
            } else {
                self.disconnect_source()
            }
        }
        self.extension_menu(false);
    }
}

#[test]
fn validate_menus_and_sources() {
    let item = json!({"id":"tags","title":"Finder Tags…"});
    assert!(menu(&json!({"items":[item]})).is_some());
    assert!(menu(&json!({"items":[item,item]})).is_none());
    let ext = Extensions {
        owner: "plugin://org.example/".into(),
        ..Default::default()
    };
    assert!(ext.owns(&json!("plugin://org.example/item")));
    assert!(ext.owns(&json!("plugin://org.example/item?copy=2")));
    for url in [
        "plugin://org.example/item?copy=02",
        "plugin://org.example/item?copy=1&token=x",
        "plugin://org.example/",
        "plugin://org.example.bad/item",
        "plugin://org.example/item?token=x",
        "file:///etc/passwd",
    ] {
        assert!(!ext.owns(&json!(url)))
    }
}

#[test]
#[ignore = "Requires signed helpers and the Library Example package"]
fn library_protocol() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut manager = Manager::open(tmp.path(), &State::default())?;
    let bundle = std::path::absolute(
        "../../plugins/gen_library_example/build/Library Example.macampplugin",
    )?;
    manager.install(&bundle, |_| true)?;
    let helpers = PathBuf::from(std::env::var("YARIXAMP_TEST_APP")?).join("Contents/Helpers");
    for online in [false, true] {
        let e = &mut manager.entries[0];
        let p = e.package.as_ref().unwrap();
        let g = p.general.as_ref().unwrap();
        let (tx, rx) = mpsc::channel();
        let mut h = Host::start(
            e.path.clone(),
            g.tool.clone(),
            online,
            helpers.join(if online {
                "NetworkPluginHost"
            } else {
                "PluginHost"
            }),
            move |_, event| {
                let _ = tx.send(event);
            },
        );
        h.api.configure(p, &g.requires);
        h.post(json!({"event":"hello","offline":!online,"settings":{"music_url":"http://127.0.0.1:8000/"}}));
        let token = h.token;
        e.host = Some(h);
        let mut query = |event: Value| -> Result<Value> {
            let (tx, reply) = mpsc::channel();
            manager.request(Request {
                token,
                event,
                tx,
                at: Instant::now(),
            });
            if let Err(mpsc::TryRecvError::Disconnected) = reply.try_recv() {
                return Ok(Value::Null);
            }
            let Event::Command(v) = rx.recv_timeout(Duration::from_secs(4))? else {
                panic!("Library process failed")
            };
            manager.event(token, Event::Command(v), &State::default())?;
            Ok(reply.recv_timeout(Duration::from_secs(1))?)
        };
        let page = query(json!({"event":"browse","folder":"playlist/road-trip","offset":0}))?;
        assert_eq!(page["more"], true);
        let next = query(json!({"event":"browse","folder":"playlist/road-trip","offset":2}))?;
        assert_eq!(next["items"][0]["title"], "Two");
        let found = query(json!({"event":"search","query":"second","offset":0}))?;
        assert_eq!(found["items"][0]["title"], "Three");
        let info = query(json!({"event":"track_info","url":found["items"][0]["url"]}))?;
        if online {
            assert_eq!(info["album"], "Second Album");
            assert_eq!(info["art"], "http://127.0.0.1:8000/cover.jpg")
        } else {
            assert!(info.is_null())
        }
        let stream = query(json!({"event":"resolve","url":found["items"][0]["url"]}))?;
        if online {
            assert_eq!(stream["stream"], "http://127.0.0.1:8000/three.mp3")
        } else {
            assert!(stream.is_null())
        }
        assert!(query(json!({"event":"resolve","url":"plugin://other/track/one"}))?.is_null());
    }
    Ok(())
}
