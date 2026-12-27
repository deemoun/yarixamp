//! API 1 permissions, wire limits and command validation shared by isolated hosts.
use super::{CAPABILITIES, package::Package};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Permissions {
    pub files: bool,
    pub recorder: bool,
    pub dsp: bool,
    pub gain: bool,
    pub pages: bool,
    pub playlist: bool,
    pub reread: bool,
    pub review: bool,
    pub options: bool,
    pub notify: bool,
    pub colors: bool,
    pub source: bool,
    pub resolve: bool,
    pub menu: bool,
    pub selection: bool,
    owner: String,
}

impl Permissions {
    pub fn for_package(p: &Package) -> Self {
        let Some(g) = &p.general else {
            return Self::default();
        };
        if !p.reason.is_empty() {
            return Self::default();
        }
        let has = |s: &str| g.requires.iter().any(|v| v == s);

        let playlist = has("playlist.read");
        let reread = has("tags.reread");
        Self {
            playlist,
            reread,
            files: has("track.file") || p.id == "com.yarixamp.plugin.lyrics",
            recorder: has("radio.record"),
            dsp: p.kind == "dsp" && has("audio.process"),
            gain: has("track.gain"),
            pages: p.pages,
            review: has("tags.review") && reread && playlist,
            options: has("player.options") || has("player.eq"),
            notify: has("notify"),
            colors: has("skin.colors"),
            resolve: has("track.resolve"),
            source: has("library.source") && has("track.resolve"),
            menu: has("menu.items"),
            selection: has("playlist.selection"),
            owner: format!("plugin://{}/", p.id),
        }
    }
    pub fn allows_request(&self, event: &Value, online: bool) -> bool {
        match event["event"].as_str() {
            Some("resolve" | "track_info") => online && self.resolve && self.owns(&event["url"]),
            Some("browse" | "search") => self.source,
            _ => false,
        }
    }

