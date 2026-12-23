//! Local Launch Services choices are separate from exportable playback preferences.
mod icons;
use crate::{App, Message, macos, profile};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{CStr, CString, c_char},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
static BUSY: AtomicBool = AtomicBool::new(false);
unsafe extern "C" {
    fn desktop_types() -> *mut c_char;
    fn desktop_types_free(ptr: *mut c_char);
    fn desktop_type_panel(input: *const c_char) -> *mut c_char;
    fn desktop_default(uti: *const c_char, before: *const c_char, restore: *const c_char) -> bool;
}
fn decode<T: serde::de::DeserializeOwned>(ptr: *mut c_char) -> Result<T> {
    if ptr.is_null() {
        return Err("File types require the macOS 12 or later app bundle".into());
    }
    let value = serde_json::from_slice(unsafe { CStr::from_ptr(ptr) }.to_bytes());
    unsafe { desktop_types_free(ptr) };
    Ok(value?)
}
#[derive(Deserialize)]
struct Handler {
    ext: String,
    kind: String,
    uti: String,
    current: String,
    ours: bool,
}
fn group(items: Vec<Handler>) -> Vec<Handler> {
    let mut rows: Vec<Handler> = vec![];
    for item in items {
        if let Some(existing) = rows.iter_mut().find(|r| r.uti == item.uti) {
            existing.ext.push_str(", .");
            existing.ext.push_str(&item.ext);
        } else {
            rows.push(item)
        }
    }
    rows
}
#[derive(Default, Serialize, Deserialize)]
struct Preferences {
    enqueue: bool,
    maintain: bool,
    selected: BTreeSet<String>,
    previous: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Selection {
    enqueue: bool,
    maintain: bool,
    selected: Vec<i32>,
    icons: [u16; 2],
}
impl Preferences {
    fn read(path: &Path) -> Result<Self> {
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }
    fn save(&self, path: &Path) -> Result<()> {
        profile::write(path, &serde_json::to_vec(self)?)
    }
    fn change(
        &mut self,
        row: &Handler,
        on: bool,
        path: &Path,
        set: impl FnOnce(Option<&str>) -> bool,
    ) -> Result<()> {
        if on != row.ours {
            let target = if on {
                if !row.current.is_empty() {
                    self.previous.insert(row.uti.clone(), row.current.clone());
                } else {
                    self.previous.remove(&row.uti);
                }
                self.save(path)?;
                None
            } else {
                Some(
                    self.previous
                        .get(&row.uti)
                        .ok_or("No previous app. Choose one in Finder → Get Info → Open with.")?
                        .as_str(),
                )
            };
            if !set(target) {
                return Err(
                    "macOS did not change the default. Check Finder → Get Info → Open with.".into(),
                );
            }
        }
        if on {
            self.selected.insert(row.uti.clone());
        } else {
            self.selected.remove(&row.uti);
            self.previous.remove(&row.uti);
        }
        self.save(path)
    }
}
fn set_default(row: &Handler, to: Option<&str>) -> bool {
    let Ok(uti) = CString::new(row.uti.as_str()) else {
        return false;
    };
    let Ok(before) = CString::new(row.current.as_str()) else {
        return false;
    };
    let Ok(target) = to.map(CString::new).transpose() else {
        return false;
    };
    unsafe {
        desktop_default(
            uti.as_ptr(),
            before.as_ptr(),
            target.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
        )
    }
}
impl App {
    pub fn load_file_types(&mut self) {
        if let Err(e) = self.configure_types(true) {
            eprintln!("File types: {e}")
        }
    }
    pub fn file_types(&mut self) {
        if let Err(e) = self.configure_types(false) {
            profile::warn(e)
        }
    }
    fn configure_types(&mut self, startup: bool) -> Result<()> {
        if BUSY.load(Ordering::Acquire) {
            return Err("Wait for macOS to finish changing file types".into());
        }
        let profile = self
            .profile
            .as_ref()
            .ok_or("A writable profile is required")?;
        let path = profile.dir.join("file-types.json");
        let portable = profile.base().is_some();
        let mut prefs = Preferences::read(&path)?;
        self.finder_enqueue = prefs.enqueue;
        if startup && (portable || !prefs.maintain || prefs.selected.is_empty()) {
            return Ok(());
        }
        let exe = std::env::current_exe()?;
        let bundle = exe
            .ancestors()
            .nth(3)
            .filter(|p| p.extension().is_some_and(|s| s == "app"))
            .ok_or("Open the packaged YarixAmp Desktop app to configure file types")?
            .to_owned();
        let converter = crate::offline::plugin_path(&crate::offline::helper())
            .is_some_and(|p| p.is_absolute() && p.is_dir());
        let mut items: Vec<Handler> = decode(unsafe { desktop_types() })?;
        items.retain(|r| {
            converter
                || r.ours
                || !crate::list::needs_converter(Path::new(&format!("file.{}", r.ext)))
        });
        let rows = group(items);
        if rows.is_empty() {
            return Err("No registered file types".into());
        }
        let mut changes = vec![];
        let mut new_icons = None;
        if startup {
            for row in rows {
                if !row.ours && prefs.selected.contains(&row.uti) {
                    changes.push((row, true))
                }
            }
        } else {
            let current = icons::current(&bundle)?;
            let labels: Vec<_> = rows
                .iter()
                .map(|r| {
                    let app = Path::new(&r.current)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("No default");
                    json!({
                        "label":format!("{}   .{}   —   {}",r.kind,r.ext,app),
                        "audio":r.kind=="Audio",
                        "ours":r.ours
                    })
                })
                .collect();
            let data = json!({
                "rows":labels, "enqueue":prefs.enqueue, "maintain":prefs.maintain && !portable,
                "portable":portable, "icons":current, "choices":icons::CHOICES,
                "editable":icons::editable(&bundle)
            });
            let ptr = unsafe { desktop_type_panel(CString::new(data.to_string())?.as_ptr()) };
            if ptr.is_null() {
                return Ok(());
            }
            let choice: Selection = decode(ptr)?;
            if choice.selected.len() != rows.len() {
                return Err("Incomplete file type selection".into());
            }
            if choice.icons != current {
                new_icons = Some(choice.icons)
            }
            prefs.enqueue = choice.enqueue;
            prefs.maintain = choice.maintain && !portable;
            prefs.selected.clear();
            for (row, on) in rows.into_iter().zip(choice.selected) {
                let on = on == 1;
                if row.ours != on {
                    changes.push((row, on))
                } else if on {
                    prefs.selected.insert(row.uti);
                }
            }
            prefs.save(&path)?;
            self.finder_enqueue = prefs.enqueue;
        }
        if changes.is_empty() && new_icons.is_none() {
            return Ok(());
        }
        BUSY.store(true, Ordering::Release);
        std::thread::spawn(move || {
            let result = (|| -> Result<()> {
                for (row, on) in changes {
                    prefs
                        .change(&row, on, &path, |target| set_default(&row, target))
                        .map_err(|e| format!(".{}: {e}", row.ext))?;
                }
                if let Some(ids) = new_icons {
                    icons::install(&bundle, ids)?;
                    icons::register(&bundle)?;
                }
                Ok(())
            })();
            BUSY.store(false, Ordering::Release);
            let message = match result {
                Err(e) => {
                    format!("Stopped applying file types. Earlier changes may have succeeded.\n{e}")
                }
                Ok(()) if startup => return,
                Ok(()) if new_icons.is_some() => {
                    "File types updated. Finder may cache old icons until the next login.".into()
                }
                Ok(()) => "File types updated.".into(),
            };
            macos::dispatch(Message::TypesChanged(message));
        });
        Ok(())
    }
}

#[test]
fn aliases_restore_and_denied_changes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("types.json");
    let selection: Selection = serde_json::from_str(
        r#"{"maintain":false,"selected":[1],"enqueue":false,"icons":[131,102]}"#,
    )?;
    assert_eq!(selection.icons, [131, 102]);
    let mut state = Preferences::read(&path)?;
    assert!(!state.enqueue && !state.maintain);
    let mut rows = group(
        ["aif", "aiff"]
            .map(|ext| Handler {
                ext: ext.into(),
                kind: "Audio".into(),
                uti: "public.aiff-audio".into(),
                current: "/Applications/Music.app".into(),
                ours: false,
            })
            .into(),
    );
    assert_eq!(rows.len(), 1);
    let row = &mut rows[0];
    assert!(state.change(row, true, &path, |_| false).is_err());
    assert!(Preferences::read(&path)?.selected.is_empty());
    state.change(row, true, &path, |target| target.is_none())?;
    row.ours = true;
    let mut saved = Preferences::read(&path)?;
    assert!(saved.selected.contains(&row.uti));
    assert!(saved.change(row, false, &path, |_| false).is_err());
    saved.change(row, false, &path, |target| {
        target == Some("/Applications/Music.app")
    })?;
    assert!(Preferences::read(&path)?.previous.is_empty());
    assert!(
        saved
            .change(row, false, &path, |_| panic!("No guessed fallback"))
            .is_err()
    );
    Ok(())
}
