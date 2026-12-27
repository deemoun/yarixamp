use super::*;
use std::{fs, io::Read, path::Path};
use yarixamp_core::plugins::wasm;

pub(crate) struct Preview {
    gains: [f32; 11],
    install: Option<Vec<u8>>,
}

fn prepare(
    path: Option<&Path>,
    install: bool,
    gains: [f32; 11],
) -> Result<Preview, Box<dyn std::error::Error>> {
    let mut data = Vec::new();
    let bytes = if let Some(path) = path {
        if !path.symlink_metadata()?.is_file() {
            return Err("Choose a regular .wasm file.".into());
        }
        fs::File::open(path)?
            .take(wasm::MAX_BYTES as u64 + 1)
            .read_to_end(&mut data)?;
        data.as_slice()
    } else {
        wasm::WARMTH
    };
    Ok(Preview {
        gains: wasm::preview(bytes, gains)?,
        install: install.then_some(data),
    })
}

pub(crate) fn actions(profile: &Path) -> &'static [&'static str] {
    const ITEMS: &[&str] = &[
        "Preview Warmth",
        "Import .wasm...",
        "Run installed EQ",
        "Remove installed EQ...",
    ];
    if profile.join("eq.wasm").is_file() {
        ITEMS
    } else {
        &ITEMS[..2]
    }
}

impl App {
    pub(crate) fn wasm_action(&mut self, index: usize) {
        if self.setup.wasm_busy || self.smoke || cfg!(feature = "benchmark") {
            return;
        }
        let Some(profile) = &self.profile else {
            return profile::warn("A writable profile is required.");
        };
        let file = profile.dir.join("eq.wasm");
        let path = match index {
            0 => None,
            1 => {
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("WebAssembly", &["wasm"])
                    .pick_file()
                else {
                    return;
                };
                Some(path)
            }
            2 => Some(file),
            3 => {
                if profile::confirm("Remove the installed WebAssembly module?") {
                    if let Err(e) = fs::remove_file(file) {
                        profile::warn(e);
                    }
                    #[cfg(target_os = "macos")]
                    self.plugins.panel(false);
                }
                return;
            }
            _ => return,
        };
        self.setup.wasm_busy = true;
        let proxy = self.proxy.clone();
        let gains = self.state.gains;
        if let Err(e) = std::thread::Builder::new().spawn(move || {
            let result = prepare(path.as_deref(), index == 1, gains).map_err(|e| e.to_string());
            let _ = proxy.send_event(Message::Wasm(result));
        }) {
            self.wasm_ready(Err(e.to_string()));
        }
    }

    pub(crate) fn wasm_ready(&mut self, result: Result<Preview, String>) {
        self.setup.wasm_busy = false;
        self.setup.redraw();
        #[cfg(target_os = "macos")]
        if !crate::plugins::panel_visible() {
            return;
        }
        #[cfg(not(target_os = "macos"))]
        if self.setup.display.is_none() || self.setup.page != pages::PLUGINS {
            return;
        }
        let preview = match result {
            Ok(p) => p,
            Err(e) => return profile::warn(e),
        };
        let question = if preview.install.is_some() {
            "Install this module, replacing any previous import, and enable EQ?"
        } else {
            "Enable this EQ curve?"
        };
        let bands = preview.gains[1..]
            .iter()
            .map(|db| format!("{db:+.2}"))
            .collect::<Vec<_>>()
            .join("  ");
        if !profile::confirm(format!(
            "{question}\nPreamp: {:+.2} dB\nBands (low to high, dB):\n{bands}",
            preview.gains[0]
        )) {
            return;
        }
        if let Some(bytes) = preview.install {
            let Some(profile) = &self.profile else { return };
            if let Err(e) = profile::write(&profile.dir.join("eq.wasm"), &bytes) {
                return profile::warn(e);
            }
            #[cfg(target_os = "macos")]
            self.plugins.panel(false);
        }
        self.send(Command::Gains(preview.gains));
        if !self.state.eq {
            self.send(Command::Eq);
        }
    }
}

#[test]
fn imports_only_the_previewed_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("eq.wasm");
    assert_eq!(actions(dir.path()).len(), 2);
    fs::write(&file, wasm::WARMTH).unwrap();
    assert_eq!(actions(dir.path()).len(), 4);
    let preview = prepare(Some(&file), true, [0.; 11]).unwrap();
    fs::write(&file, b"invalid").unwrap();
    assert!(prepare(Some(&file), true, [0.; 11]).is_err());
    assert_eq!(preview.install.as_deref(), Some(wasm::WARMTH));
    assert_eq!(preview.gains, prepare(None, false, [0.; 11]).unwrap().gains);
}
