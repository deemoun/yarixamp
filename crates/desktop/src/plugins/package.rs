use super::*;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

pub(crate) fn native(bundle: &Path) -> bool {
    bundle
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("yarixplugin"))
}

pub(crate) fn tools(bundle: &Path) -> PathBuf {
    if !native(bundle) {
        return bundle.join("Contents/MacOS");
    }
    bundle.join(if cfg!(target_arch = "aarch64") {
        "bin/macos-arm64"
    } else {
        "bin/macos-x64"
    })
}

pub(super) fn resources(bundle: &Path) -> PathBuf {
    bundle.join(if native(bundle) {
        "resources"
    } else {
        "Contents/Resources"
    })
}

pub(super) fn stage(bundle: &Path, root: &Path) -> Result<PathBuf> {
    let dest = root.join(if native(bundle) {
        "Plugin.yarixplugin"
    } else {
        "Plugin.macampplugin"
    });
    copy(bundle, &dest)?;
    Ok(tools(&dest))
}

pub(crate) fn executable(bundle: &Path, name: &str) -> Result<()> {
    if matches!(name, "" | "." | "..") || name.contains(['/', '\0']) {
        return Err("Invalid tool name".into());
    }
    let file = tools(bundle).join(name);
    if !file.is_file() || file.metadata()?.permissions().mode() & 0o111 == 0 {
        return Err(
            format!("Missing executable {name} for this Mac. Install a complete package.").into(),
        );
    }
    Ok(())
}

fn manifest(bundle: &Path) -> Result<Value> {
    let path = bundle.join(if native(bundle) {
        "manifest.json"
    } else {
        "Contents/Info.plist"
    });
    let mut data = vec![];
    fs::File::open(path)?.take(1048577).read_to_end(&mut data)?;
    if data.len() > 1048576 {
        return Err("Manifest exceeds 1 MiB".into());
    }
    if native(bundle) {
        return Ok(yarixamp_core::plugins::package_manifest(&data)?);
    }
    let bytes = unsafe { owned(desktop_plugin_info(data.as_ptr(), data.len())) }
        .ok_or("Invalid Info.plist")?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub(crate) fn converter(bundle: &Path, audio: bool, ext: &str) -> Option<bool> {
    let info = manifest(bundle).ok()?;
    yarixamp_core::plugins::package::converter(&info, native(bundle), audio, ext)
}

pub(super) fn read(bundle: &Path) -> Result<Package> {
    let p = Package::parse(
        &manifest(bundle)?,
        bundle.file_stem().and_then(|s| s.to_str()),
    )?;
    if let Some(g) = &p.general {
        executable(bundle, &g.tool)?;
    } else if p.reason.is_empty() {
        match p.kind.as_str() {
            "converter" => {
                if let Some(renderer) = &p.renderer {
                    executable(bundle, renderer)?;
                } else {
                    executable(bundle, "ffmpeg")?;
                    executable(bundle, "ffprobe")?;
                }
            }
            "avs-presets" | "milkdrop-presets" => {
                let ext = if p.kind == "avs-presets" {
                    "avs"
                } else {
                    "milk"
                };
                let mut paths = vec![];
                crate::studio::catalog(&resources(bundle), ext, 8, &mut paths)?;
                if paths.is_empty() {
                    return Err("No matching presets".into());
                }
                for path in paths {
                    crate::studio::validate_preset(ext, &fs::read(path)?)?;
                }
            }
            _ => (),
        }
    }
    Ok(p)
}

// Only copy plain private files. Never follow links into the source or the profile.
pub(super) fn copy(src: &Path, dest: &Path) -> Result<()> {
    fn tree(
        src: &Path,
        dest: &Path,
        depth: u8,
        entries: &mut usize,
        remaining: &mut u64,
    ) -> Result<()> {
        if depth > 16 || *entries == 0 {
            return Err("Package exceeds folder or file limit".into());
        }
        *entries -= 1;
        let meta = src.symlink_metadata()?;
        if meta.is_dir() {
            fs::create_dir(dest)?;
            for entry in fs::read_dir(src)? {
                let entry = entry?;
                tree(
                    &entry.path(),
                    &dest.join(entry.file_name()),
                    depth + 1,
                    entries,
                    remaining,
                )?;
            }
        } else if meta.is_file() && meta.nlink() == 1 && meta.len() <= *remaining {
            let file = fs::OpenOptions::new()
                .read(true)
                .custom_flags(0x100) // O_NOFOLLOW on macOS
                .open(src)?;
            let mut out = fs::File::create_new(dest)?;
            let copied = std::io::copy(&mut file.take(meta.len() + 1), &mut out)?;
            if copied != meta.len() {
                return Err("Package changed during installation".into());
            }
            *remaining -= copied;
            out.set_permissions(fs::Permissions::from_mode(if meta.mode() & 0o111 != 0 {
                0o700
            } else {
                0o600
            }))?;
        } else {
            return Err("Package contains links, special files or exceeds 512 MiB".into());
        }
        Ok(())
    }
    use std::os::unix::fs::OpenOptionsExt;
    // Classify only the private copy. The MilkDrop catalog alone has 9,795 presets.
    const PRESET_LIMIT: usize = 16_384;
    let mut left = PRESET_LIMIT;
    tree(src, dest, 0, &mut left, &mut (512 * 1024 * 1024))?;
    if PRESET_LIMIT - left > 4096
        && !matches!(
            manifest(dest)?["MacAmpPluginKind"].as_str(),
            Some("milkdrop-presets" | "avs-presets")
        )
    {
        return Err("Package exceeds folder or file limit".into());
    }
    Ok(())
}
