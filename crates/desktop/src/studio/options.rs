use super::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, ffi::CStr};
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Options {
    pub avs_seconds: u32,
    pub milk_seconds: u32,
    pub avs_shuffle: bool,
    pub milk_shuffle: bool,
    pub avs_auto: bool,
    pub milk_auto: bool,
    pub goom_auto: bool,
    pub dissolve: bool,
    pub retina: bool,
    pub cinema: bool,
    pub cube: bool,
    pub dock: bool,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub distance: u32,
    last: [String; 3],
    favorites: BTreeSet<String>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            avs_seconds: 10,
            milk_seconds: 30,
            avs_shuffle: true,
            milk_shuffle: true,
            avs_auto: true,
            milk_auto: true,
            goom_auto: true,
            dissolve: true,
            retina: false,
            cinema: false,
            cube: false,
            dock: false,
            width: 640,
            height: 480,
            fps: 30,
            distance: 5,
            last: Default::default(),
            favorites: Default::default(),
        }
    }
}
impl Options {
    pub(super) fn read(dir: &Path) -> Result<Self> {
        let path = dir.join("studio.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        if path.metadata()?.len() > 4 * 1024 * 1024 {
            return Err("Studio settings too large".into());
        }
        let o: Self = serde_json::from_slice(&fs::read(path)?)?;
        o.validate()?;
        Ok(o)
    }
    fn validate(&self) -> Result<()> {
        if !(1..=3600).contains(&self.avs_seconds)
            || !(1..=3600).contains(&self.milk_seconds)
            || !(240..=800).contains(&self.width)
            || !(160..=600).contains(&self.height)
            || !(3..=100).contains(&self.distance)
            || self.fps != 0 && !(5..=30).contains(&self.fps)
        {
            return Err("Visualizer setting outside the indicated range".into());
        }
        Ok(())
    }
    pub(super) fn save(&self, dir: &Path) -> Result<()> {
        self.validate()?;
        let data = serde_json::to_vec(self)?;
        if data.len() > 4 * 1024 * 1024 {
            return Err("Studio settings too large".into());
        }
        profile::write(&dir.join("studio.json"), &data)
    }
    pub(super) fn panel(&self) -> Result<Option<Self>> {
        let json = CString::new(serde_json::to_string(self)?)?;
        let p = unsafe { studio_preferences(json.as_ptr()) };
        if p.is_null() {
            return Ok(None);
        }
        let value = serde_json::from_slice::<Self>(unsafe { CStr::from_ptr(p) }.to_bytes());
        unsafe { desktop_types_free(p) }
        let o = value?;
        o.validate()?;
        Ok(Some(o))
    }
    pub(super) fn goom_size(&self) -> (u32, u32) {
        if self.cube {
            (256, 256)
        } else {
            (self.width, self.height)
        }
    }
}
impl Studio {
    fn slot(&self) -> usize {
        match self.engine {
            Engine::Avs { .. } => 0,
            Engine::Milk { .. } => 1,
            Engine::Goom { .. } => 2,
        }
    }
    pub(super) fn rotation(&self) -> bool {
        match self.slot() {
            0 => self.options.avs_auto,
            1 => self.options.milk_auto,
            _ => self.options.goom_auto,
        }
    }
    pub(super) fn key_name(&self, index: usize) -> String {
        self.presets
            .get(index)
            .map(|p| {
                p.strip_prefix(&self.dir)
                    .map(|r| r.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| {
                        format!("Bundled/{}", p.file_name().unwrap().to_string_lossy())
                    })
            })
            .unwrap_or_else(|| format!("Effect {}", index + 1))
    }
    pub(super) fn remember(&mut self) {
        self.options.last[self.slot()] = self.key_name(self.index);
    }
    pub(super) fn initial(&self) -> usize {
        let last = &self.options.last[self.slot()];
        (0..self.count())
            .find(|&i| self.key_name(i) == *last)
            .unwrap_or(0)
    }
    pub(super) fn count(&self) -> usize {
        if self.slot() == 2 {
            8
        } else {
            self.presets.len().max(1)
        }
    }
    pub(super) fn configure(&mut self, o: Options) -> Result<()> {
        o.validate()?;
        if matches!(self.engine, Engine::Goom { .. })
            && (self.options.goom_size(), self.options.cinema) != (o.goom_size(), o.cinema)
        {
            let (w, h) = o.goom_size();
            if !unsafe {
                symbol!(
                    self._lib,
                    macamp_goom_resize,
                    unsafe extern "C" fn(u32, u32, bool) -> bool
                )(w, h, o.cinema)
            } {
                return Err("GOOM resize failed".into());
            }
        }
        if self.slot() == 1 && o.retina != self.options.retina {
            unsafe { studio_retina(o.retina) }
        }
        self.options = o;
        self.auto = self.rotation();
        self.elapsed = Duration::ZERO;
        unsafe { studio_auto(self.auto) }
        self.options.save(&self.dir)
    }
    pub(super) fn action(&mut self, name: &str) -> Result<()> {
        let mut o = self.options.clone();
        match name {
            "studio-zoom:1" | "studio-zoom:2" | "studio-zoom:4" if self.slot() == 2 => {
                let factor = name[12..].parse::<usize>()?;
                let (w, h) = o.goom_size();
                unsafe { studio_zoom(w as usize * factor, h as usize * factor) }
                return Ok(());
            }
            "studio-import" if self.slot() != 2 => {
                let ext = if self.slot() == 0 { "avs" } else { "milk" };
                if let Some(paths) = rfd::FileDialog::new()
                    .add_filter("Local presets", &[ext])
                    .pick_files()
                {
                    self.import(paths)?
                }
                return Ok(());
            }
            "studio-dock" => o.dock = !o.dock,
            "studio-settings" => {
                if let Some(new) = o.panel()? {
                    o = new
                } else {
                    return Ok(());
                }
            }
            "studio-auto" => match self.slot() {
                0 => o.avs_auto = !o.avs_auto,
                1 => o.milk_auto = !o.milk_auto,
                _ => o.goom_auto = !o.goom_auto,
            },
            "studio-cube" if self.slot() == 2 => o.cube = !o.cube,
            "studio-in" if self.slot() == 2 => o.distance = o.distance.saturating_sub(1).max(3),
            "studio-out" if self.slot() == 2 => o.distance = (o.distance + 1).min(100),
            "studio-folder" if self.slot() != 2 => {
                let root = self
                    .dir
                    .join(if self.slot() == 0 { "AVS" } else { "MilkDrop" });
                unsafe {
                    studio_folder(CString::new(root.as_os_str().as_encoded_bytes())?.as_ptr())
                }
                return Ok(());
            }
            "studio-favorite" => {
                let key = self.key_name(self.index);
                if !o.favorites.remove(&key) {
                    o.favorites.insert(key);
                }
            }
            "studio-pick" => {
                let mut rows: Vec<_> = (0..self.count())
                    .map(|i| {
                        let name = self.key_name(i);
                        let favorite = o.favorites.contains(&name);
                        (
                            if favorite {
                                format!("★ {name}")
                            } else {
                                name
                            },
                            i,
                        )
                    })
                    .collect();
                rows.sort_by_key(|(name, _)| !name.starts_with('★'));
                let names: Vec<_> = rows.iter().map(|(name, _)| name).collect();
                let choice =
                    unsafe { studio_pick(CString::new(serde_json::to_string(&names)?)?.as_ptr()) };
                if choice == -1 {
                    return Ok(());
                }
                let (_, i) = rows.get(choice as usize).ok_or("Preset not found")?;
                return self.select(*i as isize - self.index as isize);
            }
            _ => return Ok(()),
        }
        self.configure(o)
    }
}

