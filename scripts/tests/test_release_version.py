import shutil
import tempfile
import tomllib
import unittest
from pathlib import Path

from scripts.release_version import ROOT, configure, resolve


class ReleaseVersionTests(unittest.TestCase):
    def test_optional_input(self):
        current = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
        self.assertEqual(configure(ROOT, ""), current)
        self.assertEqual(resolve(" v2.1.3-rc.1 ", current), "2.1.3-rc.1")
        for value in ("v", "1", "01.2.3", "1.2.3-01", "1.2.3/", "../1.2.3", "1.2.3\nfoo=bar", "$(id)"):
            with self.subTest(value=value), self.assertRaises(ValueError):
                resolve(value, current)

    def test_android_signing_checkout(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / "Cargo.toml"
            manifest.write_text('[workspace.package]\nversion = "1.0.6"\n')
            self.assertEqual(configure(root, "1.0.7-rc.1"), "1.0.7-rc.1")
            self.assertEqual(configure(root, ""), "1.0.6")

    def test_build_checkout(self):
        workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
        manifests = [Path(member) / "Cargo.toml" for member in workspace["members"]]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for file in [Path("Cargo.toml"), Path("Cargo.lock"), *manifests]:
                (root / file).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / file, root / file)
            version = "2.4.6-rc.1"
            configure(root, version, apply=True)
            self.assertEqual(configure(root, ""), version)
            packages = tomllib.loads((root / "Cargo.lock").read_text())["package"]
            for file in manifests:
                name = tomllib.loads((root / file).read_text())["package"]["name"]
                self.assertEqual([p["version"] for p in packages if p["name"] == name], [version])
            self.assertEqual(configure(root, version, apply=True), version)
            self.assertEqual(configure(root, "v1.0.1", apply=True), "1.0.1")
            self.assertEqual(configure(root, ""), "1.0.1")
