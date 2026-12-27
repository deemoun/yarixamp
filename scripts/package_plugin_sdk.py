"""Assemble the standalone source SDK from an explicit list of public files."""
import hashlib
from pathlib import Path
import tomllib
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[1]
PLUGINS = ROOT / "plugins"
FILES = (
    "wasm/warmth.rs",
    "SDK.md", "contract.json", "tools/plugin-check", "tools/plugin-build", "tools/remap-paths", "tools/test_sdk.py",
    "template/AGENTS.md", "template/Cargo.toml", "template/Cargo.lock", "template/build.sh",
    "template/main.rs", "template/manifest.json", "template/check-track.jsonl",
    "template/sdk/Cargo.toml", "template/sdk/lib.rs", "template/transport/Cargo.toml",
    "template/transport/main.rs", "template/transport/manifest.json",
    "template/transport/check-controls.jsonl",
)


def main():
    version = tomllib.loads((PLUGINS / "template/sdk/Cargo.toml").read_text("utf-8"))["package"]["version"]
    name = f"YarixAmp-Plugin-SDK-{version}"
    archive = ROOT / "build" / f"{name}.zip"
    archive.parent.mkdir(exist_ok=True)
    files = {path: PLUGINS / path for path in FILES}
    files.update({"README.md": PLUGINS / "QUICKSTART.md", "LICENSE": ROOT / "LICENSE"})
    with ZipFile(archive, "w", ZIP_DEFLATED) as z:
        for path, source in files.items():
            if not source.is_file() or source.is_symlink():
                raise ValueError(path)
            z.write(source, f"{name}/{path}")
    with ZipFile(archive) as z:
        if z.testzip() or set(z.namelist()) != {f"{name}/{path}" for path in files}:
            raise ValueError("SDK archive failed verification")
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix(".zip.sha256").write_text(f"{digest}  {archive.name}\n", "ascii")
    print(archive)


if __name__ == "__main__":
    main()
