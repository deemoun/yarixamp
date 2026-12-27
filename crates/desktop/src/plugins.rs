//! macOS plug-in management. Only managed copies can be removed or started.
mod actions;
pub(crate) mod decoder;
mod dsp;
mod extensions;
pub(crate) mod gain;
mod host;
pub(crate) mod package;
mod placement;
mod protocol;
mod secrets;
mod skin;
mod tags;
use crate::{
    App, Message,
    audio::{Command, State},
    macos, offline, profile,
};
pub use extensions::Request;
pub use host::Event;
use host::Host;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::{CStr, CString, c_char},
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;
use yarixamp_core::plugins::package::{FFMPEG, Package};
use yarixamp_core::{player::Status, plugins::General};

fn cache_root() -> Result<PathBuf> {
    let path = std::env::home_dir()
        .ok_or("Missing cache directory")?
        .join("Library/Caches/YarixAmp/Plugins");
    fs::create_dir_all(&path)?;
    if !path.symlink_metadata()?.is_dir() {
        return Err("Invalid plug-in cache".into());
    }
    Ok(path)
}
use yarixamp_core::plugins::supported;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
unsafe extern "C" {
    fn desktop_plugin_info(bytes: *const u8, len: usize) -> *mut c_char;
    fn desktop_types_free(ptr: *mut c_char);
    fn desktop_plugins_visible() -> bool;
    fn desktop_plugins(data: *const c_char, show: bool);
    fn desktop_plugin_choose() -> *mut c_char;
    fn desktop_plugin_edit(data: *const c_char) -> *mut c_char;
}

unsafe fn owned(ptr: *mut c_char) -> Option<Vec<u8>> {
    if ptr.is_null() {
        return None;
    }
    let bytes = unsafe { CStr::from_ptr(ptr) }.to_bytes().to_vec();
    unsafe { desktop_types_free(ptr) }
    Some(bytes)
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    folder: String,
    name: String,
    id: String,
    enabled: bool,
    #[serde(default)]
    remembered: std::collections::BTreeSet<String>,
    #[serde(default)]
    windows: BTreeMap<String, placement::Saved>,
    values: BTreeMap<String, Value>,
}

#[derive(Default, Serialize, Deserialize, Clone)]
struct Registry {
    packages: Vec<Record>,
    disable_default_converter: bool,
}

struct Entry {
    path: PathBuf,
    package: Option<Package>,
    status: String,
    host: Option<Host>,
    retried: bool,
    transient: BTreeMap<String, Value>,
}

impl Entry {
    fn load(root: &Path, r: &Record) -> Self {
        let path = root.join(&r.folder).join(&r.name);
        let result = package::read(&path).and_then(|p| {
            if p.id == r.id {
                Ok(p)
            } else {
                Err("Identifier changed. Reinstall the package.".into())
            }
        });
        let status = match &result {
            Ok(p) => p.reason.clone(),
            Err(e) => format!("Reinstall this plug-in: {e}"),
        };
        Self {
            path,
            package: result.ok(),
            status,
            host: None,
            retried: false,
            transient: BTreeMap::new(),
        }
    }
    fn settings(&self, r: &Record) -> Value {
        self.package
            .as_ref()
            .and_then(|p| p.general.as_ref())
            .map_or_else(|| json!({}), |g| g.settings(&r.values, &self.transient))
    }
    fn start(&mut self, r: &Record, online: bool, state: &State) {
        let Some(p) = &self.package else { return };
        if !p.can_start(r.enabled, online) {
            return;
        }
        self.host = None;
        if let Err(err) = self.restore_secrets(r) {
            self.status = err.to_string();
            return;
        }
        let p = self.package.as_ref().unwrap();
        let g = p.general.as_ref().unwrap();
        let mut helper = offline::helper();
        if online {
            helper.set_file_name("NetworkPluginHost");
        }
        let mut host = Host::start(
            self.path.clone(),
            g.tool.clone(),
            online,
            helper,
            |id, event| macos::dispatch(Message::Plugin(id, event)),
        );
        host.api.permissions = protocol::Permissions::for_package(p);
        host.api.saved = r.windows.clone();
        match skin::load(&self.path, g, &self.settings(r)) {
            Ok(Some(s)) => {
                host.api.window = true;
                host.api
                    .ext
                    .windows
                    .insert("@skin".into(), s["title"].as_str().unwrap().into());
                host.api.skin = Some(s);
            }
            Err(e) => {
                self.status = format!("Invalid plug-in skin: {e}");
                return;
            }
            _ => {}
        }
        let supports = supported(&p.kind);
        let mut hello = json!({"event":"hello","api":1,"version":env!("CARGO_PKG_VERSION"),"offline":!online,"settings":self.settings(r),"supports":supports});
        if g.requires.iter().any(|s| s == "cache") {
            match cache_root().and_then(|dir| Ok(tempfile::tempdir_in(dir)?)) {
                Ok(cache) => {
                    hello["cache"] = json!(cache.path());
                    host.api.cache = Some(cache)
                }
                Err(e) => {
                    self.status = e.to_string();
                    return;
                }
            }
        }
        host.post(hello);
        publish(&mut host, None, state);
        self.host = Some(host);
        self.status = "Running".into();
    }
}

