//! Only the embedded index can name an archive or authorize its contents.
use super::*;
use aws_lc_rs::digest::{SHA256, digest};
use serde::Deserialize;
use std::{
    fs,
    io::{Cursor, Read},
    path::PathBuf,
    sync::LazyLock,
};

const LIMIT: u64 = 32 << 20;
const SEARCH: [usize; 4] = [15, 38, 477, 24];
const ROWS: usize = 11;
const TOP: usize = 77;
const LINE: usize = 26;

#[derive(Deserialize)]
struct Index {
    tag: String,
    items: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    title: String,
    description: String,
    id: String,
    version: String,
    network: bool,
    portable: bool,
    archive: String,
    sha256: String,
}
static INDEX: LazyLock<Index> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../plugins/catalog.json"))
        .expect("embedded plug-in catalog")
});

pub(crate) struct Package {
    _dir: tempfile::TempDir,
    path: PathBuf,
}

impl Item {
    fn prepare(&self, folder: Option<PathBuf>) -> Result<Package, Box<dyn std::error::Error>> {
        let bytes = if let Some(folder) = folder {
            let path = folder.join(&self.archive);
            if !path.symlink_metadata()?.is_file() {
                return Err("Expected a regular ZIP file".into());
            }
            let mut data = Vec::new();
            fs::File::open(path)?
                .take(LIMIT + 1)
                .read_to_end(&mut data)?;
            data
        } else {
            crate::download::plugin_archive(&INDEX.tag, &self.archive, LIMIT)?
        };
        self.verify(&bytes)
    }
    fn verify(&self, bytes: &[u8]) -> Result<Package, Box<dyn std::error::Error>> {
        let hash: String = digest(&SHA256, bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if bytes.len() as u64 > LIMIT || hash != self.sha256 {
            return Err("Archive does not match the reviewed SHA-256".into());
        }
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
        if zip.is_empty() || zip.len() > 1024 {
            return Err("Invalid archive size".into());
        }
        let mut remaining = 128_u64 << 20;
        let mut root = String::new();
        for i in 0..zip.len() {
            let entry = zip.by_index(i)?;
            let name = entry.name()?;
            if i == 0 {
                root = name.split('/').next().unwrap().to_owned();
            }
            if !root.ends_with(".yarixplugin")
                || entry.enclosed_name().is_none()
                || entry.is_symlink()
                || name.contains(['\\', ':'])
                || name.split('/').any(|c| matches!(c, "." | ".."))
                || name.split('/').next() != Some(root.as_str())
            {
                return Err("Invalid plug-in archive path".into());
            }
            remaining = remaining
                .checked_sub(entry.size())
                .ok_or("Plug-in too large")?;
        }
        let dir = tempfile::tempdir()?;
        zip.extract(dir.path())?;
        let path = dir.path().join(root);
        let data = fs::read(path.join("manifest.json"))?;
        yarixamp_core::plugins::package_manifest(&data)?;
        let m: serde_json::Value = serde_json::from_slice(&data)?;
        if m["id"] != self.id
            || m["version"] != self.version
            || m["network"].as_bool().unwrap_or(false) != self.network
        {
            return Err("Unexpected plug-in identity or permissions".into());
        }
        Ok(Package { _dir: dir, path })
    }
}

#[derive(Default)]
pub(super) struct Catalog {
    pub(super) caret: controls::SearchCaret,
    pub(super) folder: Option<PathBuf>,
    query: String,
    selected: usize,
    installed: Vec<String>,
    busy: Option<&'static Item>,
    dismissed: bool,
}

impl Catalog {
    pub(super) fn dismiss(&mut self) {
        self.dismissed = self.busy.is_some();
    }

