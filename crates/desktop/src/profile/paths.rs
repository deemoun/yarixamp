use std::{env, path::PathBuf};

pub(super) fn normal_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return Some(env::home_dir()?.join("Library/Application Support/YarixAmp Desktop"));
    #[cfg(windows)]
    return windows_dir(env::var_os("APPDATA").map(PathBuf::from));
    #[cfg(target_os = "linux")]
    return linux_dir(
        env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        env::home_dir(),
    );
}

#[cfg(any(windows, test))]
fn windows_dir(roaming: Option<PathBuf>) -> Option<PathBuf> {
    roaming
        .filter(|p| p.is_absolute())
        .map(|p| p.join("YarixAmp Desktop"))
}

#[cfg(any(target_os = "linux", test))]
fn linux_dir(config: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    let root = config
        .filter(|p| p.is_absolute())
        .or_else(|| home.filter(|p| p.is_absolute()).map(|p| p.join(".config")))?;
    Some(root.join("yarixamp-desktop"))
}

// The temporary AppImage mount is read-only. Only trust its paths for an executable inside it.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn appimage_exe(
    exe: PathBuf,
    mount: Option<PathBuf>,
    image: Option<PathBuf>,
) -> PathBuf {
    if let (Some(mount), Some(image)) = (mount, image)
        && mount.is_absolute()
        && mount.parent().is_some()
        && exe.starts_with(mount)
        && image.is_absolute()
        && image.file_name().is_some()
    {
        image
    } else {
        exe
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{Profile, Result, Settings, write};
    use std::fs;

    #[test]
    fn desktop_settings_locations() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let home = temp.path().join("Test User Я");
        let roaming = home.join("AppData/Roaming");
        let config = home.join("My config");
        let fallback = home.join(".config/yarixamp-desktop");
        for bad in [None, Some(PathBuf::new()), Some("relative".into())] {
            assert_eq!(windows_dir(bad.clone()), None);
            assert_eq!(linux_dir(bad.clone(), None), None);
            assert_eq!(linux_dir(bad, Some(home.clone())), Some(fallback.clone()));
        }
        for (dir, expected) in [
            (
                windows_dir(Some(roaming.clone())),
                roaming.join("YarixAmp Desktop"),
            ),
            (
                linux_dir(Some(config.clone()), Some(home.clone())),
                config.join("yarixamp-desktop"),
            ),
            (linux_dir(None, Some(home)), fallback),
        ] {
            let profile = Profile::lock(dir.unwrap(), false)?;
            assert_eq!(profile.dir, expected);
            assert_eq!(profile.base(), None);
            write(
                &profile.dir.join("settings.toml"),
                include_bytes!("../../tests/settings-v1.toml"),
            )?;
            drop(profile);
            let reopened = Profile::lock(expected.clone(), false)?;
            assert_eq!(
                Settings::read(&expected.join("settings.toml"), reopened.base())?.volume,
                0.25
            );
        }
        Ok(())
    }

    #[test]
    fn portable_appimage_uses_image_directory() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let mount = root.join("mount");
        let exe = mount.join("usr/bin/yarixamp-desktop");
        let image = root.join("YarixAmp Desktop.AppImage");
        for invalid in [
            PathBuf::new(),
            root.join("other"),
            root.ancestors().last().unwrap().to_owned(),
        ] {
            assert_eq!(
                appimage_exe(exe.clone(), Some(invalid), Some(image.clone())),
                exe
            );
        }
        assert_eq!(
            appimage_exe(exe.clone(), Some(mount.clone()), Some("relative".into())),
            exe
        );
        fs::write(root.join("YarixAmp.portable"), "")?;
        let path = appimage_exe(exe, Some(mount.clone()), Some(image.clone()));
        assert_eq!(path, image);
        let profile = Profile::open(&path, false)?;
        assert_eq!(profile.dir, root.join("YarixAmp Desktop Data"));
        assert!(!mount.exists());
        Ok(())
    }
}