fn row_url(row: &crate::list::Row, owner: Uuid) -> String {
    row.remote
        .as_ref()
        .and_then(|r| r.owned_url(owner))
        .map(str::to_owned)
        .unwrap_or_else(|| format!("yarixamp://track/{}", row.id))
}

fn station_url(state: &State, online: bool, recorder: bool) -> Option<&str> {
    let (address, _) = state.station.as_ref()?;
    (online && recorder && profile::public_station(address)).then_some(address)
}

fn publish(h: &mut Host, old: Option<&State>, s: &State) {
    h.events(old, s);
    if old.is_none_or(|o| {
        o.station != s.station
            || o.current != s.current
            || o.title != s.title
            || o.duration != s.duration
            || o.channels != s.channels
            || o.rate != s.rate
            || o.bitrate != s.bitrate
            || o.playing_row.as_ref().map(|r| r.0) != s.playing_row.as_ref().map(|r| r.0)
    }) && (s.current != 0 || s.station.is_some())
    {
        let (index, title, artist) = match &s.playing_row {
            Some((i, row)) if row.id == s.current && s.station.is_none() => {
                (*i + 1, &row.track.title[..], &row.track.artist[..])
            }
            _ => (1, &s.title[..], ""),
        };
        let mut track = json!({"event":"track","url":format!("yarixamp://track/{}",s.current),
            "bitrate":s.bitrate,"sampleRate":s.rate,"channels":s.channels,"index":index,"title":title,"artist":artist,"duration":s.duration,"stream":s.station.is_some()});
        if let Some((_, row)) = &s.playing_row
            && row.id == s.current
            && s.station.is_none()
        {
            track["url"] = json!(row_url(row, h.token));
        }
        if let Some(url) = station_url(s, h.online, h.api.permissions.recorder) {
            track["stationURL"] = json!(url);
        }
        if h.api.permissions.files
            && let Some(path) = protocol::local(s)
        {
            track["file"] = json!(path)
        }
        h.post(track);
    }
    if old.is_none_or(|o| o.status != s.status || o.position as u64 != s.position as u64) {
        let state = match s.status {
            Status::Playing => "playing",
            Status::Paused => "paused",
            Status::Stopped => "stopped",
        };
        h.post(json!({"event":"state","state":state,"position":s.position}));
    }
    if old.is_none_or(|o| o.volume != s.volume) {
        h.post(json!({"event":"volume","value":(s.volume*100.).round() as i32}));
    }
}

#[derive(Default)]
pub struct Manager {
    root: PathBuf,
    registry: Registry,
    entries: Vec<Entry>,
    stop_sent: bool,
    gain_active: bool,
    pending: Vec<gain::Prepare>,
}

