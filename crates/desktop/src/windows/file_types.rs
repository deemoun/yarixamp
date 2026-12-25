// Per-user Open with candidates only. Windows owns the user's default choice.
use std::{
    io,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS},
    System::Registry::*,
    UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify},
};

use crate::list::{AUDIO_EXTENSIONS, VIDEO_EXTENSIONS};
const PLAYLISTS: [&str; 5] = ["m3u", "m3u8", "pls", "xspf", "cue"];
pub(crate) const COUNT: usize = AUDIO_EXTENSIONS.len() + PLAYLISTS.len() + VIDEO_EXTENSIONS.len();
pub(crate) type Selection = [bool; COUNT];

pub(crate) fn formats() -> impl Iterator<Item = &'static str> {
    AUDIO_EXTENSIONS
        .into_iter()
        .chain(PLAYLISTS)
        .chain(VIDEO_EXTENSIONS)
}
const CAPS: &str = r"Software\YarixAmp\Capabilities";
const TYPES: &str = r"Software\YarixAmp\Capabilities\FileAssociations";
const APPLICATION: &str = r"Software\Classes\Applications\YarixAmp.exe";
const REGISTERED: &str = r"Software\RegisteredApplications";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn check(code: u32) -> io::Result<()> {
    match code {
        ERROR_SUCCESS => Ok(()),
        _ => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

fn missing(code: u32) -> bool {
    matches!(code, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND)
}

fn read(root: HKEY) -> io::Result<Selection> {
    let mut selected = Selection::default();
    let types = wide(TYPES);
    for (i, ext) in formats().enumerate() {
        let code = unsafe {
            RegGetValueW(
                root,
                types.as_ptr(),
                wide(&format!(".{ext}")).as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                null_mut(),
                &mut 0,
            )
        };
        if !missing(code) {
            check(code)?;
            selected[i] = true;
        }
    }
    Ok(selected)
}

pub(crate) fn load() -> io::Result<Selection> {
    read(HKEY_CURRENT_USER)
}

pub(crate) fn set_format(index: usize, enabled: bool) -> io::Result<()> {
    let mut selected = load()?;
    if selected[index] == enabled {
        return Ok(());
    }
    selected[index] = enabled;
    let result = register(HKEY_CURRENT_USER, &std::env::current_exe()?, selected);
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
    result
}

fn register(root: HKEY, exe: &Path, selected: Selection) -> io::Result<()> {
    let set = |key: &str, name: &str, value: &str| {
        let data = wide(value);
        check(unsafe {
            RegSetKeyValueW(
                root,
                wide(key).as_ptr(),
                wide(name).as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        })
    };
    let remove = |key: &str, name: Option<&str>| {
        let key = wide(key);
        let code = unsafe {
            match name {
                Some(name) => RegDeleteKeyValueW(root, key.as_ptr(), wide(name).as_ptr()),
                None => RegDeleteTreeW(root, key.as_ptr()),
            }
        };
        if missing(code) { Ok(()) } else { check(code) }
    };
    let icon = exe.with_extension("ico");
    let icon = if icon.is_file() { icon.as_path() } else { exe };
    let icon = format!("{},0", icon.display());
    let command = format!(r#""{}" "%1""#, exe.display());
    let enabled = selected.contains(&true);
    if enabled {
        set(CAPS, "ApplicationName", "YarixAmp")?;
        set(
            CAPS,
            "ApplicationDescription",
            "Play local audio, video and playlists with YarixAmp.",
        )?;
        set(CAPS, "ApplicationIcon", &icon)?;
        set(APPLICATION, "FriendlyAppName", "YarixAmp")?;
        set(&format!(r"{APPLICATION}\shell\open\command"), "", &command)?;
        set(REGISTERED, "YarixAmp", CAPS)?;
    }
    let (audio, lists) = selected.split_at(AUDIO_EXTENSIONS.len());
    let (lists, video) = lists.split_at(PLAYLISTS.len());
    for (kind, extensions, flags) in [
        ("Audio", AUDIO_EXTENSIONS.as_slice(), audio),
        ("Playlist", PLAYLISTS.as_slice(), lists),
        ("Video", VIDEO_EXTENSIONS.as_slice(), video),
    ] {
        let id = format!("YarixAmp.{kind}");
        let key = format!(r"Software\Classes\{id}");
        if flags.contains(&true) {
            set(&key, "", &format!("YarixAmp {kind}"))?;
            set(&format!(r"{key}\DefaultIcon"), "", &icon)?;
            set(&format!(r"{key}\shell\open\command"), "", &command)?;
        } else {
            remove(&key, None)?;
        }
        for (ext, &checked) in extensions.iter().zip(flags) {
            let ext = format!(".{ext}");
            let open_with = format!(r"Software\Classes\{ext}\OpenWithProgids");
            let supported = format!(r"{APPLICATION}\SupportedTypes");
            if checked {
                set(&open_with, &id, "")?;
                set(&supported, &ext, "")?;
                set(TYPES, &ext, &id)?;
            } else {
                remove(&open_with, Some(&id))?;
                remove(&supported, Some(&ext))?;
                remove(TYPES, Some(&ext))?;
            }
        }
    }
    if !enabled {
        remove(REGISTERED, Some("YarixAmp"))?;
        remove(CAPS, None)?;
        remove(APPLICATION, None)?;
    }
    Ok(())
}

#[test]
fn registration_round_trip() {
    let name = wide(&format!(r"Software\YarixAmpTest-{}", uuid::Uuid::new_v4()));
    let mut root = null_mut();
    check(unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            name.as_ptr(),
            0,
            null(),
            0,
            KEY_ALL_ACCESS,
            null(),
            &mut root,
            null_mut(),
        )
    })
    .unwrap();
    let exe = Path::new(r"C:\Music Player\YarixAmp.exe");
    let mut selected = Selection::default();
    for i in [0, 5, 6, 17, 18, 23, 25, 0, 5, 6, 17, 18, 23, 25] {
        selected[i] ^= true;
        register(root, exe, selected).unwrap();
        assert_eq!(read(root).unwrap(), selected);
    }
    unsafe {
        RegCloseKey(root);
        check(RegDeleteTreeW(HKEY_CURRENT_USER, name.as_ptr())).unwrap();
    }
}