#[test]
fn preferences_roundtrip() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut o = Options {
        cube: true,
        width: 777,
        ..Default::default()
    };
    o.save(root.path())?;
    assert_eq!(Options::read(root.path())?.goom_size(), (256, 256));
    o.fps = 1;
    assert!(o.save(root.path()).is_err());
    assert_eq!(Options::read(root.path())?.width, 777);
    Ok(())
}

impl Studio {
    pub(super) fn import(&mut self, paths: Vec<PathBuf>) -> Result<()> {
        use std::io::{Read, Write};
        let (ext, root) = if self.slot() == 0 {
            ("avs", "AVS")
        } else {
            ("milk", "MilkDrop")
        };
        let dir = self.dir.join(root);
        for path in paths {
            if !path.symlink_metadata()?.is_file()
                || !path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case(ext))
            {
                return Err("Unexpected preset file type".into());
            }
            let mut data = vec![];
            fs::File::open(&path)?
                .take(4194305)
                .read_to_end(&mut data)?;
            super::validate_preset(ext, &data)?;
            let dest = dir.join(path.file_name().ok_or("Missing filename")?);
            let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
            tmp.write_all(&data)?;
            tmp.persist_noclobber(&dest)?;
            self.presets.push(dest);
        }
        Ok(())
    }
}
