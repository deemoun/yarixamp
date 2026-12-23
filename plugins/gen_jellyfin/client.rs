use super::media::*;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
#[path = "catalog.rs"]
mod catalog;
#[path = "editor.rs"]
mod editor;
use catalog::{convert, entry, id};
const ID: &str = "com.yarixamp.plugin.jellyfin";
const OFF: &str = "Jellyfin is offline.";
const OUT: &str = "Sign in to Jellyfin under Plug-ins > General Purpose > Configure.";
const INVALID: &str = "Enter your Jellyfin HTTPS address.";
fn address(input: &str) -> Result<String> {
    let s = input.trim();
    if s.is_empty() {
        return Err(INVALID);
    }
    let mut url = url::Url::parse(&if s.contains("://") {
        s.into()
    } else {
        format!("https://{s}")
    })
    .map_err(|_| INVALID)?;
    url.set_query(None);
    url.set_fragment(None);
    let path = url
        .path()
        .split('/')
        .filter(|v| !v.is_empty())
        .take_while(|v| *v != "web")
        .collect::<Vec<_>>()
        .join("/");
    url.set_path(&path);
    let base = url.as_str().trim_end_matches('/').to_owned();
    Web::new(&base, vec![], Arc::default()).map_err(|_| INVALID)?;
    Ok(base)
}
fn client(server: &str, device: &str, token: Option<&str>, live: Arc<AtomicBool>) -> Result<Web> {
    let uuid = uuid::Uuid::parse_str(device)
        .map_err(|_| BAD)?
        .to_string()
        .to_uppercase();
    let mut auth = format!(
        "MediaBrowser Client=\"YarixAmp\", Device=\"Mac\", DeviceId=\"{uuid}\", Version=\"1.0.0\""
    );
    if let Some(t) = token {
        if !valid_token(t) {
            return Err(BAD);
        }
        auth += &format!(", Token=\"{t}\"");
    }
    Web::new(server, vec![("Authorization", auth)], live)
}
fn authenticate(
    server: &str,
    settings: &Value,
    quick: bool,
    active: Arc<AtomicBool>,
) -> Result<Value> {
    let device = uuid::Uuid::new_v4().to_string().to_uppercase();
    let web = client(server, &device, None, active.clone())?;
    let result = if quick {
        if web.get("/QuickConnect/Enabled")? != true {
            return Err("Quick Connect is disabled.");
        }
        let pair = web.json("POST", "/QuickConnect/Initiate", None)?;
        let code = text(&pair["Code"]);
        let secret = text(&pair["Secret"]);
        if !(4..=12).contains(&code.len())
            || !code.bytes().all(|b| b.is_ascii_digit())
            || !valid_token(secret)
        {
            return Err(BAD);
        }
        status(&format!("Approve code {code} in Jellyfin."));
        let start = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(3));
            if start.elapsed().as_secs() >= 300 {
                return Err("Quick Connect expired.");
            }
            if web.get(&format!("/QuickConnect/Connect?secret={}", param(secret)))?["Authenticated"]
                == true
            {
                break;
            }
        }
        web.json(
            "POST",
            "/Users/AuthenticateWithQuickConnect",
            Some(json!({"Secret":secret})),
        )?
    } else {
        let name = text(&settings["username"]);
        if name.is_empty() {
            return Err("Enter your username.");
        }
        web.json(
            "POST",
            "/Users/AuthenticateByName",
            Some(json!({"Username":name,"Pw":text(&settings["password"])})),
        )?
    };
    id(text(&result["User"]["Id"]))?;
    if !valid_token(text(&result["AccessToken"])) {
        return Err(BAD);
    }
    Ok(
        json!({"token":result["AccessToken"],"account":{"deviceID":device,"server":server,"userID":result["User"]["Id"],"name":result["User"]["Name"]}}),
    )
}
type Page = ((String, Option<String>), Vec<Value>);
struct Client {
    web: Web,
    user: String,
    scope: String,
    cache: Option<PathBuf>,
    tracks: Option<Vec<Value>>,
    ranges: HashMap<String, Vec<Value>>,
    last: Page,
    relay: Option<Relay>,
    report: Report,
}
impl Client {
    fn open(
        server: &str,
        login: &Value,
        cache: Option<&PathBuf>,
        active: Arc<AtomicBool>,
    ) -> Result<Self> {
        let a = &login["account"];
        if a["server"] != server {
            return Err(BAD);
        }
        let user = text(&a["userID"]);
        id(user)?;
        let scope = digest(&format!("{server}\n{user}"), 16);
        let web = client(
            server,
            text(&a["deviceID"]),
            Some(text(&login["token"])),
            active,
        )?;
        let cache = cache
            .map(|p| p.join(&scope))
            .filter(|p| {
                std::fs::create_dir_all(p).is_ok() && p.symlink_metadata().is_ok_and(|m| m.is_dir())
            })
            .map(|p| p.join("music.json"));
        let mut c = Self {
            web,
            user: user.into(),
            scope,
            cache,
            tracks: None,
            ranges: HashMap::new(),
            last: Default::default(),
            relay: None,
            report: Report::default(),
        };
        c.tracks = c.read();
        Ok(c)
    }
    fn online(&self) -> bool {
        self.web.active.load(Ordering::Acquire)
    }
    fn resolve(&mut self, url: &str) -> Result<Value> {
        let (song, ext) = entry(url, &self.scope)?;
        let transcode = convert(ext);
        let path = if transcode {
            format!("/Audio/{song}/stream.mp3?audioCodec=mp3&audioBitRate=320000")
        } else {
            format!("/Audio/{song}/stream?static=true")
        };
        let mut cover = vec![];
        if let Some(album) = self
            .tracks
            .iter()
            .flatten()
            .find(|v| text(&v["url"]) == url.split('?').next().unwrap_or(""))
            .and_then(|v| v["albumID"].as_str())
        {
            cover.push(format!(
                "/Items/{album}/Images/Primary?maxWidth=600&format=Jpg"
            ));
        }
        cover.push(format!(
            "/Items/{song}/Images/Primary?maxWidth=600&format=Jpg"
        ));
        if self.relay.is_none() {
            self.relay = Some(Relay::new()?)
        }
        self.relay.as_ref().unwrap().add(
            self.web.clone(),
            Some((path, if transcode { "mp3" } else { ext }, transcode)),
            cover,
        )
    }
}
#[derive(Default)]
struct Report {
    url: String,
    session: String,
    started: bool,
    playing: bool,
    position: f64,
    last: Option<Instant>,
    tick: Option<Instant>,
}
impl Report {
    fn handle(&mut self, web: &Web, scope: &str, e: &Value) {
        let event = text(&e["event"]);
        if event == "track" && self.url == text(&e["url"]) {
            return;
        }
        if event == "track" || e["state"] == "stopped" {
            if self.started {
                self.post(web, scope, "/Stopped")
            }
            *self = Self::default();
            if event == "track" && entry(text(&e["url"]), scope).is_ok() {
                self.url = text(&e["url"]).into();
                self.session = uuid::Uuid::new_v4().to_string();
            }
            return;
        }
        if self.url.is_empty() {
            return;
        }
        let Some(pos) = e["position"].as_f64() else {
            return;
        };
        let moved = self.playing
            && pos > self.position
            && self.last.is_some_and(|t| t.elapsed().as_millis() >= 100);
        self.position = pos;
        self.last = Some(Instant::now());
        let old = self.playing;
        if event == "state" {
            self.playing = e["state"] == "playing"
        }
        if !self.started && moved && event == "state" {
            self.started = true;
            self.post(web, scope, "")
        } else if self.started
            && (old != self.playing
                || event == "seek"
                || self.tick.is_some_and(|t| t.elapsed().as_secs() >= 10))
        {
            self.post(web, scope, "/Progress")
        }
    }
    fn post(&mut self, web: &Web, scope: &str, suffix: &str) {
        let Ok((song, ext)) = entry(&self.url, scope) else {
            return;
        };
        let body = json!({"ItemId":song,"PlaySessionId":self.session,"PositionTicks":(self.position.clamp(0.,1e9)*1e7).round()as u64,"CanSeek":true,"PlayMethod":if convert(ext){"Transcode"}else{"DirectPlay"},"IsPaused":!self.playing});
        self.tick = Some(Instant::now());
        let _ = web.json("POST", &format!("/Sessions/Playing{suffix}"), Some(body));
    }
}
enum Input {
    Event(Value),
    Auth(Arc<AtomicBool>, Result<Value>),
}
#[derive(Default)]
struct Plugin {
    server: String,
    settings: Value,
    active: Arc<AtomicBool>,
    client: Option<Client>,
    cache: Option<PathBuf>,
    editor: editor::Editor,
}
impl Plugin {
    fn connect(&mut self, login: Value) -> Result<()> {
        self.client = None;
        if login.is_null() {
            status("Not signed in");
            return Ok(());
        }
        let c = Client::open(
            &self.server,
            &login,
            self.cache.as_ref(),
            self.active.clone(),
        )?;
        status(&format!(
            "{} as {}",
            if c.online() { "Connected" } else { "Offline" },
            text(&login["account"]["name"])
        ));
        self.client = Some(c);
        send(json!({"cmd":"library_changed"}));
        Ok(())
    }
    fn reset(&mut self, online: bool) {
        self.active.store(false, Ordering::Release);
        self.active = Arc::new(AtomicBool::new(online));
        self.client = None;
        self.editor = editor::Editor::default();
    }
    fn handle(&mut self, e: Value, tx: &mpsc::Sender<Input>) -> Result<()> {
        let online = self.active.load(Ordering::Acquire);
        match text(&e["event"]) {
            "hello" | "settings" => {
                let hello = e["event"] == "hello";
                if hello {
                    self.cache = e["cache"]
                        .as_str()
                        .map(PathBuf::from)
                        .filter(|p| p.is_absolute());
                    editor::hello();
                }
                self.settings = e["settings"].clone();
                let server = address(text(&self.settings["server"])).unwrap_or_default();
                if hello || server != self.server || online != (e["offline"] == false) {
                    self.reset(e["offline"] == false);
                    self.server = server;
                    if !self.server.is_empty() {
                        self.connect(load(ID, &self.server)?)?
                    }
                }
            }
            "button" => {
                if self.server.is_empty() {
                    return Err(INVALID);
                }
                match text(&e["key"]) {
                    "disconnect" => {
                        save(ID, &self.server, &Value::Null)?;
                        if let Some(c) = self.client.take() {
                            if let Some(file) = c.cache {
                                let _ = std::fs::remove_file(file);
                            }
                            if online {
                                let _ = c.web.json("POST", "/Sessions/Logout", None);
                            }
                        }
                        self.reset(online);
                        send(json!({"cmd":"setting","key":"password","value":""}));
                        status("Signed out on this Mac.");
                        send(json!({"cmd":"library_changed"}))
                    }
                    _ if !online => return Err(OFF),
                    "quick" | "login" => {
                        let quick = e["key"] == "quick";
                        let settings = self.settings.clone();
                        let server = self.server.clone();
                        self.reset(true);
                        let live = self.active.clone();
                        let tx = tx.clone();
                        if !text(&settings["password"]).is_empty() {
                            send(json!({"cmd":"setting","key":"password","value":""}));
                        }
                        status("Signing in...");
                        thread::spawn(move || {
                            let r = authenticate(&server, &settings, quick, live.clone());
                            let _ = tx.send(Input::Auth(live, r));
                        });
                    }
                    "refresh" => {
                        let c = self.client.as_mut().ok_or(OUT)?;
                        c.refresh()?;
                        status("Library refreshed.");
                        send(json!({"cmd":"library_changed"}))
                    }
                    _ => {}
                }
            }
            "browse" | "search" | "resolve" => {
                let resolve = e["event"] == "resolve";
                let mut reply = if resolve {
                    json!({"cmd":"resolved","url":e["url"]})
                } else {
                    json!({"cmd":"items","request":e["request"]})
                };
                let res = if resolve && !online {
                    Err(OFF)
                } else {
                    self.client.as_mut().ok_or(OUT).and_then(|c| {
                        if resolve {
                            c.resolve(text(&e["url"]))
                        } else {
                            c.page(&e)
                        }
                    })
                };
                match res {
                    Ok(v) => reply
                        .as_object_mut()
                        .unwrap()
                        .extend(v.as_object().unwrap().clone()),
                    Err(err) => reply["error"] = json!(err),
                }
                send(reply)
            }
            "track" | "state" | "seek" => {
                if let Some(c) = &mut self.client
                    && online
                {
                    c.report.handle(&c.web, &c.scope, &e)
                }
            }
            "window_shown" | "window_click" | "window_control" | "playlist" | "menu_click" => {
                if let Err(err) = self
                    .editor
                    .handle(self.client.as_ref().filter(|_| online), &e)
                {
                    send(json!({"cmd":"status","text":err}))
                }
            }
            _ => {}
        }
        Ok(())
    }
}
pub fn run() {
    let mut state = Plugin::default();
    let (tx, rx) = mpsc::channel();
    let input = tx.clone();
    thread::spawn(move || {
        for e in events() {
            if input.send(Input::Event(e)).is_err() {
                return;
            }
        }
        std::process::exit(0)
    });
    for input in rx {
        let result = match input {
            Input::Event(e) => state.handle(e, &tx),
            Input::Auth(live, res) if Arc::ptr_eq(&live, &state.active) => res.and_then(|v| {
                save(ID, &state.server, &v)?;
                state.connect(v)
            }),
            _ => continue,
        };
        if let Err(e) = result {
            status(e)
        }
    }
}

