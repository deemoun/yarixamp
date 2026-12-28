//! Only explicit Museum actions can start downloads. Restoration is local.
mod browser;
mod catalog;
use crate::{App, Message, profile};
use crate::{Canvas, download, skin};
use aws_lc_rs::digest::{SHA256, digest};
pub use browser::{Browser, Update};
pub(crate) use catalog::{installed, skin_name};
use std::path::PathBuf;
use std::{fs, io::Write, path::Path};

pub const FILE: &str = "Skins/Classic.wsz";
const MODERN: &str = "aeb178ce767a7783b4926453e89f6a2a";
pub(crate) const MODERN_FILE: &str =
    "Skins/Museum - Winamp Modern - aeb178ce767a7783b4926453e89f6a2a.wal";
const MODERN_HASH: [u8; 32] = [
    0xca, 0x6f, 0x36, 0x17, 0xc4, 0xfc, 0x4a, 0x64, 0x28, 0x32, 0x8d, 0x32, 0x3d, 0x6e, 0x66, 0x31,
    0x83, 0x2c, 0x5c, 0x28, 0x98, 0x1c, 0x9a, 0x3, 0x75, 0xbb, 0xe, 0x1a, 0x23, 0x92, 0xd8, 0xf1,
];
const CLASSIC: &str = "2f245e741b6bd4e1a122a28489f0c7b7";
const HASH: [u8; 32] = [
    0xcb, 0x2e, 0x53, 0x61, 0xa5, 0x20, 0x88, 0x78, 0x85, 0x5a, 0xe2, 0xc6, 0xc4, 0xa8, 0x42, 0xdf,
    0x6c, 0xb7, 0x15, 0x90, 0xb2, 0xc4, 0x40, 0x5f, 0xe8, 0x77, 0x62, 0x58, 0xc8, 0x2e, 0x59, 0xbb,
];
fn install(path: &Path, url: &str, hash: Option<&[u8]>) -> Result<(), Box<dyn std::error::Error>> {
    let wal = path.extension().is_some_and(|ext| ext == "wal");
    let bytes = download::bounded(
        url,
        if hash.is_some() && !wal {
            128 << 10
        } else {
            8 << 20
        },
    )?;
    if hash.is_some_and(|h| digest(&SHA256, &bytes).as_ref() != h) {
        return Err("The Skin Museum file does not match the verified skin.".into());
    }
    let decoded = if wal {
        skin::load_wal(&bytes)
    } else {
        skin::load_wsz(&bytes)
    };
    if !decoded.is_some_and(|s| Canvas::valid_main(&s)) {
        return Err("The download is not a usable skin.".into());
    }
    save(path, &bytes)
}
fn save(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    if dir.is_symlink() {
        return Err("Refusing to install through a symbolic link.".into());
    }
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.persist_noclobber(path)?;
    Ok(())
}

fn validate_removal(dir: &Path, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if dir.is_symlink()
        || path.parent() != Some(dir)
        || !catalog::download_name(path)
        || !fs::symlink_metadata(path)?.is_file()
    {
        return Err("Choose a downloaded skin in this profile.".into());
    }
    if path == dir.join("Classic.wsz")
        && (fs::metadata(path)?.len() > 128 << 10
            || digest(&SHA256, &fs::read(path)?).as_ref() != HASH)
    {
        return Err("Classic.wsz does not match the Museum download.".into());
    }
    Ok(())
}

fn remove_download(dir: &Path, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    validate_removal(dir, path)?;
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        unsafe extern "C" {
            fn desktop_trash_skin(path: *const std::ffi::c_char) -> bool;
        }
        let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
        if !unsafe { desktop_trash_skin(path.as_ptr()) } {
            return Err("Could not move the archive to Trash.".into());
        }
    }
    #[cfg(not(target_os = "macos"))]
    fs::remove_file(path)?;
    Ok(())
}

impl App {
    pub(super) fn classic(&mut self, download: bool) {
        let Some(profile) = &self.profile else {
            return profile::warn("Classic needs a writable profile.");
        };
        let path = profile.dir.join(FILE);
        if path.is_file() {
            return self.change_skin(Some(&path));
        }
        if !download {
            return profile::warn("To install Classic, choose Get Classic from the Skins menu.");
        }
        self.download_skin(path, CLASSIC, None);
    }

