use super::media::*;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
const ID: &str = "com.yarixamp.plugin.plex";
const OUT: &str = "Sign in first: Preferences, Plug-ins, General Purpose, Configure";
const OFF: &str = "YarixAmp is offline";
const API: &str = "https://plex.tv/api/v2";
fn service() -> String {
    std::env::var("YARIXAMP_PLEX_KEYCHAIN").unwrap_or_else(|_| ID.into())
}
fn web(base: &str, client: &str, token: Option<&str>, active: &Arc<AtomicBool>) -> Result<Web> {
    if !base.starts_with("https://") || !valid_token(client) {
        return Err(BAD);
    }
    let mut headers = vec![
        ("Accept", "application/json".into()),
        ("X-Plex-Product", "YarixAmp".into()),
        ("X-Plex-Client-Identifier", client.into()),
    ];
    if let Some(t) = token {
        if !valid_token(t) {
            return Err(BAD);
        }
        headers.push(("X-Plex-Token", t.into()));
    }
    Web::new(base, headers, active.clone())
}
fn devices(list: &Value, id: Option<&str>, client: &str, account: &str) -> Result<Value> {
    let server = list
        .as_array()
        .ok_or(BAD)?
        .iter()
        .filter(|v| {
            text(&v["provides"]).split(',').any(|s| s == "server")
                && id.is_none_or(|i| v["clientIdentifier"] == i)
        })
        .max_by_key(|v| v["owned"] == true)
        .ok_or("No Plex Media Server on this account")?;
    let addresses: Vec<_> = server["connections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["relay"] != true)
        .map(|v| text(&v["uri"]))
        .filter(|u| u.starts_with("https://"))
        .collect();
    let token = match text(&server["accessToken"]) {
        "" if server["owned"] == true => account,
        t => t,
    };
    if !valid_token(token) || addresses.is_empty() || text(&server["clientIdentifier"]).is_empty() {
        return Err("No secure connection to the Plex server");
    }
    Ok(
        json!({"clientID":client,"serverID":server["clientIdentifier"],"account":account,"token":token,"serverName":server["name"],"addresses":addresses}),
    )
}
fn resources(
    client: &str,
    account: &str,
    id: Option<&str>,
    active: &Arc<AtomicBool>,
) -> Result<Value> {
    let list = web(API, client, Some(account), active)?.get("/resources?includeHttps=1")?;
    devices(&list, id, client, account)
}
fn signin(client: &str, active: &Arc<AtomicBool>) -> Result<Value> {
    let api = web(API, client, None, active)?;
    let pin = api.json("POST", "/pins?strong=true", None)?;
    let id = pin["id"].as_u64().ok_or(BAD)?;
    let code = pin["code"].as_str().filter(|v| !v.is_empty()).ok_or(BAD)?;
    let page = format!(
        "https://app.plex.tv/auth#?clientID={}&code={}&context%5Bdevice%5D%5Bproduct%5D=YarixAmp",
        param(client),
        param(code)
    );
    if !active.load(Ordering::Acquire) {
        return Err(OFF);
    }
    if !std::process::Command::new("/usr/bin/open")
        .arg(page)
        .status()
        .is_ok_and(|s| s.success())
    {
        return Err("Cannot open Plex sign-in page");
    }
    for _ in 0..600 {
        thread::sleep(Duration::from_secs(1));
        if !active.load(Ordering::Acquire) {
            return Err(OFF);
        }
        if let Ok(answer) = api.get(&format!("/pins/{id}"))
            && let Some(token) = answer["authToken"].as_str().filter(|s| valid_token(s))
        {
            return resources(client, token, None, active);
        }
    }
    Err("Sign-in timed out")
}
fn connect(login: &Value, active: &Arc<AtomicBool>) -> Result<Web> {
    let client = text(&login["clientID"]);
    let id = text(&login["serverID"]);
    if id.is_empty() {
        return Err(BAD);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    for url in login["addresses"].as_array().into_iter().flatten().take(12) {
        let url = text(url).to_string();
        let Ok(probe) = web(&url, client, None, active) else {
            continue;
        };
        let tx = tx.clone();
        thread::spawn(move || {
            if let Ok(res) = probe.get("/identity") {
                let _ = tx.send((url, res));
            }
        });
    }
    drop(tx);
    for (url, v) in rx {
        if v["MediaContainer"]["machineIdentifier"] == id {
            return web(&url, client, Some(text(&login["token"])), active);
        }
    }
    Err("Cannot reach Plex server")
}
fn number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn title(v: &Value) -> String {
    text(v).chars().take(200).collect()
}
fn item(t: &Value, scope: &str) -> Result<Value> {
    let id = text(&t["ratingKey"]);
    if !number(id) {
        return Err(BAD);
    }
    let artist = if t["originalTitle"].is_string() {
        &t["originalTitle"]
    } else {
        &t["grandparentTitle"]
    };
    Ok(
        json!({"url":format!("plugin://{ID}/{scope}/{id}"),"title":title(&t["title"]),"artist":title(artist),"album":title(&t["parentTitle"]),"duration":(t["duration"].as_f64().unwrap_or_default()/1000.).clamp(0.,1e6)}),
    )
}
fn page(web: &Web, path: &str, offset: usize) -> Result<(Vec<Value>, bool)> {
    let sep = if path.contains('?') { '&' } else { '?' };
    let mut c = web.get(&format!(
        "{path}{sep}X-Plex-Container-Start={offset}&X-Plex-Container-Size=500"
    ))?["MediaContainer"]
        .take();
    let total = c["totalSize"].as_u64().unwrap_or_default() as usize;
    let rows = if c["Metadata"].is_array() {
        c["Metadata"].take()
    } else {
        c["Directory"].take()
    };
    let rows = rows.as_array().cloned().unwrap_or_default();
    let more = !rows.is_empty() && offset.saturating_add(rows.len()) < total;
    Ok((rows, more))
}
fn all(web: &Web, path: &str) -> Result<Vec<Value>> {
    let mut out = vec![];
    loop {
        let (rows, more) = page(web, path, out.len())?;
        out.extend(rows);
        if !more || out.len() >= 10000 {
            return Ok(out);
        }
    }
}
fn listing(web: &Web, e: &Value, scope: &str) -> Result<Value> {
    let folder = text(&e["folder"]);
    let offset = e["offset"].as_u64().unwrap_or_default() as usize;
    let mut items = vec![];
    let mut more = false;
    if folder.is_empty() {
        let libs = all(web, "/library/sections")?;
        for lib in libs
            .iter()
            .filter(|l| l["type"] == "artist" && number(text(&l["key"])))
        {
            let id = text(&lib["key"]);
            if let Some(q) = e["query"].as_str() {
                let s = param(q);
                let path = format!(
                    "/library/sections/{id}/all?type=10&push=1&artist.title={s}&or=1&album.title={s}&or=1&track.title={s}&pop=1"
                );
                for row in page(web, &path, 0)?.0 {
                    items.push(item(&row, scope)?)
                }
            } else {
                items.push(json!({"folder":format!("lib/{id}"),"title":title(&lib["title"])}))
            }
        }
        if !e["query"].is_string() {
            for list in all(web, "/playlists?playlistType=audio")? {
                let key = text(&list["ratingKey"]);
                if number(key) {
                    items
                        .push(json!({"folder":format!("list/{key}"),"title":title(&list["title"])}))
                }
            }
        }
    } else {
        let parts: Vec<_> = folder.split('/').collect();
        if !parts.iter().skip(1).all(|s| number(s)) {
            return Err(BAD);
        }
        let (path, kind) = match parts.as_slice() {
            ["lib", id] => (
                format!("/library/sections/{id}/all?type=8"),
                format!("artist/{id}"),
            ),
            ["artist", lib, id] => (
                format!("/library/sections/{lib}/all?type=9&artist.id={id}&sort=year,titleSort"),
                "album".into(),
            ),
            ["album", id] => (format!("/library/metadata/{id}/children"), String::new()),
            ["list", id] => (format!("/playlists/{id}/items"), String::new()),
            _ => return Err(BAD),
        };
        let (rows, next) = page(web, &path, offset)?;
        more = next;
        for row in rows {
            if kind.is_empty() {
                items.push(item(&row, scope)?);
                continue;
            }
            let key = text(&row["ratingKey"]);
            if !number(key) {
                return Err(BAD);
            }
            let mut name = title(&row["title"]);
            if kind == "album"
                && let Some(y) = row["year"].as_u64()
            {
                name += &format!(" ({y})");
            }
            items.push(json!({"folder":format!("{kind}/{key}"),"title":name}));
        }
    }
    let mut bytes = 0;
    items.retain(|v| {
        bytes += v.to_string().len() + 1;
        if bytes > 62000 {
            more = true;
            false
        } else {
            true
        }
    });
    Ok(json!({"items":items,"more":more}))
}
fn details(t: &Value, scope: &str) -> Result<Value> {
    let mut out = item(t, scope)?;
    out.as_object_mut().unwrap().remove("url");
    let m = &t["Media"][0];
    let file = &m["Part"][0];
    for (k, n) in [
        ("track", &t["index"]),
        ("disc", &t["parentIndex"]),
        ("year", &t["parentYear"]),
        ("bitrate", &m["bitrate"]),
        ("channels", &m["audioChannels"]),
        ("size", &file["size"]),
    ] {
        if n.is_u64() {
            out[k] = n.clone()
        }
    }
    if let Some(stream) = file["Stream"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["streamType"] == 2)
        && stream["samplingRate"].is_u64()
    {
        out["sampleRate"] = stream["samplingRate"].clone()
    }
    for (k, v) in [("genre", &t["Genre"][0]["tag"]), ("path", &file["file"])] {
        if v.is_string() {
            out[k] = v.clone()
        }
    }
    if m["audioCodec"].is_string() {
        out["format"] = json!(title(&m["audioCodec"]).to_uppercase())
    }
    Ok(out)
}
fn track(web: Web, e: &Value, scope: &str, relay: &mut Option<Relay>) -> Result<Value> {
    let id = text(&e["url"])
        .strip_prefix(&format!("plugin://{ID}/{scope}/"))
        .filter(|s| number(s))
        .ok_or("Invalid track or another Plex server")?;
    let c = web.get(&format!("/library/metadata/{id}"))?;
    let t = &c["MediaContainer"]["Metadata"][0];
    if t["ratingKey"] != id {
        return Err(BAD);
    }
    let cover = ["thumb", "parentThumb"]
        .into_iter()
        .filter_map(|k| t[k].as_str())
        .filter(|s| s.starts_with("/library/"))
        .map(|s| format!("/photo/:/transcode?width=600&height=600&url={}", param(s)))
        .collect::<Vec<_>>();
    let info = e["event"] == "track_info";
    let mut out = if info { details(t, scope)? } else { json!({}) };
    if info && cover.is_empty() {
        return Ok(out);
    }
    let audio = if info {
        None
    } else {
        if text(&t["Media"][0]["audioCodec"])
            .to_ascii_lowercase()
            .contains("aac")
        {
            return Err("Unsupported Plex audio format");
        }
        let key = text(&t["Media"][0]["Part"][0]["key"]);
        if !key.starts_with("/library/parts/") || key.contains("..") {
            return Err(BAD);
        }
        let ext = key.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        let ext = match ext.as_str() {
            "mp3" => "mp3",
            "mp2" => "mp2",
            "m4a" => "m4a",
            "m4b" => "m4b",
            "mp4" => "mp4",
            "flac" => "flac",
            "wav" => "wav",
            "aif" => "aif",
            "aiff" => "aiff",
            "aifc" => "aifc",
            "caf" => "caf",
            _ => return Err("Unsupported Plex audio format"),
        };
        Some((key.to_owned(), ext, false))
    };
    if relay.is_none() {
        *relay = Some(Relay::new()?)
    }
    let media = relay.as_ref().unwrap().add(web, audio, cover)?;
    out.as_object_mut()
        .unwrap()
        .extend(media.as_object().unwrap().clone());
    Ok(out)
}
#[derive(Default)]
struct Session {
    login: Value,
    web: Option<Web>,
    relay: Option<Relay>,
}
impl Session {
    fn answer(&mut self, e: &Value, active: &Arc<AtomicBool>) -> Result<Value> {
        if self.login.is_null() {
            return Err(OUT);
        }
        if !active.load(Ordering::Acquire) {
            return Err(OFF);
        }
        let scope = digest(text(&self.login["serverID"]), 8);
        for attempt in 0..2 {
            if self.web.is_none() {
                self.web = connect(&self.login, active).ok();
            }
            if let Some(w) = self.web.clone() {
                let result = if e["event"] == "browse" || e["event"] == "search" {
                    listing(&w, e, &scope)
                } else {
                    track(w, e, &scope, &mut self.relay)
                };
                if attempt == 1 || !matches!(result, Err("Server request failed")) {
                    return result;
                }
            }
            let updated = resources(
                text(&self.login["clientID"]),
                text(&self.login["account"]),
                self.login["serverID"].as_str(),
                active,
            )?;
            if !active.load(Ordering::Acquire) {
                return Err(OFF);
            }
            save(&service(), "login", &updated)?;
            self.login = updated;
            self.web = None;
        }
        Err("Plex unavailable")
    }
}
pub fn run() {
    let mut active = Arc::new(AtomicBool::new(false));
    let mut state = Arc::new(Mutex::new(Session::default()));
    for e in events() {
        match text(&e["event"]) {
            "hello" | "settings" => {
                if e["event"] == "hello"
                    || active.load(Ordering::Acquire) != (e["offline"] == false)
                {
                    active.store(false, Ordering::Release);
                    active = Arc::new(AtomicBool::new(e["offline"] == false));
                    let login = match load(&service(), "login") {
                        Ok(v) => v,
                        Err(err) => {
                            status(err);
                            continue;
                        }
                    };
                    if login.is_null() {
                        status("Not signed in")
                    } else {
                        status(&format!("Signed in: {}", text(&login["serverName"])))
                    }
                    state = Arc::new(Mutex::new(Session {
                        login,
                        ..Default::default()
                    }));
                }
            }
            "button" if e["key"] == "signout" => {
                let online = active.swap(false, Ordering::AcqRel);
                active = Arc::new(AtomicBool::new(online));
                state = Arc::new(Mutex::new(Session::default()));
                status(
                    save(&service(), "login", &Value::Null)
                        .err()
                        .unwrap_or("Signed out"),
                );
            }
            "button" if e["key"] == "signin" => {
                if !active.load(Ordering::Acquire) {
                    status(OFF);
                    continue;
                }
                active.store(false, Ordering::Release);
                active = Arc::new(AtomicBool::new(true));
                let live = active.clone();
                let client = state.lock().unwrap().login["clientID"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                let session = state.clone();
                status("Sign in to Plex in your browser...");
                thread::spawn(move || {
                    let result = signin(&client, &live);
                    let mut s = session.lock().unwrap();
                    if !live.load(Ordering::Acquire) {
                        return;
                    }
                    match result.and_then(|login| {
                        save(&service(), "login", &login)?;
                        Ok(login)
                    }) {
                        Ok(login) => {
                            status(&format!("Signed in: {}", text(&login["serverName"])));
                            *s = Session {
                                login,
                                ..Default::default()
                            };
                        }
                        Err(err) => status(err),
                    }
                });
            }
            "browse" | "search" | "track_info" | "resolve" => {
                let session = state.clone();
                let live = active.clone();
                let mut reply = match text(&e["event"]) {
                    "resolve" => json!({"cmd":"resolved","url":e["url"]}),
                    "track_info" => json!({"cmd":"track_info","request":e["request"]}),
                    _ => json!({"cmd":"items","request":e["request"]}),
                };
                if Arc::strong_count(&session) > 10 {
                    reply["error"] = json!("Server busy");
                    send(reply);
                    continue;
                }
                thread::spawn(move || {
                    let mut s = session.lock().unwrap();
                    match s.answer(&e, &live) {
                        Ok(v) if live.load(Ordering::Acquire) => reply
                            .as_object_mut()
                            .unwrap()
                            .extend(v.as_object().unwrap().clone()),
                        Err(err) => reply["error"] = json!(err),
                        _ => return,
                    }
                    send(reply)
                });
            }
            _ => {}
        }
    }
    active.store(false, Ordering::Release);
}
#[test]
fn fixture() -> Result<()> {
    let list = serde_json::from_str(include_str!("tests/devices.json")).unwrap();
    let login = devices(&list, None, "mac", "account-token")?;
    assert_eq!(
        login["addresses"],
        json!(["https://home.test:32400", "https://away.test:32400"])
    );
    assert_eq!(login["token"], "server-token");
    assert!(devices(&list, Some("friend"), "mac", "account-token").is_err());
    let t = serde_json::from_str(include_str!("tests/track.json")).unwrap();
    assert_eq!(
        details(&t, "scope")?,
        json!({"title":"Группа крови","artist":"Кино","album":"Album","duration":3.5,"track":1,"disc":2,"year":1988,"genre":"Rock","format":"FLAC","bitrate":912,"channels":2,"size":200000,"sampleRate":48000,"path":"/music/file.flac"})
    );
    assert_eq!(
        item(
            &serde_json::from_str(include_str!("tests/guest.json")).unwrap(),
            "scope"
        )?["artist"],
        "Guest"
    );
    for bad in ["", "42/children", "٣", "..%2Fprefs", "42?x=1"] {
        assert!(!number(bad))
    }
    Ok(())
}
#[test]
fn browse_and_search() -> Result<()> {
    let libs = json!({"MediaContainer":{"Directory":[{"type":"artist","key":"3","title":"Music"},{"type":"movie","key":"5"}]}});
    let tracks = json!({"MediaContainer":{"Metadata":[serde_json::from_str::<Value>(include_str!("tests/track.json")).unwrap()]}});
    let (base, server) = super::media::fixture(vec![
        ("GET /library/sections?", libs.clone()),
        (
            "GET /playlists?",
            json!({"MediaContainer":{"Metadata":[{"ratingKey":"90","title":"ABC"}]}}),
        ),
        (
            "GET /library/sections/3/all?type=8",
            json!({"MediaContainer":{"totalSize":2,"Metadata":[{"ratingKey":"1","title":"First"}]}}),
        ),
        (
            "GET /library/sections/3/all?type=9",
            json!({"MediaContainer":{"Metadata":[{"ratingKey":"7","title":"Album","year":1988}]}}),
        ),
        ("GET /library/metadata/7/children", tracks.clone()),
        ("GET /library/sections?", libs),
        ("GET /library/sections/3/all?type=10", tracks),
    ]);
    let w = Web::new(
        &base,
        vec![("X-Plex-Token", "fixture-token".into())],
        Arc::new(AtomicBool::new(true)),
    )?;
    let browse = |folder: &str| listing(&w, &json!({"folder":folder}), "scope");
    assert_eq!(browse("")?["items"][1]["folder"], "list/90");
    assert_eq!(browse("lib/3")?["more"], true);
    assert_eq!(browse("artist/3/1")?["items"][0]["title"], "Album (1988)");
    assert_eq!(browse("album/7")?["items"][0]["duration"], 3.5);
    for bad in [
        "lib",
        "lib/",
        "lib/3/../../prefs",
        "lib/3?x=1",
        "album/٣",
        "nowhere/1",
        "/",
        "artist/3",
    ] {
        assert!(browse(bad).is_err())
    }
    assert_eq!(
        listing(&w, &json!({"query":"a+b & кино"}), "scope")?["items"][0]["artist"],
        "Кино"
    );
    let logs = server.join().unwrap();
    assert!(logs[6].contains("artist.title=a%2Bb%20%26%20"));
    assert!(logs.iter().all(|s| s.contains("fixture-token")));
    Ok(())
}
