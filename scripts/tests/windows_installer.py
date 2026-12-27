"""Exercise the actual release installer only on a disposable GitHub runner."""
import faulthandler
import os
from pathlib import Path
import subprocess
import tempfile
import winreg

if os.getenv("INSTALLER_TEST_RUNNER") != "github-hosted" or os.getenv("GITHUB_ACTIONS") != "true":
    raise SystemExit("Installer checks require a GitHub-hosted runner")

version = os.environ["VERSION"]
build = Path.cwd() / "build"
standalone = build / f"YarixAmp-{version}-Windows-x86_64.exe"
setup = standalone.with_name(standalone.stem + "-Setup.exe")
folder = Path(os.environ["LOCALAPPDATA"]) / "Programs/YarixAmp"
exe = folder / "YarixAmp.exe"
profile = Path(os.environ["APPDATA"]) / "YarixAmp Desktop"
shortcut = profile.parent / "Microsoft/Windows/Start Menu/Programs/YarixAmp.lnk"
key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\com.deemoun.YarixAmp.desktop_is1"
silent = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]

faulthandler.dump_traceback_later(60, repeat=True)
print("Checking the clean runner profile and file associations")


def value(path, name=""):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path) as entry:
            return winreg.QueryValueEx(entry, name)[0]
    except FileNotFoundError:
        return None


extensions = {
    "YarixAmp.Audio": (".wav", ".mp3", ".flac", ".ogg", ".mp2", ".m4a", ".aac", ".aif", ".aiff",
                       ".opus", ".oga", ".au", ".snd", ".mid", ".midi", ".kar", ".rmi"),
    "YarixAmp.Video": (".mp4", ".mov", ".m4v", ".mkv", ".avi", ".webm"),
    "YarixAmp.Playlist": (".m3u", ".m3u8", ".pls", ".xspf", ".cue"),
}
capabilities = r"Software\YarixAmp\Capabilities"
registration = {
    (r"Software\RegisteredApplications", "YarixAmp"): capabilities,
    (capabilities, "ApplicationName"): "YarixAmp",
    (r"Software\Classes\Applications\YarixAmp.exe", "FriendlyAppName"): "YarixAmp",
}
by_format = {}
defaults = {}
for progid, types in extensions.items():
    for ext in types:
        by_format[ext[1:]] = {
            (rf"Software\Classes\{progid}\shell\open\command", ""): f'"{exe}" "%1"',
            (capabilities + r"\FileAssociations", ext): progid,
            (rf"Software\Classes\{ext}\OpenWithProgids", progid): "",
            (r"Software\Classes\Applications\YarixAmp.exe\SupportedTypes", ext): "",
        }
        choice = rf"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoice"
        defaults[(choice, "ProgId")] = value(choice, "ProgId")
        path = rf"Software\Classes\{ext}"
        defaults[(path, "")] = value(path)


def check_associations(selected=()):
    expected = registration.copy() if selected else {}
    for ext in selected:
        expected.update(by_format[ext])
    for location in set(registration).union(*by_format.values()):
        if value(*location) != expected.get(location):
            raise SystemExit(f"Unexpected file registration at {location}")
    for location, original in defaults.items():
        if value(*location) != original:
            raise SystemExit(f"Changed an existing default at {location}")


if value(key, "DisplayVersion") is not None or any(p.exists() for p in (folder, shortcut, profile)):
    raise SystemExit("Refusing to touch an existing installation or profile")
check_associations()

with tempfile.TemporaryDirectory() as cwd:
    profile.mkdir()
    marker = profile / "installer-check.txt"
    marker.write_bytes(b"keep")
    try:
        selected = ("mp3", "opus", "midi", "mp4", "mkv", "avi", "webm", "m3u8")
        for tasks, expected in [
            ([], ()),
            (["/TASKS=" + ",".join(selected)], selected),
            ([], ("mp3", "opus", "midi", "mp4", "mkv", "avi", "webm", "ogg")),  # Pick up a later change in the player.
            (["/TASKS=flac"], ("flac",)),
            (["/MERGETASKS=!flac"], ()),
            (["/TASKS=" + ",".join(by_format)], by_format),
        ]:
            print("Installing", tasks, "expecting", list(expected))
            subprocess.run([setup, *silent, *tasks], cwd=cwd, check=True, timeout=120)
            if value(key, "DisplayVersion") != version or not shortcut.is_file():
                raise SystemExit("Missing Start menu entry or incorrect uninstall registration")
            print("Checking associations and installed files")
            check_associations(expected)
            if expected == selected:
                # Leave SupportedTypes stale to check that upgrades read the same list as Settings.
                path = capabilities + r"\FileAssociations"
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path, 0, winreg.KEY_SET_VALUE) as entry:
                    winreg.DeleteValue(entry, ".m3u8")
                    winreg.SetValueEx(entry, ".ogg", 0, winreg.REG_SZ, "YarixAmp.Audio")
            for source, dest in [(standalone, exe), (Path("LICENSE"), folder / "LICENSE"),
                                 (build / "Rust-notices.txt", folder / "Rust-notices.txt"),
                                 (build / "YarixAmp.ico", folder / "YarixAmp.ico")]:
                if source.read_bytes() != dest.read_bytes():
                    raise SystemExit(f"Installed file differs from {source}")
            if not tasks:
                movie = Path.cwd() / "scripts/fixtures" / ("sync-open.mkv" if not expected else "sync-open.avi")
                print("Testing playback of", movie.name)
                subprocess.run([exe, "--smoke-test"], cwd=cwd, check=True, timeout=45,
                               env=dict(os.environ, YARIXAMP_TEST_MOVIE=str(movie)))
        print("Uninstalling and checking profile preservation")
        subprocess.run([folder / "unins000.exe", *silent], cwd=cwd, check=True, timeout=120)
        if value(key, "DisplayVersion") is not None or exe.exists() or shortcut.exists():
            raise SystemExit("Incomplete uninstall")
        check_associations()
        if marker.read_bytes() != b"keep":
            raise SystemExit("Installer modified the profile")
    finally:
        marker.unlink(missing_ok=True)
        if profile.exists() and not any(profile.iterdir()):
            profile.rmdir()
