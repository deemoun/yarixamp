"""Build the per-user installer from the smoke-tested Windows x64 executable."""
from collections import defaultdict
import os
from pathlib import Path
import struct
import subprocess
import uuid


ROOT = Path(__file__).resolve().parents[1]


def icon_bytes():
    # ICO can contain the original PNGs without resampling or re-encoding.
    icons = ROOT / "assets/macos/AppIcon.appiconset"
    sizes = (16, 32, 64, 128, 256)
    directory = bytearray(struct.pack("<HHH", 0, 1, len(sizes)))
    images = bytearray()
    offset = 6 + 16 * len(sizes)
    for size in sizes:
        name = "icon_32x32@2x.png" if size == 64 else f"icon_{size}x{size}@1x.png"
        data = (icons / name).read_bytes()
        side = size % 256
        directory.extend(struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(data), offset))
        images.extend(data)
        offset += len(data)
    return directory + images


# Stable identity across all per-user x64 MSI releases.
UPGRADE = "{77A75E1B-7E36-481D-B446-8F6126A8DE45}"
LEGACY = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\com.deemoun.YarixAmp.desktop_is1"
CAPS = r"Software\YarixAmp\Capabilities"
APP = r"Software\Classes\Applications\YarixAmp.exe"
FORMATS = {
    "Audio": "mp3 wav flac ogg mp2 m4a aac aif aiff opus oga au snd mid midi kar rmi".split(),
    "Playlist": "m3u m3u8 pls xspf cue".split(),
    "Video": "mp4 mov m4v mkv avi webm".split(),
}


def guid(name):
    return "{" + str(uuid.uuid5(uuid.UUID(UPGRADE), name)).upper() + "}"


