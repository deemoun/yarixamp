import re
import struct
import tempfile
from pathlib import Path
from scripts.package_desktop import codec_notices
import unittest

from scripts.package_windows import ROOT, icon_bytes


class WindowsInstallerTests(unittest.TestCase):
    def test_file_handlers_and_optional_defaults_page(self):
        script = (ROOT / "scripts/windows.iss").read_text(encoding="utf-8")
        associations = re.findall(
            r'\\FileAssociations"; ValueType: string; ValueName: "(\.\w+)"; ValueData: "([^"]+)"',
            script,
        )
        candidates = re.findall(
            r'\\Classes\\(\.\w+)\\OpenWithProgids"; ValueType: string; ValueName: "([^"]+)"',
            script,
        )
        self.assertCountEqual(associations, candidates)
        source = (ROOT / "crates/desktop/src/list.rs").read_text(encoding="utf-8")
        audio = source.split("const AUDIO_EXTENSIONS:", 1)[1].split("];", 1)[0]
        self.assertCountEqual(
            [ext[1:] for ext, kind in associations if kind == "YarixAmp.Audio"],
            re.findall(r'"(\w+)"', audio),
        )
        video = source.split("const VIDEO_EXTENSIONS:", 1)[1].split("];", 1)[0]
        self.assertCountEqual(
            [ext[1:] for ext, kind in associations if kind == "YarixAmp.Video"],
            re.findall(r'"(\w+)"', video),
        )
        self.assertEqual(len(associations), 28)
        tasks = re.findall(
            r'^Name: "(\w+)"; Description: "[^"]+"; GroupDescription: "\{cm:\w+Formats\}"; Flags: unchecked$',
            script, re.MULTILINE,
        )
        self.assertCountEqual(tasks, [ext[1:] for ext, _ in associations])
        self.assertCountEqual(tasks, re.findall(r"RestoreFormat\('(\w+)'\)", script))
        for task in tasks:
            rows = [line for line in script.splitlines() if line.endswith(f"; Tasks: {task}")]
            self.assertEqual(len(rows), 3)
            for row in rows:
                self.assertIn(f".{task}", row)
            self.assertIn(f"Flags: deletevalue uninsdeletevalue; Tasks: not {task}\n", script)
        self.assertIn("UsePreviousTasks=yes", script)
        self.assertIn("russian.VideoFormats=Видеофайлы", script)
        settings = (ROOT / "crates/desktop/src/windows/file_types.rs").read_text(encoding="utf-8")
        types = re.search(r'const TYPES: &str = r"([^"]+)";', settings)
        self.assertIsNotNone(types)
        self.assertIn(f"RegValueExists(HKCU, '{types[1]}', '.' + Ext)", script)
        self.assertNotIn("userchoice", script.lower())
        pages = [line for line in script.splitlines() if line.startswith('Filename: "ms-settings:')]
        self.assertEqual(len(pages), 2)
        self.assertIn("registeredAppUser=YarixAmp", pages[0])
        for page in pages:
            self.assertIn("Tasks: {#FormatTasks};", page)
            self.assertTrue({"postinstall", "unchecked", "skipifsilent"} <= set(page.split()))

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