impl Manager {
    pub fn open(dir: &Path, state: &State) -> Result<Self> {
        let root = dir.join("Plug-ins");
        if !root.try_exists()? {
            fs::create_dir(&root)?
        }
        if !root.symlink_metadata()?.is_dir() {
            return Err("Invalid plug-in directory".into());
        }
        let path = root.join("plugins.json");
        let registry: Registry = if path.try_exists()? {
            serde_json::from_slice(&fs::read(path)?)?
        } else {
            Registry::default()
        };
        for (i, r) in registry.packages.iter().enumerate() {
            if Uuid::parse_str(&r.folder)?.to_string() != r.folder
                || Path::new(&r.name).file_name() != Some(r.name.as_ref())
                || !is_package(Path::new(&r.name))
                || registry.packages[..i]
                    .iter()
                    .any(|p| p.folder == r.folder || p.id == r.id)
            {
                return Err("Invalid plug-in registry".into());
            }
        }
        let entries = registry
            .packages
            .iter()
            .map(|r| Entry::load(&root, r))
            .collect();
        let mut m = Self {
            root,
            registry,
            entries,
            stop_sent: false,
            gain_active: false,
            pending: vec![],
        };
        m.converter();
        for (e, r) in m.entries.iter_mut().zip(&m.registry.packages) {
            e.start(r, false, state);
        }
        Ok(m)
    }
    fn save(&mut self, next: Registry) -> Result<()> {
        if self.root.as_os_str().is_empty() {
            return Err("Plug-in profile unavailable".into());
        }
        profile::write(&self.root.join("plugins.json"), &serde_json::to_vec(&next)?)?;
        self.registry = next;
        Ok(())
    }
    fn converter(&self) {
        let managed = self.registry.packages.iter().position(|r| r.id == FFMPEG);
        let path = if let Some(i) = managed {
            (self.registry.packages[i].enabled
                && self.entries[i]
                    .package
                    .as_ref()
                    .is_some_and(|p| p.kind == "converter" && p.reason.is_empty()))
            .then(|| self.entries[i].path.clone())
        } else if self.registry.disable_default_converter {
            None
        } else {
            offline::default_plugin(&offline::helper())
        };
        offline::set_plugin(path);
        decoder::refresh(self);
    }
    pub(crate) fn installed_ids(&self) -> Vec<String> {
        self.registry
            .packages
            .iter()
            .map(|p| p.id.clone())
            .collect()
    }
    fn install(&mut self, source: &Path, confirm: impl FnOnce(String) -> bool) -> Result<()> {
        if self.root.as_os_str().is_empty()
            || !is_package(source)
            || !source.symlink_metadata()?.is_dir()
        {
            return Err("Choose a .yarixplugin or .macampplugin package".into());
        }
        let name = source
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Invalid package name")?
            .to_string();
        if self
            .root
            .canonicalize()?
            .starts_with(source.canonicalize()?)
        {
            return Err("Cannot install the profile directory".into());
        }
        let stage = tempfile::tempdir_in(&self.root)?;
        let path = stage.path().join(&name);
        package::copy(source, &path)?;
        let p = package::read(&path)?;
        if p.id == FFMPEG && (p.kind != "converter" || !p.reason.is_empty()) {
            return Err("Reserved converter identifier".into());
        }
        let mut next = self.registry.clone();
        let existing = next.packages.iter().position(|r| r.id == p.id);
        let verb = if existing.is_some() {
            "Replace and reset settings for"
        } else {
            "Install"
        };
        let mut access = String::new();
        if let Some(g) = &p.general {
            if g.requires.iter().any(|s| {
                matches!(
                    s.as_str(),
                    "track.gain"
                        | "track.file"
                        | "tags.reread"
                        | "menu.items"
                        | "playlist.selection"
                )
            }) || p.id == "com.yarixamp.plugin.lyrics"
            {
                access.push_str("When enabled, this tool receives local track paths.\n");
            }
            if g.requires.iter().any(|s| s == "radio.record") {
                access.push_str("Network approval also shares public radio URLs.\n");
            }
            if g.requires.iter().any(|s| s == "playlist.read") {
                access.push_str("It can read playlist details.\n");
            }
        }
        if !confirm(format!(
            "{verb} {} {}?\n{}\n{access}The new copy starts disabled.",
            p.title, p.version, p.id
        )) {
            return Ok(());
        }
        let folder = Uuid::new_v4().to_string();
        let dest = self.root.join(&folder);
        let record = Record {
            folder,
            name,
            id: p.id,
            enabled: false,
            remembered: Default::default(),
            windows: Default::default(),
            values: BTreeMap::new(),
        };
        let old = existing.map(|i| next.packages.remove(i));
        next.packages.push(record);
        fs::rename(stage.path(), &dest)?;
        if let Err(e) = self.save(next) {
            fs::remove_dir_all(dest)?;
            return Err(e);
        }
        if let Some(i) = existing {
            self.entries.remove(i);
        }
        self.entries.push(Entry::load(
            &self.root,
            self.registry.packages.last().unwrap(),
        ));
        self.converter();
        if let Some(r) = old {
            secrets::forget(&self.root, &r)?;
            fs::remove_dir_all(self.root.join(r.folder))?
        }
        Ok(())
    }
    fn remove(&mut self, i: usize) -> Result<()> {
        let mut next = self.registry.clone();
        let old = next.packages.remove(i);
        self.save(next)?;
        self.entries.remove(i);
        self.converter();
        secrets::forget(&self.root, &old)?;
        let dir = self.root.join(old.folder);
        if dir.try_exists()? {
            fs::remove_dir_all(dir)?
        }
        Ok(())
    }
    pub fn publish(&mut self, old: &State, s: &State) {
        for h in self.entries.iter_mut().filter_map(|e| e.host.as_mut()) {
            publish(h, Some(old), s)
        }
        if self.gain_active
            && (old.current != s.current
                || old.external.as_ref().map(std::sync::Arc::as_ptr)
                    != s.external.as_ref().map(std::sync::Arc::as_ptr))
        {
            self.sync_gain(s);
        }
    }
    pub fn smoke(dir: &Path, source: &Path) -> Result<()> {
        let mut m = Self::open(dir, &State::default())?;
        m.install(source, |_| true)?;
        assert!(m.entries[0].host.is_none());
        m.panel(true);
        protocol::smoke();
        let e = &m.entries[0];
        let r = &m.registry.packages[0];
        if let Some(g) = e.package.as_ref().and_then(|p| p.general.as_ref())
            && let Some(s) = skin::load(&e.path, g, &e.settings(r))?
        {
            protocol::smoke_skin(s);
        }
        m.remove(0)?;
        m.panel(false);
        println!("Plug-in panel and disposable install passed");
        Ok(())
    }
    pub(crate) fn panel(&self, show: bool) {
        if !show && !unsafe { desktop_plugins_visible() } {
            return;
        }
        let mut rows = vec![];
        for (r, e) in self.registry.packages.iter().zip(&self.entries) {
            let p = e.package.as_ref();
            let g = p.and_then(|p| p.general.as_ref());
            let online = e.host.as_ref().is_some_and(|h| h.online);
            rows.push(json!({"id":r.folder,"title":p.map_or(&r.name,|p|&p.title),"detail":format!("{}  {}   •   {}",p.map_or("",|p|&p.kind),p.map_or("",|p|&p.version),r.id),
                "enabled":r.enabled,"available":p.is_some_and(|p|p.reason.is_empty()),"network":g.is_some_and(|g|g.network),"online":online,
                "window":e.host.as_ref().is_some_and(|h|h.api.window),"status":e.status,"settings":g.map(|g|&g.settings)}));
        }
        if !self.registry.packages.iter().any(|r| r.id == FFMPEG)
            && offline::default_plugin(&offline::helper()).is_some_and(|p| p.is_dir())
        {
            rows.push(json!({"id":"default","title":"YarixAmp FFmpeg","detail":"Default converter","available":true,"enabled":!self.registry.disable_default_converter,"status":"Used for new conversions only."}));
        }
        #[cfg(feature = "wasm-plugins")]
        if let Some(dir) = self.root.parent() {
            let actions = crate::setup::wasm::actions(dir)
                .iter()
                .map(|title| json!({"title":title}))
                .collect::<Vec<_>>();
            rows.push(json!({"id":"wasm","title":"WebAssembly EQ (experimental)","detail":"Offline EQ plug-ins","status":"Choose an action below. Preview changes before applying.","actionsOnly":true,"settings":actions}));
        }
        let data = CString::new(json!(rows).to_string()).unwrap();
        unsafe { desktop_plugins(data.as_ptr(), show) }
    }
}
#[cfg(feature = "wasm-plugins")]
pub(crate) fn panel_visible() -> bool {
    unsafe { desktop_plugins_visible() }
}