    pub(crate) fn modern(&mut self) {
        let Some(profile) = &self.profile else {
            return profile::warn("Winamp Modern needs a writable profile.");
        };
        let path = profile.dir.join(MODERN_FILE);
        if path.is_file() {
            return self.change_skin(Some(&path));
        }
        self.download_skin(path, MODERN, None);
    }

    fn download_skin(
        &mut self,
        path: PathBuf,
        id: &str,
        wal: Option<std::sync::Arc<std::sync::OnceLock<Vec<u8>>>>,
    ) {
        if self.apply_download.is_some() {
            return;
        }
        self.apply_download = Some(true);
        let (ext, hash) = match id {
            MODERN => ("wal", Some(MODERN_HASH.as_slice())),
            CLASSIC => ("wsz", Some(HASH.as_slice())),
            _ => ("wsz", None),
        };
        let url = format!("https://r2.webampskins.org/skins/{id}.{ext}");
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = if let Some(wal) = wal {
                match wal.get() {
                    Some(bytes) if hash.is_some_and(|h| digest(&SHA256, bytes).as_ref() != h) => {
                        Err("Skin checksum mismatch.".into())
                    }
                    Some(bytes) => save(&path, bytes),
                    None => Err("This WAL skin could not be previewed.".into()),
                }
            } else {
                install(&path, &url, hash)
            }
            .map(|()| path)
            .map_err(|e| e.to_string());
            let _ = proxy.send_event(Message::SkinDownload(result));
        });
    }

    pub(super) fn finish_skin_download(&mut self, result: Result<PathBuf, String>) {
        if self.apply_download.take() != Some(true) {
            self.refresh_museum();
            return;
        }
        match result {
            Ok(path) => self.change_skin(Some(&path)),
            Err(error) => {
                self.refresh_museum();
                profile::warn(format!("Could not install skin.\n{error}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::serve;

    #[test]
    fn removal_is_limited_to_profile_downloads() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Skins");
        fs::create_dir(&dir).unwrap();
        let name = format!("Museum - Blue - {}.wal", "a".repeat(32));
        let path = dir.join(&name);
        fs::write(&path, b"test").unwrap();
        fs::write(tmp.path().join(&name), b"outside").unwrap();
        assert!(validate_removal(&dir, &path).is_ok());
        assert!(validate_removal(&dir, &tmp.path().join(&name)).is_err());
        for name in [
            "Afterglow.wsz",
            "Local.wal",
            "Classic.wsz",
            "Museum - fake.wsz",
        ] {
            let local = dir.join(name);
            fs::write(&local, b"mine").unwrap();
            assert!(validate_removal(&dir, &local).is_err());
        }
        #[cfg(unix)]
        {
            let link = dir.join(format!("Museum - Shortcut - {}.wsz", "b".repeat(32)));
            std::os::unix::fs::symlink(&path, &link).unwrap();
            assert!(validate_removal(&dir, &link).is_err());
        }
        assert_eq!(fs::read(&path).unwrap(), b"test");
    }

    #[test]
    #[ignore = "requires YARIXAMP_TEST_MODERN pointing to the original Museum WAL"]
    fn verified_modern_install() {
        let bytes = fs::read(std::env::var_os("YARIXAMP_TEST_MODERN").unwrap()).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(MODERN_FILE);
        install(&path, &serve("200 OK", &bytes), Some(&MODERN_HASH)).unwrap();
        let loaded = skin::load(&path).unwrap();
        assert!(Canvas::valid_main(&loaded));
        assert_eq!(loaded.modern_themes.len(), 8);
        for key in [
            "player.button.next",
            "player.display.center",
            "drawer.eq.bg",
            "shade.pl.seek",
        ] {
            assert!(loaded.images.contains_key(key), "{key}");
        }
        remove_download(&tmp.path().join("Skins"), &path).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn only_install_verified_skin_once() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(FILE);
        let bytes = include_bytes!("../../../resources/Afterglow.wsz");
        let hash = digest(&SHA256, bytes);
        assert!(install(&path, &serve("200 OK", bytes), Some(&HASH)).is_err());
        assert!(
            install(
                &path,
                &serve("302 Found\r\nLocation: /other", bytes),
                Some(hash.as_ref())
            )
            .is_err()
        );
        assert!(!path.exists());
        install(&path, &serve("200 OK", bytes), Some(hash.as_ref())).unwrap();
        assert!(yarixamp_core::skin::load(&path).is_some());
        assert!(install(&path, &serve("200 OK", bytes), Some(hash.as_ref())).is_err());
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}
