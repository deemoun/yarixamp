use crate::{App, Panel, audio::Command, profile, view::Menu};
use std::{error::Error, fs::File, io::Read};
use winit::keyboard::{Key, NamedKey};
use yarixamp_core::audio::presets::{self, BUILTINS, Preset};

pub const PAGE: usize = 10;
const LOAD: usize = BUILTINS.len() + 1;
const SAVE: usize = LOAD + 1;

const NAME: usize = SAVE + 1;
pub const IMPORT: usize = NAME + 1;
pub const USERS: usize = IMPORT + 1;

pub fn label(index: usize, users: &[Preset]) -> &str {
    match index {
        0 => "Flat",
        LOAD => "Load EQF...",
        SAVE => "Save EQF...",
        NAME => "S  Save named preset...",
        IMPORT => "I  Import presets.json...",
        USERS.. => users.get(index - USERS).map_or("", |p| &p.name),
        _ => BUILTINS[index - 1].0,
    }
}

fn confirm(action: &str, name: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("Equalizer presets")
        .set_description(format!("{action} preset “{name}”?"))
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}

fn page(index: usize, len: usize, back: bool) -> usize {
    let pages = len.div_ceil(PAGE);
    let next = (index / PAGE + if back { pages - 1 } else { 1 }) % pages;
    (next * PAGE + index % PAGE).min(len - 1)
}

impl App {
    pub fn set_presets(&mut self, list: Vec<Preset>) {
        self.view.presets = list.into();
        self.send(Command::Presets(self.view.presets.clone()));
    }

    fn edit_presets(&mut self, edit: presets::Edit<'_>) {
        self.view.menu = None;
        let Some(profile) = &self.profile else {
            profile::warn("Cannot change presets without a writable profile.");
            return;
        };
        match presets::edit_users(&profile.dir.join(presets::USER_FILE), edit) {
            Ok(list) => self.set_presets(list),
            Err(e) => profile::warn(format!("Cannot update presets: {e}")),
        }
    }

    pub fn open_presets(&mut self) {
        self.view.drawer_tab = 0;
        if self.view.shade[Panel::Eq as usize] {
            self.shade(Panel::Eq);
        }
        self.view.menu = Some(Panel::Eq);
        self.view.menu_kind = Menu::Presets(0);
        self.redraw();
    }

    pub fn preset_key(&mut self, index: usize, key: &Key) {
        let len = USERS + self.view.presets.len();
        match key.as_ref() {
            Key::Named(NamedKey::Escape) => self.view.menu = None,
            Key::Named(NamedKey::Enter) => self.select_preset(index),
            Key::Character("s" | "S") => self.select_preset(NAME),
            Key::Character("i" | "I") => self.select_preset(IMPORT),
            Key::Character("u" | "U") => self.view.menu_kind = Menu::Presets(NAME),
            Key::Named(NamedKey::Delete | NamedKey::Backspace) => self.delete_preset(index),
            Key::Named(NamedKey::ArrowUp) => {
                self.view.menu_kind = Menu::Presets((index + len - 1) % len)
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.view.menu_kind = Menu::Presets((index + 1) % len)
            }
            Key::Named(
                k @ (NamedKey::ArrowLeft
                | NamedKey::ArrowRight
                | NamedKey::PageUp
                | NamedKey::PageDown),
            ) => {
                self.view.menu_kind = Menu::Presets(page(
                    index,
                    len,
                    matches!(k, NamedKey::ArrowLeft | NamedKey::PageUp),
                ))
            }
            _ => return,
        }
        self.redraw();
    }

    pub fn delete_preset(&mut self, index: usize) {
        if index >= USERS
            && let Some(preset) = self.view.presets.get(index - USERS)
        {
            let name = preset.name.clone();
            self.popup = None;
            if confirm("Delete", &name) {
                self.edit_presets(presets::Edit::Delete(&name));
            }
        }
    }