    fn installed(&self, item: &Item) -> bool {
        self.installed
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&item.id))
    }

    fn accept_result(&mut self) -> bool {
        let Some(item) = self.busy.take() else {
            return false;
        };
        !std::mem::take(&mut self.dismissed) && !self.installed(item)
    }

    fn matches(&self) -> Vec<&'static Item> {
        let q = self.query.trim().to_lowercase();
        INDEX
            .items
            .iter()
            .filter(|i| {
                (cfg!(target_os = "macos")
                    || (i.portable
                        && cfg!(any(
                            target_arch = "x86_64",
                            all(target_os = "linux", target_arch = "aarch64")
                        ))))
                    && [&i.title, &i.description, &i.id]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q))
            })
            .collect()
    }
    fn edit(&mut self, text: &str) {
        if self.query.len() + text.len() <= 256 && !text.contains(char::is_control) {
            self.query.push_str(text);
        }
        self.caret.reset();
        self.selected = 0;
    }
    pub(super) fn step(&mut self, n: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(n)
            .min(self.matches().len().saturating_sub(1));
    }
    fn top(&self, count: usize) -> usize {
        self.selected
            .saturating_sub(ROWS / 2)
            .min(count.saturating_sub(ROWS))
    }
    pub(super) fn render(&self, p: &mut Paint) {
        let t = p.theme;
        self.caret.draw(
            p,
            SEARCH,
            ["Search plug-ins", "Search names and descriptions"],
            &self.query,
            false,
            !self.query.is_empty(),
        );
        let items = self.matches();
        p.rect(14, TOP, 478, ROWS * LINE, t.bg);
        let top = self.top(items.len());
        for (i, item) in items.iter().enumerate().skip(top).take(ROWS) {
            let y = TOP + (i - top) * LINE;
            let color = if i == self.selected {
                p.rect(14, y, 478, LINE, t.selected);
                t.selected_text
            } else {
                t.ink
            };
            p.label(21, y + 1, 251, &item.title, color);
            p.label(278, y + 1, 80, &item.version, color);
            let status = if self.installed(item) {
                "Installed"
            } else if item.network {
                "Network"
            } else {
                "Offline"
            };
            p.label(373, y + 1, 115, status, color);
        }
        if let Some(item) = items.get(self.selected) {
            p.button(15, 374, 41, "<");
            p.button(61, 374, 41, ">");
            p.label(
                114,
                374,
                370,
                &format!("{} / {}   {}", self.selected + 1, items.len(), item.title),
                t.highlight,
            );
            p.label(15, 407, 477, &item.description, t.ink);
            p.label(
                15,
                438,
                477,
                if item.network {
                    "Network access requires separate approval."
                } else {
                    "Runs offline. Installed plug-ins start disabled."
                },
                t.label,
            );
            if self.installed(item) {
                p.label(
                    15,
                    FOOTER,
                    394,
                    "Installed. Manage it in Plug-ins.",
                    t.highlight,
                );
            } else if self.busy.is_none() {
                if self.folder.is_some() {
                    p.button(15, FOOTER, 174, "Install local ZIP");
                    p.button(15, 477, 174, "Change folder...");
                } else {
                    p.button(15, FOOTER, 174, "From ZIP folder...");
                }
                p.button(197, FOOTER, 195, "Get from GitHub...");
            }
        } else {
            p.label(21, TOP + 4, 445, "No matching plug-ins", t.ink);
        }
        if let Some(item) = self.busy {
            p.label(
                15,
                477,
                477,
                &format!("Preparing {}...", item.title),
                t.highlight,
            );
        }
    }
}

impl App {
    #[cfg(target_os = "macos")]
    pub(crate) fn sync_catalog(&mut self) {
        if self.setup.page == pages::CATALOG && self.setup.display.is_some() {
            self.refresh_catalog();
            self.setup.redraw();
        }
    }
    pub(super) fn refresh_catalog(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.setup.catalog.installed = self.plugins.installed_ids();
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.setup.catalog.installed = self
                .setup
                .manager
                .entries
                .iter()
                .map(|s| s.item.package.id.clone())
                .collect();
        }
    }
    pub(super) fn catalog_key(&mut self, key: Key<&str>, repeat: bool) {
        use NamedKey::*;
        let c = &mut self.setup.catalog;
        match key {
            Key::Named(ArrowUp) => c.step(-1),
            Key::Named(ArrowDown) => c.step(1),
            Key::Named(PageUp) => c.step(-(ROWS as isize)),
            Key::Named(PageDown) => c.step(ROWS as isize),
            Key::Named(Backspace) => {
                c.query.pop();
                c.edit("");
            }
            Key::Named(Space) => c.edit(" "),
            Key::Character(s) => c.edit(s),
            Key::Named(Enter) if !repeat => self.catalog_install(false),
            _ => {}
        }
    }
    pub(super) fn catalog_click(&mut self, x: usize, y: usize) {
        let c = &mut self.setup.catalog;
        if (15..492).contains(&x) && (38..62).contains(&y) {
            if x >= controls::clear_rect(SEARCH)[0] {
                c.query.clear();
                c.edit("");
            }
            c.caret.reset();
        } else if (14..492).contains(&x) && (TOP..TOP + LINE * ROWS).contains(&y) {
            let count = c.matches().len();
            let i = c.top(count) + (y - TOP) / LINE;
            if i < count {
                c.selected = i;
            }
        } else if (374..398).contains(&y) && (15..102).contains(&x) {
            c.step(if x < 61 { -1 } else { 1 });
        } else if (477..501).contains(&y)
            && (15..189).contains(&x)
            && c.folder.is_some()
            && c.busy.is_none()
            && c.matches()
                .get(c.selected)
                .is_some_and(|item| !c.installed(item))
        {
            if let Some(dir) = rfd::FileDialog::new()
                .set_title("Choose a plug-in ZIP folder")
                .pick_folder()
            {
                c.folder = Some(dir);
            }
        } else if (FOOTER..FOOTER_END).contains(&y) && matches!(x, 15..189 | 197..392) {
            self.catalog_install(x >= 197);
        }
    }
    fn catalog_install(&mut self, online: bool) {
        let c = &mut self.setup.catalog;
        if self.smoke || cfg!(feature = "benchmark") || c.busy.is_some() {
            return;
        }
        let Some(&item) = c.matches().get(c.selected) else {
            return;
        };
        if c.installed(item) {
            return;
        }
        if self.profile.is_none() {
            return profile::warn("A writable profile is required.");
        }
        let folder = if online {
            None
        } else if c.folder.is_some() {
            c.folder.clone()
        } else {
            let Some(dir) = rfd::FileDialog::new()
                .set_title(format!("Choose the folder containing {}", item.archive))
                .pick_folder()
            else {
                return;
            };
            c.folder = Some(dir.clone());
            Some(dir)
        };
        let proxy = self.proxy.clone();
        c.busy = Some(item);
        if let Err(e) = std::thread::Builder::new().spawn(move || {
            let result = item
                .prepare(folder)
                .map_err(|e| format!("Cannot prepare {}: {e}", item.archive));
            let _ = proxy.send_event(Message::Catalog(result));
        }) {
            self.catalog_ready(Err(e.to_string()));
        }
    }
    pub(crate) fn catalog_ready(&mut self, result: Result<Package, String>) {
        if !self.setup.catalog.accept_result() {
            self.setup.redraw();
            return;
        }
        match result {
            Ok(package) => {
                #[cfg(target_os = "macos")]
                self.install_plugin(&package.path);
                #[cfg(not(target_os = "macos"))]
                self.install_portable(&package.path);
                #[cfg(not(target_os = "macos"))]
                self.refresh_catalog();
            }
            Err(e) => profile::warn(e),
        }
        self.setup.redraw();
    }
}

