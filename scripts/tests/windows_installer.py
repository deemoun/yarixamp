"""Exercise the actual release installer only on a disposable GitHub runner."""
import ctypes
import faulthandler
import os
import sys
from pathlib import Path
import subprocess
import tempfile
from unittest.mock import patch
import uuid
import winreg

if os.getenv("INSTALLER_TEST_RUNNER") != "github-hosted" or os.getenv("GITHUB_ACTIONS") != "true":
    raise SystemExit("Installer checks require a GitHub-hosted runner")

version = os.environ["VERSION"]
build = Path.cwd() / "build"
standalone = build / f"YarixAmp-{version}-Windows-x86_64.exe"
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import package_windows
from package_windows import LEGACY, guid, package

setup = standalone.with_suffix(".msi")
if not standalone.with_suffix(".notices.txt").read_bytes().startswith(Path("LICENSE").read_bytes()):
    raise SystemExit("Missing portable MIT license")
folder = Path(os.environ["LOCALAPPDATA"]) / "Programs/YarixAmp"
exe = folder / "YarixAmp.exe"
profile = Path(os.environ["APPDATA"]) / "YarixAmp Desktop"
programs = ctypes.create_unicode_buffer(260)
if ctypes.windll.shell32.SHGetFolderPathW(None, 2, None, 0, programs):  # CSIDL_PROGRAMS
    raise SystemExit("Cannot locate the current user's Start menu")
shortcut = Path(programs.value) / "YarixAmp.lnk"
uninstall = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"
product = guid("Product-" + version)
faulthandler.dump_traceback_later(60, repeat=True)
print("Checking the clean runner profile and file associations")


def value(path, name=""):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path) as entry:
            return winreg.QueryValueEx(entry, name)[0]
    except FileNotFoundError:
        return None


def installed_version(code):
    # Query the per-user MSI registration directly, including on systems without an HKCU uninstall entry.
    buffer = ctypes.create_unicode_buffer(64)
    size = ctypes.c_uint(len(buffer))
    result = ctypes.windll.msi.MsiGetProductInfoExW(code, None, 2, "VersionString", buffer, ctypes.byref(size))
    if result == 1605:  # ERROR_UNKNOWN_PRODUCT
        return None
    if result:
        raise ctypes.WinError(result)
    return buffer.value


def registered(code):
    return installed_version(code) is not None or value(uninstall + "\\" + code, "DisplayVersion") is not None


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


def check_inno_migration(cwd, run):
    # Redirect both searches and the embedded helper to a unique, disposable registry tree.
    root = winreg.HKEY_CURRENT_USER
    fixture = rf"Software\YarixAmpTest-{uuid.uuid4()}"
    legacy = fixture + r"\Legacy"
    types = fixture + r"\FileAssociations"
    test_msi = Path(cwd) / "transition.msi"
    with patch.object(package_windows, "LEGACY", legacy), patch.object(package_windows, "CAPS", fixture):
        package(standalone, "0.0.2", test_msi)
    api = ctypes.WinDLL("msi.dll")
    session = ctypes.c_uint()
    previous_ui = api.MsiSetInternalUI(2, None)  # No UI on a hosted runner.
    try:
        with winreg.CreateKey(root, legacy) as k:
            winreg.SetValueEx(k, "DisplayName", 0, winreg.REG_SZ, "YarixAmp")
        run("/i", test_msi, expected=1603)
        if exe.exists() or value(legacy, "DisplayName") != "YarixAmp":
            raise SystemExit("Silent setup ignored a legacy install without DisplayVersion")
        with winreg.CreateKey(root, legacy) as k:
            winreg.SetValueEx(k, "DisplayVersion", 0, winreg.REG_SZ, "1.0.3")
        with winreg.CreateKey(root, types) as k:
            winreg.SetValueEx(k, ".mp3", 0, winreg.REG_SZ, "YarixAmp.Audio")
            winreg.SetValueEx(k, ".cue", 0, winreg.REG_SZ, "YarixAmp.Playlist")
        run("/i", test_msi, expected=1603)
        if exe.exists() or value(legacy, "DisplayVersion") != "1.0.3":
            raise SystemExit("Silent setup changed the previous installation")
        if api.MsiOpenPackageW(str(test_msi), ctypes.byref(session)):
            raise SystemExit("Could not open the transition MSI")
        if api.MsiDoActionW(session, "AppSearch"):
            raise SystemExit("MSI association search failed")
        for removed in (False, True):
            if removed:
                winreg.DeleteKey(root, types)
                winreg.DeleteKey(root, legacy)
            if api.MsiDoActionW(session, "CheckRemoval"):
                raise SystemExit("MSI removal check failed")
            if api.MsiEvaluateConditionW(session, "LegacyRemoved") != int(removed):
                raise SystemExit("Incorrect legacy removal state")
            if api.MsiEvaluateConditionW(session, 'LEGACY AND FMP3 = "YarixAmp.Audio" AND FCUE = "YarixAmp.Playlist" AND NOT FOGG') != 1:
                raise SystemExit("Migration lost or added file associations")
    finally:
        if session.value:
            api.MsiCloseHandle(session)
        api.MsiSetInternalUI(previous_ui, None)
        for path in (types, legacy, fixture):
            try:
                winreg.DeleteKey(root, path)
            except FileNotFoundError:
                pass


