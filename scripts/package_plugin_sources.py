"""Stage the native plug-in sources and check notices against the reviewed builds."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tomllib
from zipfile import ZIP_DEFLATED, ZipFile

from package_macos import ROOT, notices, require

FILES = (
    "LICENSE", "plugins/contract.json", "plugins/tools/plugin-check",
    "plugins/tools/remap-paths", "plugins/tools/stage-macos",
    "scripts/build_ffmpeg_plugin.sh", "scripts/build_chiptune_plugin.sh",
    "scripts/build_mod_plugin.sh", "scripts/in_mod/openmpt-render.c", "scripts/in_gme/gme-render.c",
    "plugins/dsp_sc/Cargo.toml", "plugins/dsp_sc/Cargo.lock", "plugins/dsp_sc/build.sh",
    "plugins/dsp_sc/manifest.json", "plugins/dsp_sc/main.rs", "plugins/dsp_sc/check.jsonl",
    "plugins/dsp_sc/fake_server_test.py",
)


def source_files():
    for tool, prefix, filename, license_name, resource in (
        ("ffmpeg", "", "ffmpeg-{}.tar.xz", "COPYING.LGPLv2.1", "LGPLv2.1"),
        ("ffmpeg", "LAME_", "lame-{}.tar.gz", "COPYING", "LAME"),
        ("ffmpeg", "OGG_", "libogg-{}.tar.xz", "COPYING", "libogg"),
        ("ffmpeg", "VORBIS_", "libvorbis-{}.tar.xz", "COPYING", "libvorbis"),
        ("mod", "", "libopenmpt-{}+release.autotools.tar.gz", "LICENSE", "libopenmpt"),
        ("chiptune", "", "libgme-{}-src.tar.gz", "license.txt", "libgme"),
    ):
        script = ROOT / f"scripts/build_{tool}_plugin.sh"
        pins = dict(re.findall(r'^([A-Z0-9_]+)="([a-f0-9.]+)"', script.read_text(), re.M))
        name = filename.format(pins[prefix + "VERSION"])
        path = ROOT / "build" / f"{tool}-plugin/download" / name
        digest = pins[prefix + "SHA256"]
        require(path.is_file() and not path.is_symlink() and hashlib.sha256(path.read_bytes()).hexdigest() == digest,
                f"Missing or changed {path}. Check the source against {script}")
        if resource == "LAME":
            require(digest in (ROOT / "plugins/dsp_sc/build.sh").read_text(), "SHOUTcast LAME pin differs")
        with tarfile.open(path) as tar:
            member, = [m for m in tar if m.isfile() and m.name.split('/')[1:] == [license_name]]
            yield path, resource, tar.extractfile(member).read()


def main():
    build = ROOT / "build"
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    catalog = json.loads((ROOT / "plugins/catalog.json").read_text())
    require(catalog["tag"] == f"plugins-{version}", "Catalog and workspace versions differ")
    packages = {i["id"].split(".")[-1]: build / i["archive"] for i in catalog["items"]}
    sources = list(source_files())
    licenses = {key: body for _, key, body in sources}
    licenses["EEL2"] = (ROOT / "vendor/AVS/avs/3rdparty/WDL-EEL2/LICENSE.txt").read_bytes()
    for plugin, keys in {
        "ffmpeg": ["LGPLv2.1", "LAME", "libogg", "libvorbis"],
        "chiptune": ["libgme"], "modules": ["libopenmpt"], "shoutcast": ["LAME"], "sps": ["EEL2"],
    }.items():
        with ZipFile(packages[plugin]) as z:
            root = z.namelist()[0].split("/")[0] + "/resources/"
            for key in keys:
                require(licenses[key] and z.read(root + f"LICENSE.{key}.txt") == licenses[key],
                        f"{plugin}: incorrect {key} notice")
            if plugin != "sps":
                require(z.read(root + "SOURCE.txt").strip(), f"{plugin}: missing source information")

    rust = build / f"YarixAmp-Plugin-Notices-{version}.txt"
    mac = ["aarch64-apple-darwin", "x86_64-apple-darwin"]
    notices(mac, rust, "yarixamp-plugins")
    inventory = {line.split(" | ")[0] for line in rust.read_text().splitlines() if " | https://crates.io/" in line}
    portable = mac + ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]
    for workspace, targets in (("dsp_sc", mac), ("dsp_sps", mac), ("template", portable)):
        manifest = ROOT / "plugins" / workspace / "Cargo.toml"
        tree = subprocess.check_output([
            "cargo", "tree", "--locked", "--manifest-path", manifest, "--workspace",
            *(f"--target={t}" for t in targets),
            "-e", "normal", "--prefix", "none", "--no-dedupe", "--format", "{p}",
        ], text=True)
        missing = {line for line in tree.splitlines() if line and " (" not in line} - inventory
        require(not missing, f"Missing notices for {workspace}: {sorted(missing)}")

    name = f"YarixAmp-Plugin-Sources-{version}"
    archive = build / f"{name}.zip"
    with ZipFile(archive, "w", ZIP_DEFLATED) as z:
        z.write(ROOT / "plugins/RELINKING.md", f"{name}/README.md")
        for path in FILES:
            require(not (ROOT / path).is_symlink(), f"Unexpected link: {path}")
            z.write(ROOT / path, f"{name}/{path}")
        for path, _, _ in sources:
            z.write(path, f"{name}/{path.relative_to(ROOT)}")
    with ZipFile(archive) as z:
        require(not z.testzip(), "Native source ZIP verification failed")
    print(archive)


if __name__ == "__main__":
    main()