#[test]
fn login_edit_and_progress() -> Result<()> {
    let user = "a".repeat(32);
    let list = "1".repeat(32);
    let song = "2".repeat(32);
    let (base, server) = fixture(vec![
        (
            "POST /Users/AuthenticateByName",
            json!({"User":{"Id":user,"Name":"demo"},"AccessToken":"fixture-token"}),
        ),
        ("POST /Playlists ", json!({"Id":list})),
        ("GET /Items/111", json!({"Id":list,"Name":"Mix"})),
        (
            "GET /Playlists/111",
            json!({"TotalRecordCount":1,"Items":[{"Id":song}]}),
        ),
        (
            "GET /Playlists/111",
            json!({"TotalRecordCount":1,"Items":[{"Id":song}]}),
        ),
        ("GET /Playlists/111", json!({"CanEdit":true})),
        ("GET /Playlists/111", json!({"CanEdit":true})),
        (
            "GET /Items/111",
            json!({"Id":list,"Name":"Changed elsewhere"}),
        ),
        ("POST /Sessions/Playing ", json!({})),
        ("POST /Sessions/Playing/Stopped ", json!({})),
    ]);
    let live = Arc::new(AtomicBool::new(true));
    let login = authenticate(
        &base,
        &json!({"username":"demo","password":"test-password"}),
        false,
        live.clone(),
    )?;
    let mut c = Client::open(&base, &login, None, live)?;
    let url = format!("plugin://{ID}/{}/{song}.flac", c.scope);
    let mut editor = editor::Editor::default();
    editor.handle(
        Some(&c),
        &json!({"event":"playlist","tracks":[{"url":url}]}),
    )?;
    editor.handle(
        Some(&c),
        &json!({"event":"window_control","window":"jellyfin","id":"save","values":{"name":"Mix"}}),
    )?;
    assert!(editor.handle(Some(&c),&json!({"event":"window_control","window":"jellyfin","id":"rename","values":{"name":"Oops"}})).is_err());
    c.report
        .handle(&c.web, &c.scope, &json!({"event":"track","url":url}));
    c.report.handle(
        &c.web,
        &c.scope,
        &json!({"event":"state","state":"playing","position":0}),
    );
    assert!(!c.report.started);
    c.report.last = Some(Instant::now() - Duration::from_secs(1));
    c.report.handle(
        &c.web,
        &c.scope,
        &json!({"event":"state","state":"playing","position":1}),
    );
    c.report.handle(
        &c.web,
        &c.scope,
        &json!({"event":"state","state":"stopped","position":1}),
    );
    let logs = server.join().unwrap();
    assert!(logs[0].contains("test-password"));
    assert!(
        logs[1..]
            .iter()
            .all(|s| s.contains("fixture-token") && !s.contains("test-password"))
    );
    assert!(logs[1].contains("\"IsPublic\":false"));
    assert!(logs[8].contains("10000000"));
    Ok(())
}
