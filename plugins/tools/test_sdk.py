"""Offline compatibility tests. No scenario or executable is launched."""
import contextlib
import io
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
CHECK = runpy.run_path(str(ROOT / "tools/plugin-check"))
CONTRACT = json.loads((ROOT / "contract.json").read_text("utf-8"))


class Compatibility(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.package = Path(folder.name) / "Test.yarixplugin"
        self.package.mkdir()
        self.info = json.loads((ROOT / "template/manifest.json").read_text("utf-8"))

    def inspect(self, target, binary):
        (self.package / "manifest.json").write_text(json.dumps(self.info), "utf-8")
        tool = self.package / "bin" / target / ("gen_myplugin.exe" if target.startswith("windows") else "gen_myplugin")
        tool.parent.mkdir(parents=True, exist_ok=True)
        tool.write_bytes(binary)
        profile = dict(CONTRACT, target=target, static=True, portable=not target.startswith("macos"))
        report = CHECK["Report"]()
        with patch("sys.platform", "linux"), contextlib.redirect_stdout(io.StringIO()):
            CHECK["validate_manifest"](str(self.package), profile, 1, report)
        return report.fails

    def test_target_matrix(self):
        # Minimal header fixtures exercise CPU selection, not OS loadability.
        for arch, elf, pe, mach in [("x64", 62, 0x8664, 7), ("arm64", 183, 0xaa64, 12)]:
            images = {
                "linux": b"\x7fELF\x02\x01" + bytes(12) + elf.to_bytes(2, "little") + bytes(44),
                "windows": b"MZ" + bytes(58) + (64).to_bytes(4, "little") + b"PE\0\0" + pe.to_bytes(2, "little") + bytes(18) + b"\x0b\x02",
                "macos": b"\xcf\xfa\xed\xfe" + bytes([mach, 0, 0, 1]) + bytes(56),
            }
            for system, image in images.items():
                with self.subTest(system=system, arch=arch):
                    target = f"{system}-{arch}"
                    self.assertIn(target, CONTRACT["desktopTargets"].values())
                    self.assertFalse(self.inspect(target, image))
                    other = "arm64" if arch == "x64" else "x64"
                    self.assertTrue(self.inspect(f"{system}-{other}", image))
                    self.assertTrue(self.inspect(target, b"wrong format"))

    def test_manifest_and_limits(self):
        image = b"\x7fELF\x02\x01" + bytes(12) + b"\x3e" + bytes(45)
        for key, value in [("api", 2), ("requires", ["library.source"]), ("tool", "../test"),
                           ("id", "../bad"), ("formatVersion", True), ("kind", "dsp"),
                           ("settings", [{"key":"s","type":"secret","title":"Secret","default":"unsafe"}])]:
            with self.subTest(field=key), patch.dict(self.info, {key:value}):
                self.assertTrue(self.inspect("linux-x64", image))
        self.assertFalse(self.inspect("linux-x64", image))

    def test_portable_commands(self):
        report = CHECK["Report"]()
        profile = dict(CONTRACT, portable=True)
        validator = CHECK["StdoutValidator"](profile, 1, 1, {}, report)
        with contextlib.redirect_stdout(io.StringIO()):
            for command in (b'{"cmd":"play","index":1}', b'{"cmd":"fadeout"}', b'{"cmd":"volume","value":101}'):
                validator.validate_raw_line(command)
            validator.validate_raw_line(b'{"cmd":"pause"}')
        self.assertEqual((validator.valid_count,validator.invalid_count), (1,3))


if __name__ == "__main__":
    unittest.main()
