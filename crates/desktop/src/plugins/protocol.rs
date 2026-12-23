use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use yarixamp_core::audio::presets::{BUILTINS, builtin};

unsafe extern "C" {
    pub(super) fn desktop_plugin_event(data: *const c_char);
}
#[derive(Default)]
pub(super) struct Api {
    pub cache: Option<tempfile::TempDir>,
    pub skin: Option<Value>,
    pub skin_open: bool,
    pub saved: BTreeMap<String, placement::Saved>,
    pub ext: extensions::Extensions,
    pub files: bool,
    pub recorder: bool,
    dsp: bool,
    pub(super) gain: bool,
    pub playlist: bool,
    pub reread: bool,
    pub review: bool,
    pub apply: Option<std::time::Instant>,
    reads: Arc<()>,
    pages: bool,
    options: bool,
    notify: bool,
    ui: bool,
    pub window: bool,
    colors: bool,
    sent: bool,
    subscribed: bool,
    bridge: Option<dsp::Bridge>,
    playing: Arc<AtomicBool>,
    errors: Option<(std::time::Instant, u8)>,
    last_notification: Option<std::time::Instant>,
}
impl Api {
    pub fn configure(&mut self, p: &Package, requires: &[String]) {
        let has = |s: &str| requires.iter().any(|v| v == s);
        self.ext.configure(p, requires);
        self.files = has("track.file") || p.id == "com.yarixamp.plugin.lyrics";
        self.recorder = has("radio.record");
        self.dsp = p.kind == "dsp" && has("audio.process");
        self.gain = has("track.gain");
        self.pages = p.pages;
        self.playlist = has("playlist.read");
        self.reread = has("tags.reread");
        self.review = has("tags.review") && self.reread && self.playlist;
        self.options = has("player.options") || has("player.eq");
        self.notify = has("notify");
        self.colors = has("skin.colors");
    }
}
pub(super) fn smoke_skin(s: Value) {
    let token = Uuid::new_v4().to_string();
    for event in [s, json!({"cmd":"close"})] {
        let data = CString::new(json!([token, event]).to_string()).unwrap();
        unsafe { desktop_plugin_event(data.as_ptr()) };
    }
}
pub(super) fn smoke() {
    let token = Uuid::new_v4().to_string();
    for event in [
        json!({"cmd":"window","id":"lyrics","title":"Lyrics"}),
        json!({"cmd":"window_style","window":"lyrics","align":"center","size":14}),
        json!({"cmd":"window_lines","window":"lyrics","lines":["One","Two"]}),
        json!({"cmd":"window_select","window":"lyrics","line":1}),
        json!({"cmd":"window","id":"two","title":"Search","height":200}),
        json!({"cmd":"window_controls","window":"two","controls":[{"type":"check","id":"flag","text":"Flag"},{"type":"edit","id":"query"},{"type":"button","id":"go","text":"Search","bar":"bottom"}]}),
        json!({"cmd":"window_set","window":"two","id":"query","text":"test"}),
        json!({"cmd":"place","window":"two","frame":[100,100,410,220],"pinned":false,"restore":true}),
        json!({"cmd":"window_hide","window":"two"}),
        json!({"cmd":"window_show","window":"lyrics"}),
        json!({"cmd":"close"}),
    ] {
        let data = CString::new(json!([token, event]).to_string()).unwrap();
        unsafe { desktop_plugin_event(data.as_ptr()) };
    }
}
pub(super) fn local(s: &State) -> Option<&Path> {
    let (_, row) = s.playing_row.as_ref()?;
    (row.id == s.current && s.station.is_none() && row.local() && row.track.path.is_absolute())
        .then_some(&row.track.path)
}
impl Host {
    pub(super) fn ui(&mut self, v: &Value) {
        if v["cmd"] == "window" {
            self.api.window = true;
            self.api.ext.windows.insert(
                v["id"].as_str().unwrap().into(),
                v["title"].as_str().unwrap().chars().take(80).collect(),
            );
            self.api.sent = false;
        }
        let mut payload = json!([self.token.to_string(), v]);
        if v["cmd"] == "window" {
            payload[1]["hidden"] = json!(
                v["id"]
                    .as_str()
                    .and_then(|k| self.api.saved.get(k))
                    .is_some_and(|s| !s.visible)
            );
        }
        let data = CString::new(payload.to_string()).unwrap();
        unsafe { desktop_plugin_event(data.as_ptr()) };
        self.api.ui = true;
    }
    pub fn close_ui(&mut self) {
        if self.api.ui {
            self.ui(&json!({"cmd":"close"}))
        }
    }
    fn bridge(&mut self, s: &State) -> Result<()> {
        self.api
            .playing
            .store(s.status == Status::Playing, Ordering::Release);
        if !self.api.subscribed || s.status == Status::Stopped {
            self.api.bridge = None;
            return Ok(());
        }
        if let Some(a) = &s.external
            && self
                .api
                .bridge
                .as_ref()
                .is_none_or(|b| !Arc::ptr_eq(&b.audio, a))
        {
            self.api.bridge = None;
            let (worker, event) = dsp::Bridge::start(a.clone(), self.api.playing.clone())?;
            self.api.bridge = Some(worker);
            self.post(event);
        }
        Ok(())
    }
    pub fn events(&mut self, old: Option<&State>, s: &State) {
        if self.api.dsp {
            if let Err(e) = self.bridge(s) {
                self.api.subscribed = false;
                macos::dispatch(Message::Plugin(self.token, Event::Failed(e.to_string())));
            }
            if old.is_some_and(|o| o.current == s.current && (o.position - s.position).abs() > 0.5)
            {
                self.post(json!({"event":"audio_flush","stream":"process"}));
            }
        }
        if self.api.playlist && old.is_none_or(|o| !Arc::ptr_eq(&o.playlist, &s.playlist)) {
            self.playlist(s.playlist.clone(), 0, self.api.pages);
        }
        if !self.api.options {
            return;
        }
        if old.is_none_or(|o| o.repeat != s.repeat || o.shuffle != s.shuffle) {
            self.post(json!({"event":"options","repeat":s.repeat,"shuffle":s.shuffle}));
        }
        if old.is_none_or(|o| o.balance != s.balance) {
            self.post(json!({"event":"balance","value":(s.balance*100.).round() as i32}));
        }
        if old.is_none_or(|o| {
            o.gains != s.gains
                || o.eq != s.eq
                || o.auto_eq != s.auto_eq
                || !Arc::ptr_eq(&o.presets, &s.presets)
        }) {
            let presets = std::iter::once("Flat")
                .chain(BUILTINS.map(|v| v.0))
                .chain(s.presets.iter().map(|p| p.name.as_str()))
                .take(256)
                .collect::<Vec<_>>();
            let current = s
                .presets
                .iter()
                .find(|p| p.gains() == s.gains)
                .map(|p| p.name.as_str())
                .or_else(|| {
                    BUILTINS
                        .into_iter()
                        .find(|p| builtin(*p).gains() == s.gains)
                        .map(|p| p.0)
                })
                .or_else(|| (s.gains == [0.; 11]).then_some("Flat"));
            self.post(json!({"event":"eq","preset":current,"on":s.eq,"auto":s.auto_eq,"preamp":s.gains[0],"bands":s.gains[1..],"presets":presets}));
        }
    }
    pub(super) fn reject(&mut self, v: &Value, code: &str) {
        let (start, count) = self
            .api
            .errors
            .get_or_insert_with(|| (std::time::Instant::now(), 0));
        if start.elapsed().as_secs() >= 1 {
            *start = std::time::Instant::now();
            *count = 0;
        }
        if *count < 10 {
            *count += 1;
            self.post(error_event(v, code))
        }
    }
    pub fn receive(&mut self, cmd: &str, v: &Value, s: &State) -> Result<()> {
        match cmd {
            "audio_subscribe" | "audio_unsubscribe" if self.api.dsp && v["stream"] == "process" => {
                self.api.subscribed = cmd == "audio_subscribe";
                self.bridge(s)?;
            }
            "skin_text" | "skin_set" => self.update_skin(v),
            "window_show" if v["window"] == "@skin" => self.show_skin(),
            "window_show" | "window_hide" if v["window"].is_string() => self.ui(v),
            "window_controls" | "window_set" if skin::controls(v) => self.ui(v),
            "items" | "resolved" | "track_info" | "menu" | "library_changed" => {
                self.extension_reply(v)
            }
            "notify"
                if self.api.notify
                    && v["title"].as_str().is_some_and(|t| !t.is_empty())
                    && v.get("text").is_none_or(Value::is_string)
                    && self
                        .api
                        .last_notification
                        .is_none_or(|t| t.elapsed().as_secs() >= 1) =>
            {
                self.api.last_notification = Some(std::time::Instant::now());
                let text = |k: &str| {
                    v[k].as_str()
                        .unwrap_or_default()
                        .chars()
                        .take(200)
                        .collect::<String>()
                };
                self.ui(&json!({"cmd":"notify","title":text("title"),"text":text("text")}));
            }
            "window"
                if v["title"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= 80)
                    && v.get("height")
                        .is_none_or(|n| n.as_f64().is_some_and(|n| n >= 1.)) =>
            {
                self.ui(v)
            }
            "window_lines"
                if v["lines"].as_array().is_some_and(|a| {
                    a.len() <= 2000
                        && a.iter()
                            .all(|t| t.as_str().is_some_and(|s| s.chars().count() <= 500))
                }) =>
            {
                self.ui(v)
            }
            "window_select" if v.get("line").is_some_and(|l| l.is_null() || l.is_u64()) => {
                self.ui(v)
            }
            "window_style"
                if v.get("size")
                    .is_none_or(|n| n.as_u64().is_some_and(|n| (7..=24).contains(&n))) =>
            {
                self.ui(v)
            }
            "eq" | "options" | "enqueue" | "reread" => {}
            _ => self.reject(v, "invalid"),
        }
        Ok(())
    }
}

