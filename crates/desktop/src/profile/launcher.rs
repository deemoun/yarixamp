//! User-requested Linux desktop integration. Never register the temporary AppImage mount.
use super::{Path, PathBuf, Result, fs, write};

const ENTRY: &str = include_str!("../../../../assets/linux/yarixamp.desktop");
const ICON: &[u8] =
    include_bytes!("../../../../assets/macos/AppIcon.appiconset/icon_256x256@1x.png");
const MARKER: &str = "X-YarixAmp-Managed=true";

fn register(data: &Path, exe: &Path) -> Result<PathBuf> {
    let file = data.join("applications/yarixamp.desktop");
    let icon = data.join("icons/hicolor/256x256/apps/yarixamp.png");
    if !file.try_exists()? && icon.try_exists()? && fs::read(&icon)? != ICON {
        return Err("A different yarixamp.png is already installed.".into());
    }
    if file.try_exists()?
        && !fs::read_to_string(&file)?
            .lines()
            .any(|line| line == MARKER)
    {
        return Err("Another launcher already manages yarixamp.desktop.".into());
    }
    let path = exe.to_str().ok_or("The launcher requires a UTF-8 path.")?;
    if !exe.is_absolute() || path.contains(char::is_control) || path.contains('=') {
        return Err(
            "Choose an absolute application path without control characters or '='.".into(),
        );
    }
    // Desktop entries unescape string values before parsing quoted Exec arguments.
    let mut quoted = String::new();
    for c in path.chars() {
        match c {
            '\\' => quoted.push_str(r"\\"),
            '"' | '$' | '`' => quoted.push_str(r"\\"),
            '%' => quoted.push('%'),
            _ => {}
        }
        quoted.push(c);
    }
    let entry = ENTRY.replace("Exec=YarixAmp %F", &format!("Exec=\"{quoted}\" %F"));
    fs::create_dir_all(file.parent().unwrap())?;
    fs::create_dir_all(icon.parent().unwrap())?;
    write(&icon, ICON)?;
    write(&file, format!("{entry}{MARKER}\n").as_bytes())?;
    Ok(icon)
}

#[cfg(target_os = "linux")]
fn location() -> Result<(PathBuf, PathBuf, bool)> {
    use std::env;
    let binary = env::current_exe()?;
    let exe = super::appimage_exe(
        binary.clone(),
        env::var_os("APPDIR").map(PathBuf::from),
        env::var_os("APPIMAGE").map(PathBuf::from),
    );
    if exe == binary && env::var_os("APPDIR").is_some() {
        return Err("Launch the AppImage from its permanent location first.".into());
    }
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|p| p.join(".local/share")))
        .ok_or("Missing user data directory")?;
    let image = exe != binary;
    Ok((data, exe, image))
}

#[cfg(target_os = "linux")]
fn add_launcher(data: &Path, exe: &Path) -> Result<PathBuf> {
    let icon = register(data, exe)?;
    let _ = std::process::Command::new("update-desktop-database")
        .arg(data.join("applications"))
        .output();
    Ok(icon)
}

#[cfg(target_os = "linux")]
pub(crate) fn install() -> Result<()> {
    let (data, exe, image) = location()?;
    let extra = if image {
        " Also request a custom file icon with GIO."
    } else {
        ""
    };
    if !super::confirm(format!(
        "Add or update your YarixAmp launcher and icon for {}?{extra} This will not change your default player.",
        exe.display()
    )) {
        return Ok(());
    }
    let icon = add_launcher(&data, &exe)?;
    let message = if image
        && !url::Url::from_file_path(icon).is_ok_and(|url| {
            std::process::Command::new("gio")
                .arg("set")
                .arg(&exe)
                .arg("metadata::custom-icon")
                .arg(url.as_str())
                .status()
                .is_ok_and(|s| s.success())
        }) {
        "Launcher installed. The file manager did not accept a custom AppImage icon."
    } else {
        "Launcher installed. Reopen YarixAmp from the applications menu."
    };
    super::warn(message);
    Ok(())
}

