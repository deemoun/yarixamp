"""Resolve a manual build version. Apply it only to the runner's disposable checkout."""
import argparse
from pathlib import Path
import plistlib
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
NUMBER = r"(?:0|[1-9][0-9]*)"
SUFFIX = rf"(?:{NUMBER}|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*)"


def resolve(value, current):
    version = value.strip().removeprefix("v") if value.strip() else current
    if len(version) > 64 or not re.fullmatch(
        rf"{NUMBER}\.{NUMBER}\.{NUMBER}(?:-{SUFFIX}(?:\.{SUFFIX})*)?", version
    ):
        raise ValueError("Use a version like 1.0.0 or 1.0.0-rc.1")
    return version


def configure(root, requested, apply=False):
    manifest = root / "Cargo.toml"
    text = manifest.read_text()
    workspace = tomllib.loads(text)["workspace"]
    current = workspace["package"]["version"]
    version = resolve(requested, current)
    if not apply:
        return version

    lock = root / "Cargo.lock"
    locked = lock.read_text()
    for member in workspace["members"]:
        package = tomllib.loads((root / member / "Cargo.toml").read_text())["package"]
        name = package["name"]
        header = f'[[package]]\nname = "{name}"\nversion = '
        old = header + f'"{current}"'
        if package["version"] != {"workspace": True} or locked.count(old) != 1:
            raise ValueError(f"Unexpected workspace version for {name}")
        locked = locked.replace(old, header + f'"{version}"')
    field = f'version = "{current}"'
    if text.count(field) != 1:
        raise ValueError("Unexpected workspace manifest")
    manifest.write_text(text.replace(field, f'version = "{version}"'))
    lock.write_text(locked)

    plist = root / "crates/desktop/Info.plist"
    info = plistlib.loads(plist.read_bytes())
    numeric = version.split("-")[0]
    if numeric != info["CFBundleShortVersionString"]:
        info["CFBundleVersion"] = numeric
    info["CFBundleShortVersionString"] = numeric
    info["YarixAmpVersion"] = version
    plist.write_bytes(plistlib.dumps(info, sort_keys=False))
    return version


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true", help="Modify the disposable build checkout")
    parser.add_argument("--version", default="")
    args = parser.parse_args()
    print(configure(ROOT, args.version, args.apply))