    pub fn owns(&self, url: &Value) -> bool {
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
pub fn valid(id: &str, len: usize) -> bool {
    !id.is_empty()
        && id.len() <= len
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
/// Per-process limits for error replies and user-visible notifications.
#[derive(Default)]
pub struct Replies {
    errors: Option<(Instant, u8)>,
    last_notification: Option<Instant>,
}

impl Replies {
    pub fn reject(&mut self, v: &Value, code: &str) -> Option<Value> {
        let (start, count) = self.errors.get_or_insert_with(|| (Instant::now(), 0));
        if start.elapsed().as_secs() >= 1 {
            *start = Instant::now();
            *count = 0;
        }
        if *count < 10 {
            *count += 1;
            return Some(error_event(v, code));
        }
        None
    }

    pub fn notification(&mut self, v: &Value) -> Option<Value> {
        if v["title"].as_str().is_none_or(str::is_empty)
            || v.get("text").is_some_and(|t| !t.is_string())
            || self
                .last_notification
                .is_some_and(|t| t.elapsed().as_secs() < 1)
        {
            return None;
        }
        self.last_notification = Some(Instant::now());
        let text = |k: &str| {
            v[k].as_str()
                .unwrap_or_default()
                .chars()
                .take(200)
                .collect::<String>()
        };
        Some(json!({"cmd":"notify","title":text("title"),"text":text("text")}))
    }
}

fn error_event(v: &Value, code: &str) -> Value {
    let message = match code {
        "unknown_command" => "Unknown command",
        "unsupported" => "Unsupported command or content",
        "limit" => "Plug-in limit reached",
        "not_found" => "Requested item not found",
        "denied" => "Permission denied",
        _ => "Invalid command arguments",
    };
    let mut event = json!({"event":"error","code":code,"message":message});
    if v["cmd"]
        .as_str()
        .is_some_and(|s| !s.is_empty() && s.len() <= 128)
    {
        event["cmd"] = v["cmd"].clone()
    }
    if v["req"].is_i64() || v["req"].as_str().is_some_and(|s| s.chars().count() <= 64) {
        event["req"] = v["req"].clone()
    }
    event
}

pub fn validate<'a>(
    v: &'a Value,
    kind: &str,
    windows: &BTreeMap<String, String>,
    rows: usize,
) -> std::result::Result<&'a str, &'static str> {
    let cmd = v["cmd"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("invalid")?;
    let cap = CAPABILITIES
        .iter()
        .find(|c| c.commands.iter().any(|s| s == cmd))
        .ok_or("unknown_command")?;
    if !cap.supports(kind) {
        return Err("unsupported");
    }
    match cmd {
        "play" if v.get("index").is_some() => {
            let index = v["index"].as_u64().ok_or("invalid")?;
            if index == 0 || index > rows as u64 {
                return Err("not_found");
            }
        }
        "audio_subscribe" | "audio_unsubscribe" if v["stream"] != "process" => {
            return Err("unsupported");
        }
        "volume" | "balance" => {
            let min = if cmd == "balance" { -100. } else { 0. };
            if !v["value"]
                .as_f64()
                .is_some_and(|n| (min..=100.).contains(&n))
            {
                return Err("invalid");
            }
        }
        "status" if v["text"].as_str().is_none_or(str::is_empty) => return Err("invalid"),
        "stop_after_current" if !v["on"].is_boolean() => return Err("invalid"),
        "seek" if v["seconds"].as_f64().is_none_or(|n| n < 0.) => return Err("invalid"),
        "get" if v.get("offset").is_some_and(|o| !o.is_u64()) => return Err("invalid"),
        "gain" if !v["url"].is_string() || v["db"].as_f64().is_none_or(|n| n.abs() > 60.) => {
            return Err("invalid");
        }
        "window" => {
            match v.get("content") {
                None => (),
                Some(c) if c == "lines" => (),
                Some(c) if c == "controls" || c == "surface" => return Err("unsupported"),
                _ => return Err("invalid"),
            }
            let id = v["id"]
                .as_str()
                .filter(|id| valid(id, 64))
                .ok_or("invalid")?;
            if windows.keys().filter(|key| *key != "@skin").count() >= 4
                && !windows.contains_key(id)
            {
                return Err("limit");
            }
        }
        _ if cmd.starts_with("window_") => {
            let id = v["window"].as_str().ok_or("invalid")?;
            if !windows.contains_key(id)
                || (id == "@skin" && !matches!(cmd, "window_show" | "window_hide"))
            {
                return Err("not_found");
            }
            if cmd == "window_lines" && v["lines"].as_array().is_some_and(|a| a.len() > 2000) {
                return Err("limit");
            }
        }
        _ => (),
    }
    Ok(cmd)
}

pub const LINE: usize = 65_536;
pub const TIMEOUT: Duration = Duration::from_secs(2);

/// One reader per child. Check the deadline on idle polls as well as on input.
#[derive(Default)]
pub struct CommandReader {
    line: Vec<u8>,
    partial: Option<Instant>,
    window: Option<Instant>,
    count: u8,
}

impl CommandReader {
    pub fn check_timeout(&self) -> Result<(), &'static str> {
        if self.partial.is_some_and(|t| t.elapsed() > TIMEOUT) {
            return Err("Timed out reading a plug-in command");
        }
        Ok(())
    }

    pub fn push(&mut self, bytes: &[u8], mut emit: impl FnMut(Value)) -> Result<(), &'static str> {
        self.check_timeout()?;
        for &b in bytes {
            if b != b'\n' {
                self.partial.get_or_insert_with(Instant::now);
                if self.line.len() >= 1024 * 1024 {
                    return Err("Oversized plug-in command");
                }
                self.line.push(b);
                continue;
            }
            self.partial = None;
            if self
                .window
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
            {
                self.window = Some(Instant::now());
                self.count = 0;
            }
            if self.count >= 64 {
                return Err("Too many plug-in commands");
            }
            self.count += 1;
            if self.count <= 20 {
                emit(serde_json::from_slice(&self.line).unwrap_or(Value::Null));
            }
            self.line.clear();
        }
        Ok(())
    }
}

/// The adapter supplies only fields visible to this process.
pub fn write_playlist(
    out: &mut impl std::io::Write,
    total: usize,
    start: usize,
    all: bool,
    track: impl Fn(usize) -> Value,
) -> std::io::Result<()> {
    let mut offset = start.min(total);
    loop {
        let mut data = String::from("{\"event\":\"playlist\",\"tracks\":[");
        let mut next = offset;
        for i in offset..total {
            let mut item = track(i);
            if !item.is_object() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Invalid playlist row",
                ));
            }
            let mut encoded = item.to_string();
            if encoded.len() > 60000 {
                for key in ["artist", "title"] {
                    item[key] = json!(
                        item[key]
                            .as_str()
                            .unwrap_or_default()
                            .chars()
                            .take(1024)
                            .collect::<String>()
                    )
                }
                encoded = item.to_string();
                if encoded.len() > 60000 {
                    item.as_object_mut().unwrap().remove("file");
                    encoded = item.to_string()
                }
            }
            if data.len() + encoded.len() > LINE - 160 {
                break;
            }
            if i > offset {
                data.push(',')
            }
            data.push_str(&encoded);
            next = i + 1;
        }
        if next == offset && next < total {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Oversized playlist row",
            ));
        }
        let more = next < total;
        writeln!(
            out,
            "{data}],\"offset\":{offset},\"total\":{},\"more\":{more}}}",
            total
        )?;
        if !all || !more {
            return Ok(());
        }
        offset = next;
    }
}
#[test]
fn command_contract() {
    let windows = BTreeMap::new();
    for (v, code) in [
        (Value::Null, "invalid"),
        (json!({"cmd":"gain","url":"/track","db":61}), "invalid"),
        (json!({"cmd":"get","offset":-1}), "invalid"),
        (json!({"cmd":"made_up"}), "unknown_command"),
        (json!({"cmd":"window_assets"}), "unsupported"),
        (
            json!({"cmd":"audio_subscribe","stream":"process"}),
            "unsupported",
        ),
        (json!({"cmd":"window","content":"surface"}), "unsupported"),
        (json!({"cmd":"window_set","window":"absent"}), "not_found"),
        (json!({"cmd":"volume","value":101}), "invalid"),
        (json!({"cmd":"play","index":42}), "not_found"),
    ] {
        assert_eq!(validate(&v, "general", &windows, 1), Err(code));
    }
    assert_eq!(
        validate(&json!({"cmd":"play","index":1}), "general", &windows, 1),
        Ok("play")
    );
    for req in [json!(12), json!("id")] {
        assert_eq!(error_event(&json!({"req":req}), "invalid")["req"], req)
    }
    assert!(
        error_event(&json!({"req":"x".repeat(65)}), "invalid")
            .get("req")
            .is_none()
    );
}

