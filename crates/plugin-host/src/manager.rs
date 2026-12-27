//! Only the manifest and the native tool enter the locked desktop profile.
use super::*;
use std::{collections::BTreeMap, fs, path::PathBuf};
use uuid::Uuid;

pub struct Installed {
    bundle: PathBuf,
    pub(super) manifest: Vec<u8>,
    pub package: Package,
    saved: BTreeMap<String, Value>,
    transient: BTreeMap<String, Value>,
}

impl Installed {
    pub fn list(root: &Path) -> io::Result<Vec<io::Result<Self>>> {
        if !root.try_exists()? {
            return Ok(vec![]);
        }
        plain(root, true)?;
        let mut entries = Vec::new();
        for item in fs::read_dir(root)? {
            let bundle = item?.path();
            if bundle.extension().is_some_and(|s| s == "yarixplugin")
                && bundle
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| Uuid::parse_str(s).is_ok())
            {
                entries.push(Self::load(bundle));
            }
        }
        Ok(entries)
    }

    fn load(bundle: PathBuf) -> io::Result<Self> {
        let (package, manifest, _) = inspect(&bundle)?;
        let path = bundle.join("settings.json");
        let mut saved: BTreeMap<String, Value> = if path.try_exists()? {
            plain(&path, false)?;
            serde_json::from_reader(File::open(path)?.take(1 << 20))?
        } else {
            BTreeMap::new()
        };
        saved.retain(|k, v| {
            package
                .general
                .as_ref()
                .unwrap()
                .settings
                .iter()
                .any(|s| s.key == *k && persistent(&s.kind) && s.accepts(v))
        });
        Ok(Self {
            bundle,
            package,
            manifest,
            saved,
            transient: Default::default(),
        })
    }

    pub fn install<'a>(
        root: &Path,
        source: &Path,
        entries: impl IntoIterator<Item = &'a Self>,
    ) -> io::Result<Self> {
        let (package, manifest, tool) = inspect(source)?;
        if entries
            .into_iter()
            .any(|e| e.package.id.eq_ignore_ascii_case(&package.id))
        {
            return Err(invalid(
                "Already installed. Remove the existing copy first.",
            ));
        }
        encode(hello(
            package
                .general
                .as_ref()
                .unwrap()
                .settings(&Default::default(), &Default::default()),
        ))?;
        fs::create_dir_all(root)?;
        plain(root, true)?;
        let dir = tempfile::tempdir_in(root)?;
        let dest = dir.path().join(
            tool.strip_prefix(source)
                .map_err(|_| invalid("Invalid tool path"))?,
        );
        fs::create_dir_all(dest.parent().unwrap())?;
        copy_tool(&tool, &dest)?;
        fs::write(dir.path().join("manifest.json"), &manifest)?;
        let bundle = root.join(format!("{}.yarixplugin", Uuid::new_v4()));
        fs::rename(dir.path(), &bundle)?;
        Ok(Self {
            bundle,
            package,
            manifest,
            saved: Default::default(),
            transient: Default::default(),
        })
    }

    pub fn remove(&self) -> io::Result<()> {
        plain(self.bundle.parent().unwrap(), true)?;
        plain(&self.bundle, true)?;
        fs::remove_dir_all(&self.bundle)
    }

    pub fn settings(&self) -> Value {
        self.package
            .general
            .as_ref()
            .unwrap()
            .settings(&self.saved, &self.transient)
    }

    pub fn clear_private(&mut self) {
        self.transient.clear();
    }

    pub fn set(&mut self, key: &str, value: Value) -> io::Result<()> {
        let field = self
            .package
            .general
            .as_ref()
            .unwrap()
            .settings
            .iter()
            .find(|s| s.key == key && s.accepts(&value))
            .ok_or_else(|| invalid("Invalid setting value"))?;
        let mut settings = self.settings();
        settings[key] = value.clone();
        encode(hello(settings))?;
        if !persistent(&field.kind) {
            self.transient.insert(key.into(), value);
            return Ok(());
        }
        let mut saved = self.saved.clone();
        saved.insert(key.into(), value);
        let data = serde_json::to_vec(&saved)?;
        plain(self.bundle.parent().unwrap(), true)?;
        plain(&self.bundle, true)?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.bundle)?;
        temp.write_all(&data)?;
        temp.persist(self.bundle.join("settings.json"))?;
        self.saved = saved;
        Ok(())
    }

    pub fn start(
        &self,
        permissions: Permissions,
        emit: impl Fn(io::Result<Value>) + Send + 'static,
    ) -> io::Result<Session> {
        plain(self.bundle.parent().unwrap(), true)?;
        Session::configured(&self.bundle, Some(self), permissions, emit)
    }
}

fn persistent(kind: &str) -> bool {
    matches!(kind, "text" | "checkbox" | "number" | "choice")
}
