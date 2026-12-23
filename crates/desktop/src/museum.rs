//! The only online skin action. Restoring a skin always goes through the local loader.
use crate::{App, Message, profile};
use aws_lc_rs::digest::{SHA256, digest};
use std::{fs, io::Write, path::Path};

pub const FILE: &str = "Skins/Classic.wsz";
const URL: &str = "https://r2.webampskins.org/skins/2f245e741b6bd4e1a122a28489f0c7b7.wsz";
const HASH: [u8; 32] = [
    0xcb, 0x2e, 0x53, 0x61, 0xa5, 0x20, 0x88, 0x78, 0x85, 0x5a, 0xe2, 0xc6, 0xc4, 0xa8, 0x42, 0xdf,
    0x6c, 0xb7, 0x15, 0x90, 0xb2, 0xc4, 0x40, 0x5f, 0xe8, 0x77, 0x62, 0x58, 0xc8, 0x2e, 0x59, 0xbb,
];
fn install(path: &Path, url: &str, hash: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = crate::download::download(url)?;
    if digest(&SHA256, &bytes).as_ref() != hash {
        return Err("The Skin Museum file does not match the verified Classic skin.".into());
    }
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&bytes)?;
    file.persist_noclobber(path)?;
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
        if self.apply_classic.replace(true).is_some() {
            return;
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = install(&path, URL, &HASH)
                .map(|()| path)
                .map_err(|e| e.to_string());
            let _ = proxy.send_event(Message::Classic(result));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::serve;

    #[test]
    fn only_install_verified_skin_once() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(FILE);
        let bytes = include_bytes!("../../../resources/Afterglow.wsz");
        let hash = digest(&SHA256, bytes);
        assert!(install(&path, &serve("200 OK", bytes), &HASH).is_err());
        assert!(
            install(
                &path,
                &serve("302 Found\r\nLocation: /other", bytes),
                hash.as_ref()
            )
            .is_err()
        );
        assert!(!path.exists());
        install(&path, &serve("200 OK", bytes), hash.as_ref()).unwrap();
        assert!(yarixamp_core::skin::load(&path).is_some());
        assert!(install(&path, &serve("200 OK", bytes), hash.as_ref()).is_err());
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}