#[test]
fn owned_urls() {
    let ext = Permissions {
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
fn command_limits_are_per_process() {
    let mut reader = CommandReader::default();
    let mut events = vec![];
    reader.push(br#"{"cmd":"st"#, |_| panic!()).unwrap();
    reader
        .push(b"op\"}\ninvalid\n", |v| events.push(v))
        .unwrap();
    assert_eq!(events, [json!({"cmd":"stop"}), Value::Null]);
    reader.push(&[b'\n'; 62], |v| events.push(v)).unwrap();
    assert_eq!(events.len(), 20);
    assert!(reader.push(b"\n", |_| panic!()).is_err());
    let mut fresh = CommandReader::default();
    fresh.push(b"{", |_| panic!()).unwrap();
    fresh.partial = Some(Instant::now() - TIMEOUT - Duration::from_secs(1));
    assert!(fresh.check_timeout().is_err());
    assert!(
        CommandReader::default()
            .push(&vec![b'x'; 1_048_577], |_| panic!())
            .is_err()
    );
}

#[test]
fn oversized_row_cannot_repeat_a_page() {
    let mut output = Vec::new();
    assert!(write_playlist(&mut output, 1, 0, true, |_| json!({"url":"x".repeat(LINE)})).is_err());
    assert!(output.is_empty());
}

#[test]
fn network_and_source_permissions() {
    let info = super::package_manifest(include_bytes!(
        "../../../../plugins/gen_library_example/manifest.json"
    ))
    .unwrap();
    let p = Package::parse(&info, None).unwrap();
    assert!(!p.can_start(false, true));
    assert!(p.can_start(true, false) && p.can_start(true, true));
    let permissions = Permissions::for_package(&p);
    let request = json!({"event":"resolve","url":format!("plugin://{}/song",p.id)});
    assert!(!permissions.allows_request(&request, false));
    assert!(permissions.allows_request(&request, true));
    assert!(!Permissions::default().allows_request(&request, true));
    let sleep = super::package_manifest(include_bytes!(
        "../../../../plugins/gen_sleep/manifest.json"
    ))
    .unwrap();
    let p = Package::parse(&sleep, None).unwrap();
    assert!(p.can_start(true, false));
    assert!(!p.can_start(true, true));
}

#[test]
fn reply_limits() {
    let mut replies = Replies::default();
    let v = json!({"cmd":"notify", "title":"ok", "text":"é".repeat(201)});
    assert_eq!(replies.notification(&v).unwrap()["text"], "é".repeat(200));
    assert!(replies.notification(&v).is_none());
    for _ in 0..10 {
        assert!(replies.reject(&v, "invalid").is_some());
    }
    assert!(replies.reject(&v, "invalid").is_none());
}

#[test]
fn portable_sdk_contract() {
    let sdk = &super::SDK;
    let host = &sdk["portableHost"];
    assert_eq!(host["maxEventBytes"], LINE);
    assert_eq!(host["supports"], json!(["player", "errors"]));
    for manifest in [
        include_bytes!("../../../../plugins/template/manifest.json").as_slice(),
        include_bytes!("../../../../plugins/template/transport/manifest.json").as_slice(),
    ] {
        let info = super::package_manifest(manifest).unwrap();
        let package = Package::parse(&info, None).unwrap();
        assert!(package.can_start(true, false) && !package.can_start(true, true));
        for requirement in package.general.unwrap().requires {
            assert!(
                host["supports"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v == &requirement)
            );
        }
    }
    for cmd in host["commands"].as_array().unwrap() {
        let message = json!({"cmd":cmd,"value":50,"seconds":0,"text":"Test"});
        assert_eq!(
            validate(&message, "general", &BTreeMap::new(), 0),
            Ok(cmd.as_str().unwrap())
        );
    }
}