def tables(version):
    major, minor, patch = map(int, version.split("-", 1)[0].split("."))
    if major > 255 or minor > 255 or patch > 65535:
        raise ValueError("MSI version exceeds 255.255.65535")
    numeric = f"{major}.{minor}.{patch}"
    t = defaultdict(list)
    t["Directory"] = [
        ("TARGETDIR", None, "SourceDir"), ("LocalAppDataFolder", "TARGETDIR", "."),
        ("Programs", "LocalAppDataFolder", "Programs"), ("PlayerDir", "Programs", "YarixAmp"),
        ("ProgramMenuFolder", "TARGETDIR", "."), ("DesktopFolder", "TARGETDIR", "."),
    ]
    t["Feature"] = [("Player", None, "YarixAmp", None, 1, 1, None, 0)]
    t["Upgrade"] = [(UPGRADE, None, numeric, None, 512, None, "OLDER"),
                    (UPGRADE, numeric, None, None, 2, None, "NEWER")]
    t["LaunchCondition"] = [
        ("Installed OR NOT NEWER", "A newer version of YarixAmp is installed."),
        ("Installed OR LegacyRemoved",
         "Close YarixAmp and run the MSI interactively to migrate the previous EXE installation."),
        ("NOT ALLUSERS", "Install YarixAmp for the current user only."),
    ]

    def search(prop, key, name):
        t["AppSearch"].append((prop, prop))
        t["RegLocator"].append((prop, 1, key, name, 18))  # HKCU, 64-bit raw value

    def component(name, key, condition=None):
        # Registry key path, 64-bit, reevaluate conditional components on repair.
        t["Component"].append((name, guid(name), "PlayerDir", 260 | (64 if condition else 0), condition, key))
        t["FeatureComponents"].append(("Player", name))

    def reg(owner, key, name, data):
        row = "R" + str(len(t["Registry"]))
        t["Registry"].append((row, 1, key, name, data, owner))
        return row

    # DisplayVersion is optional. Only the live uninstall key check can confirm removal.
    search("LEGACY", LEGACY, "DisplayVersion")
    install = r"Software\YarixAmp\Installer"
    component("Main", reg("Main", install, "Version", version))
    search("DESKTOPLINK", install, "Desktop")
    component("Desktop", reg("Desktop", install, "Desktop", "1"), "DESKTOPLINK")
    for owner, folder in [("Main", "ProgramMenuFolder"), ("Desktop", "DesktopFolder")]:
        t["Shortcut"].append((owner, folder, "YarixAmp", owner, "[#PlayerExe]", None,
                              "YarixAmp", None, "YarixAmp.ico", 0, 1, "PlayerDir"))
    t["RemoveFile"] = [("EmptyFolder", "Main", None, "PlayerDir", 2)]

    # AppSearch snapshots format choices before Inno removes its registry entries.
    controls = []
    def control(name, kind, x, y, width, text, prop=None):
        controls.append(("Formats", name, kind, x, y, width, 16, 3, prop, text, None, None))

    def checkbox(prop, label, x, y, value="1", width=65):
        control(prop, "CheckBox", x, y, width, label, prop)
        t["CheckBox"].append((prop, value))

    control("Intro", "Text", 14, 10, 380, "Choose formats for Open with. Windows keeps your current defaults.")
    y = 32
    groups = []
    command = '"[#PlayerExe]" "%1"'
    for kind, extensions in FORMATS.items():
        control(kind, "Text", 14, y, 180, kind + " files")
        y += 17
        progid = "YarixAmp." + kind
        key = "Software\\Classes\\" + progid
        props = []
        for i, ext in enumerate(extensions):
            prop = "F" + ext.upper()
            props.append(prop)
            checkbox(prop, ext.upper(), 14 + 65 * (i % 6), y + 18 * (i // 6), progid)
            types = CAPS + r"\FileAssociations"
            search(prop, types, "." + ext)
            component(prop, reg(prop, types, "." + ext, progid), prop)
            # A formatted empty string explicitly writes REG_SZ for Open with.
            reg(prop, rf"Software\Classes\.{ext}\OpenWithProgids", progid, "[EmptyValue]")
            reg(prop, APP + r"\SupportedTypes", "." + ext, "[EmptyValue]")
        y += 18 * ((len(props) + 5) // 6) + 5
        groups.append(" OR ".join(props))
        component(kind, reg(kind, key, None, "YarixAmp " + kind), groups[-1])
        reg(kind, key + r"\DefaultIcon", None, "[#PlayerIcon],0")
        reg(kind, key + r"\shell\open\command", None, command)
    component("Handlers", reg("Handlers", CAPS, "ApplicationName", "YarixAmp"), " OR ".join(groups))
    reg("Handlers", CAPS, "ApplicationDescription", "Play local audio, video and playlists with YarixAmp.")
    reg("Handlers", CAPS, "ApplicationIcon", "[#PlayerIcon],0")
    reg("Handlers", r"Software\RegisteredApplications", "YarixAmp", CAPS)
    reg("Handlers", APP, "FriendlyAppName", "YarixAmp")
    reg("Handlers", APP + r"\shell\open\command", None, command)
    checkbox("DESKTOPLINK", "Create a desktop shortcut", 14, y, width=230)
    control("Install", "PushButton", 245, y + 24, 70, "&Install")
    control("Cancel", "PushButton", 322, y + 24, 70, "&Cancel")
    focus = [row[1] for row in controls if row[2] != "Text"]
    for row in controls:
        if row[1] in focus:
            row = (*row[:10], focus[(focus.index(row[1]) + 1) % len(focus)], None)
        t["Control"].append(row)
    t["Dialog"] = [("Formats", 50, 50, 408, y + 53, 7, f"YarixAmp {version} - File types and shortcuts",
                    focus[0], "Install", "Cancel")]
    t["ControlEvent"] = [("Formats", btn, "EndDialog", result, "1", 1)
                         for btn, result in [("Install", "Return"), ("Cancel", "Exit")]]
    t["CustomAction"] = [(action, 1, "Migration", action) for action in ("OpenApps", "CheckRemoval")]
    t["Dialog"].append(("Migrate", 50, 50, 408, 188, 7, "YarixAmp - Switch to Windows Installer",
                        "Settings", "Cancel", "Cancel"))
    t["Control"] += [
        ("Migrate", "Intro", "Text", 14, 12, 380, 30, 3, None,
         "YarixAmp [LEGACY] is installed. Close the player. Your settings and playlists stay in your profile. "
         "You can review your file types on the next page.", None, None),
        ("Migrate", "Instructions", "Text", 14, 48, 380, 38, 3, None,
         "Keep this wizard open. In Windows Settings > Apps > Installed apps, choose YarixAmp, "
         "select Uninstall and confirm. When removal finishes, return here and check again.", None, None),
        ("Migrate", "Settings", "PushButton", 14, 92, 140, 20, 3, None, "Open &Installed apps", "Check", None),
        ("Migrate", "Check", "PushButton", 162, 92, 106, 20, 3, None, "&Check again", "Next", None),
        ("Migrate", "Waiting", "Text", 14, 122, 380, 18, 3, None,
         "Waiting for removal. Cancel exits without installing the new version.", None, None),
        ("Migrate", "Pending", "Text", 14, 122, 380, 18, 2, None,
         "Removal is not confirmed. Finish uninstalling YarixAmp and check again.", None, None),
        ("Migrate", "Ready", "Text", 14, 122, 380, 18, 2, None,
         "Previous installation removed. Choose Next to review your file types.", None, None),
        ("Migrate", "Next", "PushButton", 240, 154, 73, 20, 1, None, "&Next", "Cancel", None),
        ("Migrate", "Cancel", "PushButton", 321, 154, 73, 20, 3, None, "Cancel", "Settings", None),
    ]
    t["ControlCondition"] = [
        ("Migrate", "Next", "Enable", "LegacyRemoved"),
        ("Migrate", "Next", "Disable", "NOT LegacyRemoved"),
        ("Migrate", "Waiting", "Hide", "LegacyRemoved OR Checked"),
        ("Migrate", "Ready", "Show", "LegacyRemoved"),
        ("Migrate", "Ready", "Hide", "NOT LegacyRemoved"),
        ("Migrate", "Waiting", "Show", "NOT LegacyRemoved AND NOT Checked"),
        ("Migrate", "Pending", "Show", "Checked AND NOT LegacyRemoved"),
        ("Migrate", "Pending", "Hide", "LegacyRemoved"),
    ]
    t["ControlEvent"] += [
        ("Migrate", "Settings", "DoAction", "OpenApps", "NOT LegacyRemoved", 1),
        ("Migrate", "Check", "DoAction", "CheckRemoval", "1", 1),
        ("Migrate", "Check", "[Checked]", "1", "1", 2),
        ("Migrate", "Next", "EndDialog", "Return", "LegacyRemoved", 1),
        ("Migrate", "Cancel", "EndDialog", "Exit", "1", 1),
    ]
    t["TextStyle"] = [("Normal", "Segoe UI", 9, None, 0)]
    t["Property"] = [("UpgradeCode", UPGRADE), ("ARPPRODUCTICON", "YarixAmp.ico"),
                     ("ARPURLINFOABOUT", "https://github.com/deemoun/yarixamp"),
                     ("ARPNOMODIFY", "1"), ("DefaultUIFont", "Normal"),
                     ("SecureCustomProperties", ";".join(["OLDER", "NEWER", *[p for p, _ in t["AppSearch"]]]))]
    # Capture current choices before removing the previous product, inside rollback.
    for table in ("InstallUISequence", "InstallExecuteSequence"):
        t[table] = [("FindRelatedProducts", None, 200), ("AppSearch", None, 400),
                    ("LaunchConditions", None, 450), ("CostInitialize", None, 800),
                    ("FileCost", None, 900), ("CostFinalize", None, 1000)]
    t["InstallUISequence"] += [
        ("CheckRemoval", "NOT Installed", 410),
        ("Migrate", "NOT LegacyRemoved AND NOT Installed AND NOT REMOVE AND NOT NEWER AND NOT ALLUSERS AND UILevel = 5", 425),
        ("Formats", "NOT Installed AND NOT REMOVE", 700), ("ExecuteAction", None, 1300)]
    # MSI skips the second AppSearch after full UI. Recheck the live key before writing files.
    t["InstallExecuteSequence"].append(("CheckRemoval", "NOT Installed", 425))
    t["InstallExecuteSequence"] += [(action, None, order) for order, action in [
        (1400, "InstallValidate"), (1500, "InstallInitialize"), (1510, "RemoveExistingProducts"),
        (1600, "ProcessComponents"), (1800, "UnpublishFeatures"), (2600, "RemoveRegistryValues"),
        (3200, "RemoveShortcuts"), (3500, "RemoveFiles"), (3600, "RemoveFolders"),
        (4000, "InstallFiles"), (4500, "CreateShortcuts"), (5000, "WriteRegistryValues"),
        (6100, "RegisterProduct"), (6300, "PublishFeatures"), (6400, "PublishProduct"),
        (6600, "InstallFinalize")]]
    return t


def package(exe, version, installer):
    import msilib as msi
    from msilib import schema

    if not msi.AMD64:
        raise SystemExit("Use x64 Python 3.12 on Windows")
    data = tables(version)
    helper = exe.with_name("windows_migration.dll")
    subprocess.run(["rustc", "--edition=2024", "--crate-type=cdylib", "--target=x86_64-pc-windows-msvc",
                    "-Ctarget-feature=+crt-static", "-Cpanic=abort", "-O", ROOT / "scripts/windows_migration.rs",
                    "-o", helper], env={**os.environ, "YARIXAMP_INNO_KEY": LEGACY}, check=True)
    data["Binary"] = [("Migration", msi.Binary(str(helper)))]
    db = msi.init_database(str(installer), schema, "YarixAmp", guid("Product-" + version),
                           version.split("-", 1)[0], "Dmitry Yarygin")
    summary = db.GetSummaryInformation(1)
    summary.SetProperty(msi.PID_WORDCOUNT, 10)  # Compressed, no elevation required.
    summary.Persist()
    icon = exe.with_name("YarixAmp.ico")
    icon.write_bytes(icon_bytes())
    data["Icon"] = [("YarixAmp.ico", msi.Binary(str(icon)))]
    cab = msi.CAB("YarixAmp.cab")
    for identifier, name, source in [
        ("PlayerExe", "YarixAmp.exe", exe), ("PlayerIcon", "YarixAmp.ico", icon),
        ("License", "LICENSE", ROOT / "LICENSE"),
        ("Notices", "NOTICES.TXT|Rust-notices.txt", exe.with_name("Rust-notices.txt")),
    ]:
        sequence, _ = cab.append(str(source), name, identifier)
        data["File"].append((identifier, "Main", name, source.stat().st_size, None, None, 512, sequence))
    for table, rows in data.items():
        msi.add_data(db, table, rows)
    cab.commit(db)
    db.Close()


if __name__ == "__main__":
    from release_version import configure

    version = configure(ROOT, "")
    exe = ROOT / "build" / f"YarixAmp-{version}-Windows-x86_64.exe"
    installer = exe.with_suffix(".msi")
    package(exe, version, installer)
    print(installer)
