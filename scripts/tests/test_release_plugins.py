import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from zipfile import ZipFile, ZipInfo

from scripts.check_plugin_archives import check, check_linkage


class PluginReleaseTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "example.zip"
        self.binary = self.path.with_name("tool")

    def package(self, name, body=b""):
        manifest = dict(formatVersion=1, id="example", version="1", tool="example", network=False)
        with ZipFile(self.path, "w") as archive:
            archive.writestr("Example.yarixplugin/manifest.json", json.dumps(manifest))
            archive.writestr(name, body)
        return dict(manifest, sha256=hashlib.sha256(self.path.read_bytes()).hexdigest(), portable=False)

    def test_archive_boundaries(self):
        link = ZipInfo("Example.yarixplugin/link")
        link.external_attr = 0o120777 << 16
        for entry in [link, "Example.yarixplugin/../outside", "Example.yarixplugin/MANIFEST.json"]:
            with self.subTest(entry=entry):
                item = self.package(entry)
                with self.assertRaisesRegex(SystemExit, "invalid or duplicate"):
                    check(self.path, self.binary, item)

    def test_single_archive_cli(self):
        self.package("Example.yarixplugin/../outside")
        result = subprocess.run(
            [sys.executable, "-m", "scripts.check_plugin_archives", self.path],
            capture_output=True, text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("invalid or duplicate archive entry", result.stderr)
        self.assertNotIn("Traceback", result.stderr)

    def test_native_dependencies(self):
        lib = "@executable_path/../Frameworks/libavcodec.63.dylib"
        listing = f"tool:\n\t/usr/lib/libSystem.B.dylib\n\t{lib} (compatibility version 63.0.0)"
        check_linkage(self.path, listing, {lib})
        for invalid in (listing, "\t/opt/homebrew/lib/libcodec.dylib", "\t/usr/lib/libswiftCore.dylib"):
            with self.subTest(invalid=invalid), self.assertRaises(SystemExit):
                check_linkage(self.path, invalid, set())

    def test_identity_and_privacy(self):
        item = self.package("Example.yarixplugin/readme", str(Path.home()) + "/build")
        with self.assertRaisesRegex(SystemExit, "local home"):
            check(self.path, self.binary, item)
        with self.assertRaisesRegex(SystemExit, "network declaration"):
            check(self.path, self.binary, dict(item, network=True))
        with self.assertRaisesRegex(SystemExit, "SHA-256"):
            check(self.path, self.binary, dict(item, sha256=""))
