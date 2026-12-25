use super::*;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

pub(super) const FFMPEG: &str = "com.yarixamp.plugin.ffmpeg";

pub(super) struct Package {
    pub id: String,
    pub title: String,
    pub version: String,
    pub pages: bool,
    pub kind: String,
    pub renderer: Option<String>,
    pub extensions: Vec<String>,
    pub songs: Vec<String>,
    pub general: Option<General>,
    pub reason: String,
}

fn executable(bundle: &Path, name: &str) -> Result<()> {
    if matches!(name, "" | "." | "..") || name.contains(['/', '\0']) {
        return Err("Invalid tool name".into());
    }
    let file = bundle.join("Contents/MacOS").join(name);
    if !file.is_file() || file.metadata()?.permissions().mode() & 0o111 == 0 {
        return Err(format!("Missing executable {name}. Install a complete package.").into());
    }
    Ok(())
}

pub(super) fn read(bundle: &Path) -> Result<Package> {
    let mut data = vec![];
    fs::File::open(bundle.join("Contents/Info.plist"))?
        .take(1048577)
        .read_to_end(&mut data)?;
    if data.len() > 1048576 {
        return Err("Manifest exceeds 1 MiB".into());
    }
    let bytes = unsafe { owned(desktop_plugin_info(data.as_ptr(), data.len())) }
        .ok_or("Invalid Info.plist")?;
    let info: Value = serde_json::from_slice(&bytes)?;
    let string = |key: &str| info[key].as_str().filter(|v| !v.trim().is_empty());
    let id = string("CFBundleIdentifier")
        .or_else(|| bundle.file_stem()?.to_str())
        .ok_or("Missing identifier")?
        .to_owned();
    let title = string("MacAmpPluginTitle")
        .or_else(|| string("CFBundleName"))
        .unwrap_or(&id)
        .to_string();
    let version = string("CFBundleShortVersionString")
        .unwrap_or_default()
        .to_string();
    let kind = string("MacAmpPluginKind")
        .ok_or("Missing plug-in kind")?
        .to_string();
    let mut reason = String::new();
    let renderer = string("MacAmpPluginRenderer").map(String::from);
    let mut extensions = vec![];
    if kind == "converter" {
        if info.get("MacAmpPluginNetwork").is_some_and(|v| v != false) {
            return Err("Converters must be offline".into());
        }
        if let Some(v) = info.get("MacAmpPluginAudioExtensions") {
            for ext in v.as_array().ok_or("Expected audio extensions")? {
                let ext = ext
                    .as_str()
                    .filter(|e| {
                        !e.is_empty()
                            && e.len() <= 16
                            && e.bytes().all(|b| b.is_ascii_alphanumeric())
                    })
                    .ok_or("Invalid audio extension")?;
                extensions.push(ext.to_ascii_lowercase());
            }
        }
    }
    let mut songs = Vec::new();
    if let Some(v) = info.get("MacAmpPluginTrackExtensions") {
        for value in v.as_array().ok_or("Expected multi-song extensions")? {
            let ext = value
                .as_str()
                .ok_or("Invalid multi-song extension")?
                .to_ascii_lowercase();
            if renderer.is_none() || !extensions.contains(&ext) {
                return Err("Multi-song extensions require a matching audio renderer".into());
            }
            songs.push(ext);
        }
    }
    let general = match kind.as_str() {
        "general" | "dsp" => {
            let mut g = yarixamp_core::plugins::parse(&bytes)
                .ok_or("Invalid plug-in API, tool, permissions or settings")?;
            // Older Remote bundles label the generated access code as plain text.
            if id == "com.yarixamp.plugin.remote"
                && let Some(field) = g
                    .settings
                    .iter_mut()
                    .find(|s| s.key == "code" && s.kind == "text")
            {
                field.kind = "secret".into();
                field.default = json!("");
            }
            executable(bundle, &g.tool)?;
            if g.api != 1 {
                reason = format!("Requires API {}. Install an API 1 version.", g.api)
            } else if kind != "dsp" && g.requires.iter().any(|s| s == "audio.process") {
                reason = "Only DSP packages can process sound.".into()
            } else {
                let supports = supported(&kind);
                let missing = g
                    .requires
                    .iter()
                    .map(String::as_str)
                    .filter(|r| !supports.contains(r))
                    .collect::<Vec<_>>();
                if !missing.is_empty() {
                    reason = format!("Unsupported capabilities: {}", missing.join(", "))
                }
            }
            Some(g)
        }
        "converter" if id == FFMPEG && info.get("MacAmpPluginRenderer").is_none() => {
            if info
                .get("YarixAmpOpenCodecs")
                .is_none_or(|flag| flag != true)
            {
                return Err("Install the open-codec FFmpeg plug-in 1.5 or later".into());
            }
            executable(bundle, "ffmpeg")?;
            executable(bundle, "ffprobe")?;
            None
        }
        "converter" if renderer.is_some() && id != FFMPEG && !extensions.is_empty() => {
            executable(bundle, renderer.as_deref().unwrap())?;
            None
        }
        "avs-presets" | "milkdrop-presets" => {
            let ext = if kind == "avs-presets" { "avs" } else { "milk" };
            let mut paths = vec![];
            crate::studio::catalog(&bundle.join("Contents/Resources"), ext, 8, &mut paths)?;
            if paths.is_empty() {
                return Err("No matching presets".into());
            }
            for path in paths {
                crate::studio::validate_preset(ext, &fs::read(path)?)?;
            }
            None
        }
        "converter" | "visualization" => {
            reason = "This plug-in type is unavailable.".into();
            None
        }
        _ => return Err("Unsupported plug-in kind".into()),
    };
    Ok(Package {
        pages: info["MacAmpPluginPlaylistPages"] == true,
        id,
        title,
        version,
        kind,
        renderer,
        extensions,
        songs,
        general,
        reason,
    })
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
    tree(src, dest, 0, &mut 4096, &mut (512 * 1024 * 1024))
}