pub fn is_package(path: &Path) -> bool {
    package::native(path)
        || path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("macampplugin"))
}

impl App {
    pub fn plugin_action(&mut self, name: &str, index: usize) {
        #[cfg(feature = "wasm-plugins")]
        if name == "plugins-edit:wasm" {
            return self.wasm_action(index);
        }
        if let Some(payload) = name.strip_prefix("plugins-ui:")
            && let Ok((token, event)) = serde_json::from_str::<(String, Value)>(payload)
            && let Ok(token) = Uuid::parse_str(&token)
            && event["event"] == "placement"
        {
            let frames = self.frames();
            let threshold = if self.view.display.snap {
                (f64::from(self.view.display.snap_distance) * self.scale).round() as i32
            } else {
                0
            };
            if let Err(e) =
                self.plugins
                    .placement(token, &event, frames, threshold, self.view.pinned)
            {
                profile::warn(e)
            }
            return;
        }
        if self.extension_action(name) {
            return;
        }
        let result = self.plugins.action(name, index, &self.state);
        if name == "plugins-install" || name.starts_with("plugins-remove:") {
            self.sync_catalog();
        }
        self.plugin_update(result, !name.starts_with("plugins-ui:"))
    }
    pub fn install_plugin(&mut self, path: &Path) {
        let result = self.plugins.install(path, profile::confirm);
        self.sync_catalog();
        self.plugin_update(result, true)
    }
    pub fn plugin_event(&mut self, token: Uuid, event: Event) {
        if let Event::Command(v) = &event {
            if v["cmd"] == "review_tags" {
                return self.review_tags(token, v);
            }
            if v["cmd"] == "enqueue" {
                return self.plugin_enqueue(token, v);
            }
            self.remote_options(token, v)
        }
        let result = self
            .plugins
            .event(token, event, &self.state)
            .map(|command| match command {
                Some(Command::Select(i, None)) => self.play_row(i),
                Some(c) => self.send(c),
                None => {}
            });
        self.plugin_update(result, false);
    }
    fn plugin_update(&mut self, result: Result<()>, show: bool) {
        if let Err(e) = result {
            profile::warn(e)
        }
        let stop = self.plugins.stop_after();
        if stop != self.plugins.stop_sent {
            self.plugins.stop_sent = stop;
            self.send(Command::PluginStopAfter(stop));
        }
        self.plugin_gain_mode();
        self.plugins.sync_gain(&self.state);
        self.plugin_colors(false);
        self.extension_menus();
        self.plugins.panel(show)
    }
}

