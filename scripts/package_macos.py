"""Build a clean macOS desktop ZIP and verify its extracted contents."""
import argparse
from collections import defaultdict
import hashlib
import json
import os
from pathlib import Path
import platform
import plistlib
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
APP = "YarixAmp Desktop.app"


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def cargo_home():
    return Path(os.getenv("CARGO_HOME", Path.home() / ".cargo")).resolve()


def notices(targets, destination, package_name="yarixamp-desktop"):
    tree = subprocess.check_output([
        "cargo", "tree", "--locked", "-p", package_name,
        *(f"--target={target}" for target in targets),
        "-e", "normal", "--prefix", "none", "--no-dedupe",
    ], text=True)
    dependencies = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1",
        *(f"--filter-platform={target}" for target in targets),
    ]))
    # Some crates publish their license only at the upstream workspace root.
    supplements = ROOT / "scripts/notices"
    sources = {}
    for line in (supplements / "index.txt").read_text().splitlines():
        crate, version, filename, url = line.split()
        sources[crate, version] = (supplements / filename, url)
    texts = defaultdict(list)
    inventory = []
    for package in metadata["packages"]:
        key = package["name"], "v" + package["version"]
        if key not in dependencies:
            continue
        dependencies.remove(key)
        if not package["source"]:
            continue
        name = " ".join(key)
        folder = Path(package["manifest_path"]).parent
        files = [f for f in folder.iterdir() if f.is_file() and
                 f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))]
        if package["license_file"]:
            files.append(folder / package["license_file"])
        source = f"https://crates.io/crates/{key[0]}/{package['version']}"
        if not files:
            extra = sources.get((key[0], package["version"]))
            require(extra, f"Review missing license text for {name} in scripts/notices")
            file, url = extra
            files.append(file)
            source += " | " + url
        require(all(file.stat().st_size for file in files), f"Empty notice for {name}")
        inventory.append(f"{name} | {package['license'] or 'see notice'} | {source}")
        for file in sorted(set(files)):
            texts[file.read_text().strip()].append(name + " / " + file.name)
    require(inventory and not dependencies, f"Incomplete Cargo inventory: {dependencies}")
    with destination.open("w", encoding="utf-8") as out:
        print("Rust dependencies and available package notices", *sorted(inventory), sep="\n", file=out)
        for text, names in sorted(texts.items()):
            print("", *sorted(names), "", text, sep="\n", file=out)
    print(f"Included {len(inventory)} Rust dependencies and {len(texts)} distinct notices")