impl App {
    pub(crate) fn plugin_colors(&mut self, changed: bool) {
        for h in self
            .plugins
            .entries
            .iter_mut()
            .filter_map(|e| e.host.as_mut())
            .filter(|h| (h.api.colors || h.api.window) && (changed || !h.api.sent))
        {
            if !h.api.sent
                && !h.api.skin_open
                && h.api.saved.get("@skin").is_some_and(|s| s.visible)
                && let Some(s) = &mut h.api.skin
            {
                s["scale"] = json!(self.scale);
                h.show_skin()
            }
            if let Some(s) = &mut h.api.skin {
                s["scale"] = json!(self.scale);
                if changed {
                    h.refresh_skin()
                }
            }
            let colors = &self.canvas.skin().colors;
            let color = |key: &str, default| {
                format!(
                    "#{:06X}",
                    colors.get(key).copied().unwrap_or(default) & 0xffffff
                )
            };
            let name = match self.canvas.selection() {
                Some(p) if p == std::path::Path::new(crate::AFTERGLOW) => "Afterglow",
                Some(p) => p.file_stem().and_then(|n| n.to_str()).unwrap_or("Custom"),
                None => "Classic",
            };
            let mut palette = json!({"event":"skin","base":self.canvas.selection().is_none(),"name":name,
                "windowBg":color("NORMALBG",0),"windowText":color("NORMAL",0xff00),"border":"#55556B",
                "accent":color("CURRENT",0xffffff),"buttonBg":"#B8BAC8","buttonText":"#000000",
                "lcdBg":color("NORMALBG",0),"text":color("NORMAL",0xff00),"currentText":color("CURRENT",0xffffff),
                "selectedBg":color("SELECTEDBG",0xc6)});
            if h.api.colors {
                h.post(palette.clone())
            }
            if h.api.window {
                palette["cmd"] = json!("palette");
                h.ui(&palette)
            }
            h.api.sent = true;
        }
    }
    pub(super) fn remote_options(&self, token: Uuid, v: &Value) {
        let Some(h) = self
            .plugins
            .entries
            .iter()
            .filter_map(|e| e.host.as_ref())
            .find(|h| h.token == token)
        else {
            return;
        };
        if v["cmd"] == "reread"
            && h.api.reread
            && Arc::strong_count(&h.api.reads) <= 4
            && let Some(path) = v["url"].as_str().map(Path::new).filter(|p| p.is_absolute())
            && self
                .view
                .editor
                .list
                .rows
                .iter()
                .any(|r| r.local() && r.track.path == path)
        {
            let path = path.to_owned();
            let permit = h.api.reads.clone();
            std::thread::spawn(move || {
                let _permit = permit;
                if let Some(info) = yarixamp_core::metadata::read_local(&path, false) {
                    let (title, artist) = info.title_artist();
                    macos::dispatch(Message::Info(crate::file_info::Update::Saved(
                        path, title, artist,
                    )))
                }
            });
        }
        if !h.api.options {
            return;
        }
        let s = &self.state;
        let toggle = |key: &str, active, cmd| {
            if v[key].as_bool().is_some_and(|on| on != active) {
                self.send(cmd)
            }
        };
        match v["cmd"].as_str() {
            Some("options") => {
                toggle("shuffle", s.shuffle, Command::Shuffle);
                toggle("repeat", s.repeat, Command::Repeat);
            }
            Some("eq") => {
                toggle("on", s.eq, Command::Eq);
                toggle("auto", s.auto_eq, Command::AutoEq);
                if let Some(name) = v["preset"].as_str() {
                    let gains = s
                        .presets
                        .iter()
                        .find(|p| p.name == name)
                        .map(|p| p.gains())
                        .or_else(|| {
                            BUILTINS
                                .into_iter()
                                .find(|p| p.0 == name)
                                .map(|p| builtin(p).gains())
                        })
                        .or_else(|| (name == "Flat").then_some([0.; 11]));
                    if let Some(g) = gains {
                        self.send(Command::Gains(g))
                    }
                }
            }
            _ => {}
        }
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

pub(super) fn validate<'a>(
    v: &'a Value,
    kind: &str,
    api: &Api,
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
                .filter(|id| extensions::valid(id, 64))
                .ok_or("invalid")?;
            if api.ext.windows.keys().filter(|key| *key != "@skin").count() >= 4
                && !api.ext.windows.contains_key(id)
            {
                return Err("limit");
            }
        }
        _ if cmd.starts_with("window_") => {
            let id = v["window"].as_str().ok_or("invalid")?;
            if !api.ext.windows.contains_key(id)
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

#[test]
fn command_contract() {
    let api = Api::default();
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
        assert_eq!(validate(&v, "general", &api, 1), Err(code));
    }
    assert_eq!(
        validate(&json!({"cmd":"play","index":1}), "general", &api, 1),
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
