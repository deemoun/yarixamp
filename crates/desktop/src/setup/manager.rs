use super::*;
use crate::portable_plugin::Running;
use serde_json::{Value, json};
use yarixamp_core::plugins::Setting;
use yarixamp_plugin_host::Installed;

const FIRST: usize = 5;
const SIZE: usize = 6;
const PREV: usize = FIRST + SIZE;
const NEXT: usize = PREV + 1;
const REMOVE: usize = NEXT + 1;

pub(crate) struct Slot {
    pub item: Installed,
    pub live: Option<Running>,
    pub permissions: yarixamp_plugin_host::Permissions,
}

impl Slot {
    fn new(item: Installed) -> Self {
        Self {
            item,
            live: None,
            permissions: Default::default(),
        }
    }
    pub fn stop(&mut self) {
        self.live = None;
        self.permissions = Default::default();
        self.item.clear_private();
    }
    fn label(&self) -> String {
        let package = &self.item.package;
        let state = if self.live.is_some() {
            " • Running"
        } else {
            ""
        };
        format!("{} {}{state}", package.title, package.version)
    }
    fn fields(&self) -> &[Setting] {
        &self.item.package.general.as_ref().unwrap().settings
    }
    fn change(&mut self, key: &str, value: Value) -> std::io::Result<()> {
        self.item.set(key, value)?;
        if let Some(r) = &self.live
            && let Err(e) = r
                .host
                .post(json!({"event":"settings","offline":true,"settings":self.item.settings()}))
        {
            self.stop();
            return Err(e);
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Manager {
    loaded: bool,
    pub entries: Vec<Slot>,
    pub selected: usize,
    offset: usize,
    pub edit: Option<String>,
}

impl Manager {
    pub(crate) fn stop(&mut self, index: usize) {
        if index == self.selected {
            self.edit = None;
        }
        self.entries[index].stop();
    }

    fn field(&self, row: usize) -> Option<&Setting> {
        if !(FIRST..PREV).contains(&row) {
            return None;
        }
        self.entries
            .get(self.selected)?
            .fields()
            .get(self.offset + row - FIRST)
    }
    pub(super) fn options(&self, row: usize) -> (Vec<String>, usize) {
        if row == 1 {
            return (
                self.entries.iter().map(Slot::label).collect(),
                self.selected,
            );
        }
        let Some(f) = self.field(row) else {
            return Default::default();
        };
        let settings = self.entries[self.selected].item.settings();
        let index = f
            .choices
            .iter()
            .position(|s| settings[&f.key] == *s)
            .unwrap_or_default();
        (f.choices.clone(), index)
    }
    fn rows(&self) -> Vec<usize> {
        let mut rows = vec![0];
        if let Some(slot) = self.entries.get(self.selected) {
            rows.extend(1..FIRST);
            let n = slot.fields().len();
            rows.extend(FIRST..FIRST + (n - self.offset).min(SIZE));
            if self.offset > 0 {
                rows.push(PREV)
            }
            if self.offset + SIZE < n {
                rows.push(NEXT)
            }
            rows.push(REMOVE);
        }
        rows
    }
    pub(super) fn render(&self, p: &mut Paint, focus: usize, catalog: bool) {
        let t = p.theme;
        p.section(7, "Plug-ins");
        p.button(418, FOOTER, 78, "Close");
        p.label(
            16,
            37,
            480,
            "Offline only. Stopping a plug-in clears its permissions.",
            t.label,
        );
        let slot = self.entries.get(self.selected);
        if slot.is_none() {
            p.label(20, 126, 470, "No plug-ins installed.", t.label);
            p.label(
                20,
                154,
                470,
                "Choose Install… and select an unpacked .yarixplugin folder.",
                t.label,
            );
            p.label(
                20,
                182,
                470,
                "Only install trusted plug-ins. They start disabled.",
                t.label,
            );
        }
        let settings = slot.map(|s| s.item.settings()).unwrap_or_default();
        for row in self.rows() {
            let y = 70 + row * pages::STEP;
            if focus == row {
                p.rect(10, y, 3, 24, t.accent);
            }
            if row == 0 {
                if catalog {
                    p.button(20, y, 150, "Catalog...");
                }
                #[cfg(feature = "wasm-plugins")]
                p.button(180, y, 150, "WASM EQ...");
                #[cfg(not(feature = "wasm-plugins"))]
                p.label(
                    if catalog { 184 } else { 20 },
                    y,
                    147,
                    "Local folder",
                    t.label,
                );
                p.button(340, y, 150, "Install...");
                continue;
            }
            let slot = slot.unwrap();
            let package = &slot.item.package;
            let label = match row {
                1 => "Installed",
                2 => &package.id,
                3 => "Share track details and player state",
                4 => "Allow playback controls",
                PREV | NEXT => "Settings",
                REMOVE => "Delete copy and settings",
                _ => &self.field(row).unwrap().title,
            };
            p.label(
                20,
                y,
                if matches!(row, 1 | FIRST..PREV) {
                    184
                } else {
                    310
                },
                label,
                t.label,
            );
            match row {
                1 => choices::field(p, pages::PLUGINS, row, label, &slot.label()),
                2 => p.button(
                    340,
                    y,
                    150,
                    if slot.live.is_some() { "Stop" } else { "Start" },
                ),
                3 | 4 => controls::checkbox(
                    p,
                    468,
                    y,
                    if row == 3 {
                        slot.permissions.read
                    } else {
                        slot.permissions.control
                    },
                ),
                PREV => p.button(340, y, 150, "Previous"),
                NEXT => p.button(340, y, 150, "Next"),
                REMOVE => p.button(340, y, 150, "Remove..."),
                _ => {
                    let f = self.field(row).unwrap();
                    let v = &settings[&f.key];
                    match f.kind.as_str() {
                        "checkbox" => controls::checkbox(p, 468, y, v == true),
                        "choice" => choices::field(
                            p,
                            pages::PLUGINS,
                            row,
                            label,
                            v.as_str().unwrap_or_default(),
                        ),
                        "button" => p.button(340, y, 150, "Run"),
                        _ => {
                            let editing = focus == row && self.edit.is_some();
                            let mut text = if editing {
                                self.edit.clone().unwrap()
                            } else {
                                v.as_str()
                                    .map(String::from)
                                    .unwrap_or_else(|| v.to_string())
                            };
                            if matches!(f.kind.as_str(), "secret" | "qr") {
                                text = "*".repeat(text.chars().count().min(24));
                            }
                            if editing {
                                text = format!(
                                    "{}|",
                                    text.chars()
                                        .skip(text.chars().count().saturating_sub(20))
                                        .collect::<String>()
                                );
                            }
                            p.rect(210, y, 280, 24, t.bg);
                            p.label(216, y, 268, &text, t.ink);
                        }
                    }
                }
            }
        }
        p.label(
            16,
            FOOTER,
            396,
            if self.edit.is_some() {
                "Enter to save, Esc to cancel."
            } else {
                "Tab to select, Enter to change."
            },
            t.label,
        );
    }
}

impl App {
    pub(super) fn load_plugins(&mut self) {
        let Some(profile) = &self.profile else { return };
        let m = &mut self.setup.manager;
        if m.loaded {
            return;
        }
        match Installed::list(&profile.dir.join("PortablePlugins")) {
            Err(e) => profile::warn(e),
            Ok(items) => {
                for item in items {
                    match item {
                        Ok(i) => m.entries.push(Slot::new(i)),
                        Err(e) => profile::warn(format!("Cannot read installed plug-in: {e}")),
                    }
                }
                m.entries
                    .sort_by(|a, b| a.item.package.title.cmp(&b.item.package.title));
                m.loaded = true;
            }
        }
    }
    pub(super) fn plugin_choice(&mut self, row: usize, index: usize) {
        #[cfg(feature = "wasm-plugins")]
        if row == 0 {
            return self.wasm_action(index);
        }
        let m = &mut self.setup.manager;
        if row == 1 {
            m.selected = index;
            m.offset = 0;
        } else if let Some(f) = m.field(row).cloned()
            && let Err(e) = m.entries[m.selected].change(&f.key, json!(f.choices[index]))
        {
            profile::warn(e)
        }
    }
    pub(super) fn plugin_click(&mut self, x: usize, y: usize) {
        if !(15..490).contains(&x) || y < 70 || (y - 70) % pages::STEP >= 24 {
            return;
        }
        let row = (y - 70) / pages::STEP;
        if row == 0 && (20..170).contains(&x) && self.setup.plugin_catalog {
            return self.select_page(pages::CATALOG);
        }
        #[cfg(feature = "wasm-plugins")]
        if row == 0 && (180..330).contains(&x) {
            self.setup.manager.edit = None;
            self.setup.focus = 0;
            return self.open_dropdown(0);
        }
        if row == 0 && x < 340 {
            return;
        }
        if self.setup.manager.rows().contains(&row) {
            self.setup.focus = row;
            self.setup.manager.edit = None;
            self.plugin_action(row);
        }
    }
    pub(super) fn plugin_key(&mut self, key: Key<&str>, repeat: bool) -> bool {
        use NamedKey::*;
        let row = self.setup.focus;
        let m = &mut self.setup.manager;
        if let Some(text) = &mut m.edit {
            match key {
                Key::Named(Escape) => m.edit = None,
                Key::Named(Backspace) => {
                    text.pop();
                }
                Key::Named(Space) if text.len() < 4096 => text.push(' '),
                Key::Character(s)
                    if text.len() + s.len() <= 4096 && !s.chars().any(char::is_control) =>
                {
                    text.push_str(s)
                }
                Key::Named(Enter) if !repeat => {
                    let Some(f) = m.field(row).cloned() else {
                        return true;
                    };
                    let text = m.edit.as_ref().unwrap();
                    let value = if f.kind == "number" {
                        json!(text.parse::<i64>().ok())
                    } else {
                        json!(text)
                    };
                    if !f.accepts(&value) {
                        profile::warn(format!(
                            "Enter a number from {} to {}.",
                            f.min.unwrap(),
                            f.max.unwrap()
                        ));
                    } else {
                        m.edit = None;
                        if let Err(e) = m.entries[m.selected].change(&f.key, value) {
                            profile::warn(e);
                        }
                    }
                }
                _ => {}
            }
            return true;
        }
        if self.setup.mods.control_key() {
            return false;
        }
        let rows = m.rows();
        let i = rows.iter().position(|&r| r == row).unwrap_or(0);
        match key {
            #[cfg(feature = "wasm-plugins")]
            Key::Named(ArrowRight) if row == 0 && !repeat => self.open_dropdown(0),
            Key::Named(Enter | Space) if !repeat => self.plugin_action(row),
            Key::Named(ArrowUp | ArrowDown | Tab) => {
                let back = key == Key::Named(ArrowUp)
                    || (key == Key::Named(Tab) && self.setup.mods.shift_key());
                self.setup.focus = rows[(i + if back { rows.len() - 1 } else { 1 }) % rows.len()];
            }
            _ => return false,
        }
        true
    }

    pub(super) fn install_portable(&mut self, path: &std::path::Path) {
        let Some(profile) = &self.profile else { return };
        let m = &mut self.setup.manager;
        if !profile::confirm(format!(
            "Install a private copy of {}? It will stay stopped.",
            path.file_name().unwrap_or_default().to_string_lossy()
        )) {
            return;
        }
        match Installed::install(
            &profile.dir.join("PortablePlugins"),
            path,
            m.entries.iter().map(|s| &s.item),
        ) {
            Ok(item) => {
                m.selected = m.entries.len();
                m.entries.push(Slot::new(item));
                m.offset = 0;
            }
            Err(e) => profile::warn(e),
        }
    }
    fn plugin_action(&mut self, row: usize) {
        if self.smoke || cfg!(feature = "benchmark") {
            return;
        }
        if self.profile.is_none() {
            return profile::warn("A writable profile is required.");
        }
        let m = &mut self.setup.manager;
        let i = m.selected;
        if row == 0 {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Install a .yarixplugin folder")
                .pick_folder()
            else {
                return;
            };
            self.install_portable(&path);
            return;
        }
        let field = m.field(row).cloned();
        let Some(slot) = m.entries.get_mut(i) else {
            return;
        };
        match row {
            1 => self.open_dropdown(row),
            2 if slot.live.is_some() => slot.stop(),
            2 => match self.launch_plugin(None) {
                Ok(run) => self.setup.manager.entries[i].live = Some(run),
                Err(e) => {
                    self.setup.manager.entries[i].stop();
                    profile::warn(format!("Cannot start offline plug-in. {e}"))
                }
            },
            3 | 4 => {
                if slot.live.is_some() {
                    if profile::confirm(
                        "Stop this plug-in and clear both permissions before changing access?",
                    ) {
                        slot.stop();
                    }
                } else if row == 3 {
                    slot.permissions.read = !slot.permissions.read;
                } else {
                    slot.permissions.control = !slot.permissions.control;
                }
            }
            PREV | NEXT => {
                if row == PREV {
                    m.offset -= SIZE
                } else {
                    m.offset += SIZE
                }
                self.setup.focus = FIRST;
            }
            REMOVE => {
                if profile::confirm(format!(
                    "Remove {} and its settings? The source folder will be kept.",
                    slot.item.package.title
                )) {
                    slot.stop();
                    if let Err(e) = slot.item.remove() {
                        return profile::warn(e);
                    }
                    m.entries.remove(i);
                    m.selected = 0;
                    m.offset = 0;
                    self.setup.focus = 0;
                }
            }
            _ => {
                if let Some(f) = field {
                    let value = &slot.item.settings()[&f.key];
                    match f.kind.as_str() {
                        "checkbox" => {
                            if let Err(e) = slot.change(&f.key, json!(value != true)) {
                                profile::warn(e)
                            }
                        }
                        "choice" => self.open_dropdown(row),
                        "button" => {
                            let Some(r) = &slot.live else {
                                return profile::warn("Start the plug-in first.");
                            };
                            if f.confirm.is_none_or(profile::confirm)
                                && let Err(e) = r.host.post(json!({"event":"button","key":f.key}))
                            {
                                profile::warn(e)
                            }
                        }
                        _ => {
                            m.edit = Some(
                                value
                                    .as_str()
                                    .map(String::from)
                                    .unwrap_or_else(|| value.to_string()),
                            )
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn installed_controls() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("Test.yarixplugin");
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    let dir = bundle.join(format!("bin/{}-{arch}", std::env::consts::OS));
    fs::create_dir_all(&dir).unwrap();
    if cfg!(windows) {
        fs::write(dir.join("test.exe"), b"MZ00").unwrap()
    } else {
        fs::write(dir.join("test"), b"\x7fELF").unwrap()
    }
    let settings = json!([
        {"type":"checkbox","key":"enabled","title":"Enabled","default":true},
        {"type":"choice","key":"mode","title":"Mode","choices":["A","B"],"default":"B"},
        {"type":"number","key":"duration","title":"Duration","min":0,"max":30,"default":5},
        {"type":"secret","key":"pass","title":"Password","default":""},
        {"type":"text","key":"label","title":"Label","default":"Test"},
        {"type":"button","key":"run","title":"Run action"},
        {"type":"text","key":"more","title":"Other","default":"More"}
    ]);
    fs::write(bundle.join("manifest.json"),json!({"formatVersion":1,"kind":"general","api":1,"tool":"test","title":"Test","id":"example.test","version":"1","settings":settings}).to_string()).unwrap();
    let mut panel = Setup {
        page: pages::PLUGINS,
        ..Default::default()
    };
    let item = Installed::install(&root.path().join("profile"), &bundle, &[]).unwrap();
    let mut slot = Slot::new(item);
    slot.change("pass", json!("test")).unwrap();
    slot.permissions.read = true;
    panel.manager.entries.push(slot);
    panel.manager.edit = Some("unsaved password".into());
    panel.manager.stop(0);
    assert!(panel.manager.edit.is_none());
    let slot = &panel.manager.entries[0];
    assert!(!slot.permissions.read && !slot.permissions.control);
    assert_eq!(slot.item.settings()["pass"], "");
    assert_eq!(panel.manager.options(FIRST + 1).1, 1);
    assert!(panel.manager.rows().contains(&NEXT));
    if let Some(font) = controls::font() {
        controls::panel_preview(
            "desktop-plugins",
            Canvas::preview().theme,
            &font,
            WIDTH,
            HEIGHT,
            |p| panel.render(p, &State::default(), &View::default(), 1.5),
        );
    }
    panel.manager.offset = SIZE;
    assert_eq!(panel.manager.field(FIRST).unwrap().key, "more");
    assert!(panel.manager.rows().contains(&PREV));
    assert!(!panel.manager.rows().contains(&NEXT));
}
