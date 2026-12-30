"""Package the native Linux or Windows desktop and smoke-test the extracted app."""
from pathlib import Path
import os
import platform
import shutil
import subprocess
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
NOTICES = ROOT / "build/Rust-notices.txt"
LINUX_FONTS = [Path("/usr/share/fonts/truetype/dejavu") / f"DejaVu{face}.ttf"
               for face in ("Sans", "Sans-Bold", "SansMono", "Serif")]
LINUX_FONT_NOTICE = Path("/usr/share/doc/fonts-dejavu-core/copyright")


def codec_notices(folder, destination, version):
    license_text = (ROOT / "vendor/FFmpeg/COPYING.LGPLv2.1").read_bytes()
    if (folder / "COPYING.LGPLv2.1").read_bytes() != license_text:
        raise ValueError("FFmpeg license mismatch")
    inventory = (ROOT / "scripts/video-codecs.txt").read_text()
    if (folder / "video-codecs.txt").read_text() != inventory:
        raise ValueError("Unreviewed FFmpeg codec inventory")
    config = (folder / "config.h").read_text()
    if '#define FFMPEG_LICENSE "LGPL version 2.1 or later"' not in config:
        raise ValueError("Unexpected FFmpeg license")
    for flag in ("NETWORK", "NONFREE", "GPL", "VERSION3"):
        if f"#define CONFIG_{flag} 0" not in config.splitlines():
            raise ValueError(f"Unsafe codec configuration: {flag}")
    source = f"https://github.com/deemoun/yarixamp/releases/download/v{version}/YarixAmp-{version}-sources.tar.gz"
    with destination.open("ab") as out:
        out.write((
            "\nFFmpeg 9.0.2 (c) the FFmpeg developers, LGPL 2.1 or later\n"
            "https://ffmpeg.org/\n"
            f"Source and relinking instructions: {source} (DISTRIBUTION.md)\n"
            "Modification and reverse engineering for debugging changes are permitted.\n\n"
        ).encode())
        out.write(license_text)
        out.write(b"\nEnabled FFmpeg components (decoders and demuxers)\n" + inventory.encode())


def anonymous_owner(info):
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    return info


def package(binary, system, arch, version):
    suffix = ".zip" if system == "Windows" else ".tar.gz"
    output = ROOT / "build" / f"YarixAmp-{version}-{system}-{arch}{suffix}"
    output.parent.mkdir(exist_ok=True)
    files = [binary, ROOT / "LICENSE", NOTICES]

    def entry(file):
        name = "YarixAmp" + binary.suffix if file == binary else file.name
        return f"YarixAmp/{name}"

    if system == "Windows":
        with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
            for file in files:
                archive.write(file, entry(file))
    else:
        files.extend([*LINUX_FONTS, LINUX_FONT_NOTICE])
        with tarfile.open(output, "w:gz") as archive:
            for file in files:
                archive.add(file, entry(file), filter=anonymous_owner)
    return output


if __name__ == "__main__":
    from package_macos import notices
    from release_version import configure

    system = platform.system()
    if system not in ("Linux", "Windows"):
        raise SystemExit("Use scripts/build_desktop.sh on macOS")
    binary = "yarixamp-desktop.exe" if system == "Windows" else "yarixamp-desktop"
    arch = platform.machine().lower().replace("amd64", "x86_64")
    version = configure(ROOT, "")
    target = "x86_64-pc-windows-msvc" if system == "Windows" else f"{arch}-unknown-linux-gnu"
    NOTICES.parent.mkdir(exist_ok=True)
    notices([target], NOTICES)
    notices([target], ROOT / "build/CLI-notices.txt", "yarixamp")
    for notice in (NOTICES, ROOT / "build/CLI-notices.txt"):
        codec_notices(ROOT / "build/video-codecs", notice, version)
    archive = package(ROOT / "target/release" / binary, system, arch, version)
    with tempfile.TemporaryDirectory(prefix="YarixAmp test ") as temp:
        shutil.unpack_archive(archive, temp)
        exe = Path(temp) / "YarixAmp" / ("YarixAmp" + Path(binary).suffix)
        for notice in (ROOT / "LICENSE", NOTICES):
            if (exe.parent / notice.name).read_bytes() != notice.read_bytes():
                raise SystemExit(f"Packaged notice differs from {notice}")
        if system == "Linux":
            for source in (*LINUX_FONTS, LINUX_FONT_NOTICE):
                if (exe.parent / source.name).read_bytes() != source.read_bytes():
                    raise SystemExit(f"Packaged file differs from {source}")
        actual = subprocess.check_output([exe, "--version"], text=True).strip()
        if actual != f"YarixAmp {version}":
            raise SystemExit(f"Expected {version}, got {actual}")
        subprocess.run([exe, "--smoke-test"], cwd=temp, check=True, timeout=45,
                       env=dict(os.environ, YARIXAMP_TEST_POPUP="1", YARIXAMP_TEST_UPGRADE="1",
                                YARIXAMP_TEST_MOVIE=str(ROOT / "scripts/fixtures/open-dual.mov")))
        if system == "Windows":
            shutil.copy2(exe, archive.with_suffix(".exe"))
            archive.with_suffix(".notices.txt").write_bytes((ROOT / "LICENSE").read_bytes() + b"\n" + NOTICES.read_bytes())
    print(archive)