def verify(app, arch):
    contents = app / "Contents"
    resources = contents / "Resources"
    from build_avs_presets import HEADER, presets
    expected_presets = {f"{name}.avs": HEADER + data for name, data in presets()}
    require({p.name: p.read_bytes() for p in (resources / "AVS").glob("*.avs")} == expected_presets,
            "Unexpected or modified AVS presets")
    choices = resources / "DocumentIconChoices"
    icons = [f"yarix-icon-{n}.icns" for n in range(201, 205)]
    require(sorted(p.name for p in choices.glob("*.icns")) == icons, "Unexpected Finder icons")
    for target, name in zip(("AudioFile", "Playlist", "Skin", "SkinHD"), icons):
        original = (ROOT / "resources/DocumentIcons/Choices" / name).read_bytes()
        require(original and (resources / f"Winamp{target}.icns").read_bytes() ==
                (choices / name).read_bytes() == original,
                f"Wrong default Finder icon for {target}")
    require(not (resources / "base-2.91.wsz").exists(), "Unexpected bundled Classic skin")
    require((resources / "LICENSE").read_bytes() == (ROOT / "LICENSE").read_bytes(),
            "Packaged MIT notice differs from LICENSE")
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    require(info["CFBundleIdentifier"] == "com.deemoun.YarixAmp.desktop", "Wrong app identity")
    require(info.get("CFBundleIconFile") == "AppIcon", "Wrong Dock icon")
    require(info.get("NSHumanReadableCopyright") == "© 2026 Dmitry Yarygin",
            "Unexpected About copyright line")
    binary = contents / "MacOS" / info["CFBundleExecutable"]
    image = binary.read_bytes()
    require(b"YARIXAMP_BENCH_SCALE" not in image, "Benchmark build")
    for path in (Path.home(), ROOT, cargo_home()):
        require(os.fsencode(path) + b"/" not in image, "Local build path in desktop executable")
    for folder in ("MacOS", "Helpers", "Frameworks"):
        for file in (contents / folder).iterdir():
            slices = subprocess.check_output(["lipo", "-archs", file], text=True).strip()
            require(slices == arch, f"Wrong architecture: {file}")
    for name in ("LICENSE", "AVS-LICENSES.txt", "GOOM-LICENSE.txt", "GOOM-source.zip",
                 "projectM-LGPL-2.1.txt", "projectM-source.tar.gz", "Rust-notices.txt",
                 "AppIcon.icns", "YarixMenu.png"):
        require((resources / name).stat().st_size, f"Empty {name}")
    expected = plistlib.loads(Path("PluginHost/PluginHost.entitlements").read_bytes())
    for name in ("PluginHost", "NetworkPluginHost"):
        if name == "NetworkPluginHost":
            expected.update({f"com.apple.security.network.{role}": True for role in ("client", "server")})
        signed = subprocess.check_output(["codesign", "-d", "--entitlements", "-", "--xml",
                                          contents / "Helpers" / name])
        require(plistlib.loads(signed) == expected, f"Unexpected permissions: {name}")
    if arch == platform.machine():
        version = subprocess.check_output([binary, "--version"], text=True).strip()
        require(version == "YarixAmp Desktop " + info.get("YarixAmpVersion", info["CFBundleShortVersionString"]), version)
        subprocess.run([binary, "--smoke-test"], check=True, timeout=60, cwd=app.parent,
                       env=dict(os.environ, YARIXAMP_TEST_RECOVERY="1", YARIXAMP_TEST_STUDIO="1"))
        subprocess.run([binary, "--smoke-test"], check=True, timeout=30, cwd=app.parent,
                       env=dict(os.environ, YARIXAMP_TEST_UPGRADE="1"))
        # A skin change invalidates panels that Settings may already cover.
        subprocess.run([binary, "--smoke-test", Path("resources/Afterglow.wsz").resolve()],
                       check=True, timeout=15, cwd=app.parent)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--intel", action="store_true")
    args = parser.parse_args()
    os.chdir(ROOT)
    arch = "x86_64" if args.intel else platform.machine()
    target = ("aarch64" if arch == "arm64" else arch) + "-apple-darwin"
    Path("build").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir="build") as tmp:
        stage = Path(tmp).resolve().relative_to(ROOT)
        resources = stage / APP / "Contents/Resources"
        resources.mkdir(parents=True)
        notices([target], resources / "Rust-notices.txt")
        flags = os.environ.get("CARGO_ENCODED_RUSTFLAGS")
        flags = flags.split("\x1f") if flags else os.environ.get("RUSTFLAGS", "").split()
        for path, alias in ((Path.home(), "home"), (cargo_home(), "cargo"), (ROOT, "yarixamp")):
            flags.append(f"--remap-path-prefix={path}={alias}")
        subprocess.run(["scripts/build_desktop.sh"] + (["--intel"] if args.intel else []),
                       env=dict(os.environ, YARIXAMP_STAGE=str(stage),
                                CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags)), check=True)
        info = plistlib.loads((stage / APP / "Contents/Info.plist").read_bytes())
        version = info.get("YarixAmpVersion", info["CFBundleShortVersionString"])
        archive = stage / f"YarixAmp-Desktop-{version}-macOS-{arch}.zip"
        subprocess.run(["ditto", "-c", "-k", "--norsrc", "--noextattr", "--noacl",
                        "--keepParent", stage / APP, archive], check=True)
        with zipfile.ZipFile(archive) as package:
            for name in package.namelist():
                require(not name.startswith("__MACOSX/") and not Path(name).name.startswith("._"),
                        f"Unexpected Finder metadata in ZIP: {name}")
        extracted = stage / "verified"
        subprocess.run(["ditto", "-x", "-k", archive, extracted], check=True)
        verify((extracted / APP).resolve(), arch)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        checksum = archive.with_suffix(".zip.sha256")
        checksum.write_text(f"{digest}  {archive.name}\n")
        for artifact in (archive, checksum):
            print(artifact.replace(Path("build") / artifact.name))


if __name__ == "__main__":
    main()
