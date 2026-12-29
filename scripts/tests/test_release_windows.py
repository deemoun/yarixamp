import re
import struct
import tempfile
from pathlib import Path
from scripts.package_desktop import codec_notices
import unittest

from scripts.package_windows import CAPS, FORMATS, LEGACY, ROOT, guid, icon_bytes, tables


class WindowsInstallerTests(unittest.TestCase):
    def test_msi_file_handlers_and_upgrade(self):
        msi = tables("1.0.6")
        source = (ROOT / "crates/desktop/src/list.rs").read_text(encoding="utf-8")
        settings = (ROOT / "crates/desktop/src/windows/file_types.rs").read_text(encoding="utf-8")
        for kind, text, field in [("Audio", source, "AUDIO_EXTENSIONS"),
                                  ("Video", source, "VIDEO_EXTENSIONS"),
                                  ("Playlist", settings, "PLAYLISTS")]:
            values = text.split("const " + field + ":", 1)[1].split("];", 1)[0]
            self.assertCountEqual(FORMATS[kind], re.findall(r'"(\w+)"', values))
            for ext in FORMATS[kind]:
                prop = "F" + ext.upper()
                progid = "YarixAmp." + kind
                self.assertIn((prop, progid), msi["CheckBox"])
                self.assertIn((prop, 1, CAPS + r"\FileAssociations", "." + ext, 18), msi["RegLocator"])
                self.assertTrue(any(row[1:4] == (1, rf"Software\Classes\.{ext}\OpenWithProgids", progid)
                                    and row[-1] == prop for row in msi["Registry"]))
        self.assertIn(CAPS + r"\FileAssociations", settings)
        self.assertEqual(len(msi["CheckBox"]), 29)
        self.assertTrue(all(row[1] == 1 and "userchoice" not in row[2].lower() for row in msi["Registry"]))
        self.assertTrue(all(len(row[4] or "") <= 255 for row in msi["Component"]))
        self.assertIn(("LEGACY", 1, LEGACY, "DisplayVersion", 18), msi["RegLocator"])
        self.assertEqual(dict(msi["Property"])["UpgradeCode"], dict(tables("1.0.7")["Property"])["UpgradeCode"])
        self.assertNotEqual(guid("Product-1.0.6"), guid("Product-1.0.7"))
        order = {action: seq for action, _, seq in msi["InstallExecuteSequence"]}
        self.assertLess(order["AppSearch"], order["RemoveExistingProducts"])
        self.assertLess(order["InstallInitialize"], order["RemoveExistingProducts"])
        self.assertLess(order["RemoveExistingProducts"], order["ProcessComponents"])
        with self.assertRaises(ValueError):
            tables("1.0.65536")

    def test_migration_requires_interactive_legacy_install(self):
        msi = tables("1.0.6")
        ui = {name: (condition, order) for name, condition, order in msi["InstallUISequence"]}
        gate, order = ui["Migrate"]
        self.assertLess(ui["AppSearch"][1], order)
        self.assertLess(order, ui["LaunchConditions"][1])
        self.assertLess(order, ui["Formats"][1])
        self.assertNotIn("LEGACY", gate.split(" AND "))
        for clause in ("NOT Installed", "NOT REMOVE", "NOT LegacyRemoved", "UILevel = 5"):
            self.assertIn(clause, gate.split(" AND "))
        execute = {name: order for name, _, order in msi["InstallExecuteSequence"]}
        self.assertLess(execute["AppSearch"], execute["CheckRemoval"])
        self.assertLess(execute["CheckRemoval"], execute["LaunchConditions"])
        for table in ("InstallUISequence", "InstallExecuteSequence"):
            self.assertEqual([gate for action, gate, _ in msi[table] if action == "CheckRemoval"], ["NOT Installed"])
        self.assertIn(("Migrate", "Check", "DoAction", "CheckRemoval", "1", 1), msi["ControlEvent"])
        self.assertNotIn("OpenApps", execute)
        self.assertNotIn("OpenApps", ui)
        self.assertEqual(msi["CustomAction"], [(action, 1, "Migration", action)
                                               for action in ("OpenApps", "CheckRemoval")])
        self.assertIn(("Migrate", "Next", "EndDialog", "Return", "LegacyRemoved", 1), msi["ControlEvent"])
        self.assertIn(("Migrate", "Cancel", "EndDialog", "Exit", "1", 1), msi["ControlEvent"])
        self.assertIn(("Migrate", "Next", "Disable", "NOT LegacyRemoved"), msi["ControlCondition"])
        self.assertTrue(any(condition == "Installed OR LegacyRemoved"
                            for condition, _ in msi["LaunchCondition"]))
        self.assertNotIn("UninstallString", str(msi))
        self.assertTrue(all(key != LEGACY for _, _, key, *_ in msi["Registry"]))

    def test_codec_license_gate(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            license_file = folder / "COPYING.LGPLv2.1"
            license_file.write_bytes((ROOT / "vendor/FFmpeg" / license_file.name).read_bytes())
            inventory = folder / "video-codecs.txt"
            inventory.write_bytes((ROOT / "scripts/video-codecs.txt").read_bytes())
            config = folder / "config.h"
            flags = ["NETWORK", "NONFREE", "GPL", "VERSION3"]
            safe = '#define FFMPEG_LICENSE "LGPL version 2.1 or later"\n' + "\n".join(f"#define CONFIG_{k} 0" for k in flags)
            config.write_text(safe)
            notice = folder / "notice"
            codec_notices(folder, notice, "1.2.3")
            self.assertIn(b"YarixAmp-1.2.3-sources.tar.gz", notice.read_bytes())
            self.assertIn(license_file.read_bytes(), notice.read_bytes())
            self.assertIn(b"VP8_DECODER", notice.read_bytes())
            for codec in (b"HEVC_DECODER", b"H264_DECODER", b"AAC_DECODER"):
                self.assertNotIn(codec, notice.read_bytes())
            with inventory.open("a") as f:
                f.write("UNKNOWN_DECODER\n")
            with self.assertRaises(ValueError):
                codec_notices(folder, notice, "1.2.3")
            inventory.write_bytes((ROOT / "scripts/video-codecs.txt").read_bytes())
            for flag in flags:
                config.write_text(safe.replace(f"CONFIG_{flag} 0", f"CONFIG_{flag} 1"))
                with self.assertRaises(ValueError):
                    codec_notices(folder, notice, "1.2.3")

    def test_installer_icon_contains_original_png_sizes(self):
        icon = icon_bytes()
        self.assertEqual(struct.unpack_from("<HHH", icon), (0, 1, 5))
        for i, size in enumerate((16, 32, 64, 128, 256)):
            w, h, length, offset = struct.unpack_from("<BB6xII", icon, 6 + i * 16)
            self.assertEqual((w or 256, h or 256), (size, size))
            image = icon[offset:offset + length]
            self.assertEqual(len(image), length)
            self.assertEqual(image[:8], b"\x89PNG\r\n\x1a\n")
            self.assertEqual(struct.unpack_from(">II", image, 16), (size, size))


class DefenderArtifactTests(unittest.TestCase):
    def test_scan_only_matching_verified_binaries(self):
        from hashlib import sha256
        from zipfile import ZipFile
        from scripts.windows_artifact import extract

        player = "YarixAmp-1.0.5-Windows-x86_64.exe"
        setup = player[:-4] + "-Setup.exe"
        with tempfile.TemporaryDirectory() as temp:
            archive = Path(temp) / "ci.zip"
            output = Path(temp) / "scan"
            for files in ([player], [player, "../" + setup], [player, setup, "extra.exe"],
                          [player, setup.replace("1.0.5", "1.0.6")]):
                with ZipFile(archive, "w") as package:
                    for name in files:
                        package.writestr(name, b"test")
                with self.assertRaises(ValueError):
                    extract(archive, sha256(archive.read_bytes()).hexdigest(), output)
                self.assertFalse(output.exists())
            msi = player[:-4] + ".msi"
            with ZipFile(archive, "w") as package:
                for name in [player, msi]:
                    package.writestr(name, name.encode())
            extract(archive, sha256(archive.read_bytes()).hexdigest(), output.parent / "msi")
            self.assertEqual((output.parent / "msi" / msi).read_bytes(), msi.encode())
            with ZipFile(archive, "w") as package:
                for name in [player, setup, "LICENSE", "../ignore.ps1"]:
                    package.writestr(name, name.encode())
            with self.assertRaises(ValueError):
                extract(archive, "0" * 64, output)
            extract(archive, sha256(archive.read_bytes()).hexdigest(), output)
            self.assertEqual({f.name: f.read_bytes() for f in output.iterdir()},
                             {player: player.encode(), setup: setup.encode()})