#[cfg(all(test, unix))]
#[test]
fn launcher_paths_and_updates() -> Result<()> {
    let root = tempfile::tempdir()?;
    let data = root.path();
    let file = data.join("applications/yarixamp.desktop");
    let icon = register(data, Path::new("/Music Я/100%/YarixAmp.AppImage"))?;
    assert_eq!(fs::read(&icon)?, ICON);
    let entry = fs::read_to_string(&file)?;
    assert!(entry.contains(r#"Exec="/Music Я/100%%/YarixAmp.AppImage" %F"#));
    assert!(entry.contains("Icon=yarixamp\nStartupWMClass=yarixamp\n"));
    register(data, Path::new("/new/YarixAmp"))?;
    assert!(fs::read_to_string(&file)?.contains("/new/YarixAmp"));
    for bad in ["relative", "/x\nExec=bad", "/x=y"] {
        assert!(register(data, Path::new(bad)).is_err());
    }
    fs::write(&file, "External launcher")?;
    assert!(register(data, Path::new("/new/YarixAmp")).is_err());
    assert_eq!(fs::read_to_string(file)?, "External launcher");
    Ok(())
}

// A desktop can map several extensions to the same MIME type.
pub(crate) const LABELS: [[&str; 12]; 2] = [
    [
        "MP3",
        "MP2",
        "WAV",
        "FLAC",
        "Ogg / OGA / Opus",
        "M4A / MP4 audio",
        "AAC",
        "AIFF / AIF",
        "AU / SND",
        "MIDI / MID / KAR",
        "RMI",
        "Make YarixAmp the default",
    ],
    [
        "M3U",
        "M3U8 / HLS",
        "PLS",
        "XSPF",
        "CUE",
        "MP4 video",
        "MOV",
        "M4V",
        "MKV",
        "AVI",
        "WebM",
        "Make YarixAmp the default",
    ],
];

const TYPES: [[&str; 11]; 2] = [
    [
        "audio/mpeg",
        "audio/mp2 audio/x-mp2",
        "audio/x-wav audio/wav",
        "audio/flac audio/x-flac",
        "audio/ogg audio/x-vorbis+ogg audio/x-opus+ogg audio/opus",
        "audio/mp4 audio/x-m4a",
        "audio/aac",
        "audio/x-aiff",
        "audio/basic",
        "audio/midi audio/x-midi",
        "audio/x-riff-midi",
    ],
    [
        "audio/x-mpegurl audio/mpegurl",
        "application/vnd.apple.mpegurl",
        "audio/x-scpls",
        "application/xspf+xml",
        "application/x-cue",
        "video/mp4",
        "video/quicktime",
        "video/x-m4v",
        "video/x-matroska",
        "video/x-msvideo",
        "video/webm",
    ],
];

pub(crate) fn chosen(page: usize, checked: [bool; 11]) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut names = Vec::new();
    let mut types = Vec::new();
    for (i, on) in checked.into_iter().enumerate() {
        if on {
            names.push(LABELS[page][i]);
            types.extend(TYPES[page][i].split_ascii_whitespace());
        }
    }
    (names, types)
}

#[cfg(target_os = "linux")]
pub(crate) fn set_defaults(types: &[&str]) -> Result<()> {
    if types.is_empty() {
        return Err("Select at least one file type.".into());
    }
    let (data, exe, _) = location()?;
    add_launcher(&data, &exe)?;
    associate(Path::new("xdg-mime"), types)
}

fn associate(tool: &Path, types: &[&str]) -> Result<()> {
    use std::process::Command;
    let output = Command::new(tool)
        .args(["default", "yarixamp.desktop"])
        .args(types)
        .output()
        .map_err(|e| format!("Cannot run xdg-mime. Install xdg-utils. {e}"))?;
    let mut failed = Vec::new();
    for &mime in types {
        let check = Command::new(tool)
            .args(["query", "default", mime])
            .output()?;
        if !check.status.success() || check.stdout.trim_ascii() != b"yarixamp.desktop" {
            failed.push(mime)
        }
    }
    if !failed.is_empty() || !output.status.success() {
        return Err(format!(
            "Some defaults could not be confirmed. Check your desktop settings.\n{}\n{}",
            failed.join(", "),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(())
}

#[test]
fn choices_match_the_packaged_mime_types() {
    let mut all = Vec::new();
    for page in 0..2 {
        assert!(chosen(page, [false; 11]).1.is_empty());
        for i in 0..11 {
            let mut one = [false; 11];
            one[i] = true;
            let (names, types) = chosen(page, one);
            assert_eq!(names.len(), 1);
            assert!(!types.is_empty());
            all.extend(types);
        }
    }
    let mut declared: Vec<_> = ENTRY
        .lines()
        .find_map(|s| s.strip_prefix("MimeType="))
        .unwrap()
        .split_terminator(';')
        .collect();
    all.sort_unstable();
    declared.sort_unstable();
    assert_eq!(all, declared);
    assert!(ENTRY.contains("Exec=YarixAmp %F"));
}

#[test]
fn only_requested_defaults_are_set_and_verified() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir()?;
    let tool = tmp.path().join("xdg-mime");
    fs::write(
        &tool,
        r#"#!/bin/sh
case "$*" in
  "default yarixamp.desktop audio/mpeg audio/flac audio/x-flac") exit 0 ;;
  "query default audio/mpeg"|"query default audio/flac"|"query default audio/x-flac") echo yarixamp.desktop ;;
  "default yarixamp.desktop video/mp4") exit 0 ;;
  "query default video/mp4") echo other.desktop ;;
  *) exit 1 ;;
esac
"#,
    )?;
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o700))?;
    let mut audio = [false; 11];
    audio[0] = true;
    audio[3] = true;
    associate(&tool, &chosen(0, audio).1)?;
    let err = associate(&tool, &["video/mp4"]).unwrap_err().to_string();
    assert!(err.contains("video/mp4"));
    Ok(())
}