#[test]
fn late_results_cannot_replace_installed_packages() {
    let item = &INDEX.items[0];
    let mut catalog = Catalog {
        busy: Some(item),
        ..Default::default()
    };
    catalog.dismiss();
    assert!(!catalog.accept_result());
    catalog.busy = Some(item);
    assert!(catalog.accept_result());
    assert!(!catalog.accept_result());
    catalog.busy = Some(item);
    catalog.installed.push(item.id.to_uppercase());
    assert!(!catalog.accept_result());
}

#[test]
fn offline_catalog() {
    let mut c = Catalog::default();
    let items = c.matches();
    assert_eq!(
        items.len(),
        if cfg!(target_os = "macos") {
            20
        } else if cfg!(all(windows, target_arch = "aarch64")) {
            0
        } else {
            2
        }
    );
    let mut ids = std::collections::HashSet::new();
    for i in &INDEX.items {
        assert!(ids.insert(&i.id));
        assert!(
            i.archive.ends_with(".zip")
                && i.archive
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        );
        assert_eq!(i.sha256.len(), 64);
        assert!(i.verify(b"wrong archive").is_err());
    }
    if items.is_empty() {
        return;
    }
    c.step(1000);
    assert_eq!(c.selected, items.len() - 1);
    c.edit("PAUSE");
    assert_eq!(c.selected, 0);
    assert_eq!(c.matches()[0].title, "Quick Volume");
    c.edit("unknown");
    c.step(-1);
    assert!(c.matches().is_empty());
}

#[test]
#[ignore = "Requires reviewed local release ZIPs in YARIXAMP_TEST_ZIPS"]
fn catalog_packages() {
    let folder = PathBuf::from(std::env::var_os("YARIXAMP_TEST_ZIPS").unwrap());
    let profile = tempfile::tempdir().unwrap();
    #[cfg(target_os = "macos")]
    let mut manager = crate::plugins::Manager::open(profile.path(), &State::default()).unwrap();
    for item in Catalog::default().matches() {
        let pkg = item
            .prepare(Some(folder.clone()))
            .unwrap_or_else(|e| panic!("{}: {e}", item.title));
        #[cfg(target_os = "macos")]
        {
            manager.check_catalog_install(&pkg.path);
            assert!(manager.installed_ids().contains(&item.id));
            manager.check_catalog_remove();
        }
        #[cfg(not(target_os = "macos"))]
        {
            let entry = yarixamp_plugin_host::Installed::install(
                &profile.path().join("test"),
                &pkg.path,
                &[],
            )
            .unwrap();
            assert_eq!(entry.package.id, item.id);
            entry.remove().unwrap();
            assert!(
                yarixamp_plugin_host::Installed::list(&profile.path().join("test"))
                    .unwrap()
                    .is_empty()
            );
        }
    }
}
