use super::*;
use std::{os::unix::fs::MetadataExt, process::Command};

pub(super) const CHOICES: [u16; 10] = [102, 131, 162, 163, 164, 178, 179, 180, 181, 182];
const TARGETS: [&str; 2] = ["WinampAudioFile.icns", "WinampPlaylist.icns"];
fn choice(resources: &Path, id: u16) -> PathBuf {
    resources.join(format!("DocumentIconChoices/winamp-icon-{id}.icns"))
}
pub(super) fn current(bundle: &Path) -> Result<[u16; 2]> {
    let dir = bundle.join("Contents/Resources");
    let mut ids = [0; 2];
    for (i, name) in TARGETS.iter().enumerate() {
        let bytes = fs::read(dir.join(name))?;
        for id in CHOICES {
            if fs::read(choice(&dir, id))? == bytes {
                ids[i] = id;
                break;
            }
        }
        if ids[i] == 0 {
            return Err("Unknown document icon".into());
        }
    }
    Ok(ids)
}
fn run(cmd: &mut Command) -> Result<()> {
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(format!(
            "{} failed: {}",
            cmd.get_program().to_string_lossy(),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(())
}
fn verify(bundle: &Path) -> Result<()> {
    for path in [
        bundle.to_owned(),
        bundle.join("Contents/Helpers/PluginHost"),
        bundle.join("Contents/Helpers/NetworkPluginHost"),
    ] {
        run(Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict"])
            .arg(path))?;
    }
    Ok(())
}
pub(super) fn editable(bundle: &Path) -> bool {
    Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=2"])
        .arg(bundle)
        .output()
        .is_ok_and(|o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stderr)
                    .lines()
                    .any(|line| line == "Signature=adhoc")
        })
}
unsafe extern "C" {
    fn renamex_np(old: *const c_char, new: *const c_char, flags: u32) -> i32;
}
// Stage a complete, verified bundle next to the original. Never partially update a running app.
pub(super) fn install(bundle: &Path, ids: [u16; 2]) -> Result<()> {
    if !ids.iter().all(|id| CHOICES.contains(id)) || !editable(bundle) || bundle.is_symlink() {
        return Err("Icon changes require a local ad-hoc build".into());
    }
    let original = fs::metadata(bundle)?;
    verify(bundle)?;
    let temp = tempfile::tempdir_in(bundle.parent().ok_or("No bundle parent")?)?;
    let copy = temp.path().join("YarixAmp.app");
    run(Command::new("/usr/bin/ditto").arg(bundle).arg(&copy))?;
    verify(&copy)?;
    let dir = copy.join("Contents/Resources");
    for (name, id) in TARGETS.into_iter().zip(ids) {
        let source = choice(&dir, id);
        profile::write(&dir.join(name), &fs::read(&source)?)?;
        fs::set_permissions(dir.join(name), fs::metadata(source)?.permissions())?;
    }
    run(Command::new("/usr/bin/codesign")
        .args([
            "--force",
            "--sign",
            "-",
            "--preserve-metadata=entitlements,requirements,flags,runtime",
        ])
        .arg(&copy))?;
    verify(&copy)?;
    if current(&copy)? != ids {
        return Err("Could not verify document icons".into());
    }
    let now = fs::symlink_metadata(bundle)?;
    if (original.dev(), original.ino()) != (now.dev(), now.ino()) {
        return Err("The application changed during installation".into());
    }
    verify(bundle)?;
    let old = CString::new(bundle.as_os_str().as_encoded_bytes())?;
    let new = CString::new(copy.as_os_str().as_encoded_bytes())?;
    const RENAME_SWAP: u32 = 2;
    if unsafe { renamex_np(old.as_ptr(), new.as_ptr(), RENAME_SWAP) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
pub(super) fn register(bundle: &Path) -> Result<()> {
    run(Command::new("/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister").arg("-f").arg(bundle))
}

#[test]
#[ignore = "Requires a disposable signed desktop bundle"]
fn signed_icons() -> Result<()> {
    let root = tempfile::tempdir()?;
    let copy = root.path().join("Test.app");
    run(Command::new("/usr/bin/ditto")
        .arg(
            std::env::var_os("YARIXAMP_TEST_APP")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/YarixAmp Desktop.app")
                }),
        )
        .arg(&copy))?;
    let original = current(&copy)?;
    install(&copy, [182, 179])?;
    verify(&copy)?;
    assert_eq!(current(&copy)?, [182, 179]);
    fs::write(copy.join("Contents/Resources/LICENSE"), "tampered")?;
    assert!(install(&copy, original).is_err());
    assert_eq!(current(&copy)?, [182, 179]);
    Ok(())
}