    pub fn name_key(&mut self, key: &Key) {
        let name = &mut self.view.edit_name;
        let mods = self.view.editor.mods;
        match key.as_ref() {
            Key::Named(NamedKey::Escape) => self.view.menu = None,
            Key::Named(NamedKey::Enter) if !name.trim().is_empty() => {
                let name = name.trim().to_owned();
                if let Menu::Rename(i) = self.view.menu_kind {
                    self.view.menu = None;
                    if let Err(e) = self.rename_mark(i, name) {
                        profile::warn(e);
                    }
                } else if !self.view.presets.iter().any(|p| p.name == name)
                    || confirm("Replace", &name)
                {
                    self.edit_presets(presets::Edit::Save(self.current_preset(name)));
                }
            }
            Key::Named(NamedKey::Backspace) => {
                name.pop();
            }
            Key::Named(NamedKey::Space) if name.len() < 256 => name.push(' '),
            Key::Character(c)
                if !mods.super_key()
                    && !mods.control_key()
                    && name.len() + c.len() <= 256
                    && !c.contains(char::is_control) =>
            {
                name.push_str(c)
            }
            _ => return,
        }
        self.redraw();
    }

    fn current_preset(&self, name: String) -> Preset {
        Preset {
            name,
            preamp_db: self.state.gains[0],
            bands_db: std::array::from_fn(|i| self.state.gains[i + 1]),
        }
    }

    pub fn select_preset(&mut self, index: usize) {
        if index >= USERS + self.view.presets.len() {
            return;
        }
        self.popup = None;
        if index == NAME {
            self.view.edit_name.clear();
            self.view.menu_kind = Menu::NamePreset;
            self.win(Panel::Eq).focus_window();
            return;
        }
        self.view.menu = None;
        if index == IMPORT {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("YarixAmp presets", &["json"])
                .pick_file()
            {
                self.edit_presets(presets::Edit::Import(&path));
            }
        } else if let Err(e) = self.apply_preset(index) {
            profile::warn(e);
        }
    }

    fn apply_preset(&self, index: usize) -> Result<(), Box<dyn Error>> {
        let dialog = || rfd::FileDialog::new().add_filter("Winamp EQ library", &["eqf"]);
        let preset = match index {
            0 => {
                self.send(Command::Gains([0.; 11]));
                return Ok(());
            }
            LOAD => {
                let Some(path) = dialog().pick_file() else {
                    return Ok(());
                };
                let mut bytes = Vec::new();
                File::open(path)?
                    .take(presets::MAX_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)?;
                presets::decode(&bytes)
                    .and_then(|v| v.into_iter().next())
                    .ok_or("Invalid or empty EQF library")?
            }
            SAVE => {
                let Some(path) = dialog().set_file_name("winamp.eqf").save_file() else {
                    return Ok(());
                };
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("eqf"))
                {
                    return Err("Choose an .eqf file".into());
                }
                let preset = self.current_preset(
                    path.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                );
                profile::write(
                    &path,
                    &presets::encode(&[preset]).ok_or("Invalid EQ preset")?,
                )?;
                return Ok(());
            }
            USERS.. => self.view.presets[index - USERS].clone(),
            _ => presets::builtin(BUILTINS[index - 1]),
        };
        self.send(Command::Gains(preset.gains()));
        Ok(())
    }
}

#[test]
fn preset_pages_include_flat_and_file_actions() {
    assert_eq!(SAVE + 1, PAGE * 2);
    assert_eq!(label(0, &[]), "Flat");
    assert_eq!(label(PAGE + 3, &[]), "Rock");
    assert_eq!(label(SAVE, &[]), "Save EQF...");
}

#[test]
fn partial_user_pages_wrap_and_ignore_blank_rows() {
    let users = [presets::builtin(BUILTINS[0])];
    let len = USERS + users.len();
    assert_eq!(page(0, len, true), NAME);
    assert_eq!(page(19, len, false), USERS);
    assert_eq!(page(USERS, len, false), 2);
    assert_eq!(label(USERS, &users), "Classical");
    assert_eq!(label(len, &users), "");
}