if value(LEGACY, "DisplayVersion") or registered(product) or any(p.exists() for p in (folder, shortcut, profile)):
    raise SystemExit("Refusing to touch an existing installation or profile")
check_associations()

with tempfile.TemporaryDirectory() as cwd:
    profile.mkdir()
    marker = profile / "installer-check.txt"
    marker.write_bytes(b"keep")
    try:
        selected = ("mp3", "opus", "midi", "mp4", "mkv", "avi", "webm", "m3u8")
        def run(action, path, *options, expected=0):
            log = Path(cwd) / "installer.log"
            result = subprocess.run(["msiexec.exe", action, path, "/qn", "/norestart", "/l*v", log, *options],
                                    cwd=cwd, timeout=90)
            if result.returncode != expected:
                print(log.read_text(encoding="utf-16" if log.read_bytes().startswith(b"\xff\xfe") else "mbcs",
                                    errors="replace")[-8000:])
                raise SystemExit(f"Unexpected MSI result {result.returncode}, expected {expected}")
            if marker.read_bytes() != b"keep":
                raise SystemExit("Installer modified the profile")

        def verify():
            installed = installed_version(product)
            display = value(uninstall + "\\" + product, "DisplayVersion")
            print(f"Per-user MSI version {installed!r}, HKCU DisplayVersion {display!r}, Start menu {shortcut}")
            if installed != version.split("-", 1)[0] or display not in (None, installed):
                raise SystemExit(f"Incorrect uninstall registration for {product}")
            if not shortcut.is_file():
                raise SystemExit(f"Missing Start menu entry at {shortcut}")
            for source, dest in [(standalone, exe), (Path("LICENSE"), folder / "LICENSE"),
                                 (build / "Rust-notices.txt", folder / "Rust-notices.txt"),
                                 (build / "YarixAmp.ico", folder / "YarixAmp.ico")]:
                if source.read_bytes() != dest.read_bytes():
                    raise SystemExit(f"Installed file differs from {source}")

        def choices(types):
            return ["F" + ext.upper() + "=1" for ext in types]

        print("Checking Inno migration, silent refusal and retained choices")
        check_inno_migration(cwd, run)
        print("Checking default opt-out, repair and uninstall")
        run("/i", setup)
        verify()
        check_associations()
        exe.unlink()
        run("/fa", setup)
        verify()
        run("/x", setup)
        check_associations()

        print("Checking migration from a disposable older MSI")
        old = Path(cwd) / "previous.msi"
        package(standalone, "0.0.1", old)
        run("/i", old, *choices(selected))
        check_associations(selected)
        path = capabilities + r"\FileAssociations"
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path, 0, winreg.KEY_SET_VALUE) as entry:
            winreg.DeleteValue(entry, ".m3u8")
            winreg.SetValueEx(entry, ".ogg", 0, winreg.REG_SZ, "YarixAmp.Audio")
        run("/i", setup)
        verify()
        check_associations((*selected[:-1], "ogg"))
        if registered(guid("Product-0.0.1")):
            raise SystemExit("Previous MSI still registered")
        run("/i", old, expected=1603)
        run("/x", setup)
        check_associations()

        print("Checking all formats and installed playback")
        run("/i", setup, *choices(by_format))
        check_associations(by_format)
        for name in ("sync-open.mkv", "sync-open.avi"):
            movie = Path.cwd() / "scripts/fixtures" / name
            subprocess.run([exe, "--smoke-test"], cwd=cwd, check=True, timeout=45,
                           env=dict(os.environ, YARIXAMP_TEST_MOVIE=str(movie)))
        run("/x", setup)
        if registered(product) or exe.exists() or shortcut.exists():
            raise SystemExit("Incomplete uninstall")
        check_associations()
    finally:
        marker.unlink(missing_ok=True)
        if profile.exists() and not any(profile.iterdir()):
            profile.rmdir()