#[cfg(test)]
mod tests;

pub(crate) fn presets(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) -> Result<()> {
    let root = dir.join("Plug-ins");
    let path = root.join("plugins.json");
    if !path.exists() {
        return Ok(());
    }
    let registry: Registry = serde_json::from_slice(&fs::read(path)?)?;
    for r in registry.packages.into_iter().filter(|r| r.enabled) {
        if Uuid::parse_str(&r.folder).is_ok()
            && Path::new(&r.name).file_name() == Some(r.name.as_ref())
        {
            let bundle = root.join(r.folder).join(r.name);
            if let Ok(p) = package::read(&bundle)
                && p.id == r.id
                && matches!(
                    (ext, p.kind.as_str()),
                    ("avs", "avs-presets") | ("milk", "milkdrop-presets")
                )
            {
                crate::studio::catalog(&package::resources(&bundle), ext, 8, out)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
impl Manager {
    pub(crate) fn check_catalog_remove(&mut self) {
        assert_eq!(self.entries.len(), 1);
        let path = self.entries[0].path.clone();
        self.remove(0).unwrap();
        assert!(!path.exists() && self.registry.packages.is_empty());
    }
    pub(crate) fn check_catalog_install(&mut self, source: &Path) {
        let before = self.installed_ids();
        self.install(source, |_| false).unwrap();
        assert_eq!(self.installed_ids(), before);
        self.install(source, |_| true).unwrap();
        assert!(self.entries.last().unwrap().host.is_none());
    }
}
