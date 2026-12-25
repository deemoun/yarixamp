"""Build the per-user installer from the smoke-tested Windows x64 executable."""
import os
from pathlib import Path
import shutil
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def icon_bytes():
    # ICO can contain the original PNGs without resampling or re-encoding.
    icons = ROOT / "assets/macos/AppIcon.appiconset"
    sizes = (16, 32, 64, 128, 256)
    directory = bytearray(struct.pack("<HHH", 0, 1, len(sizes)))
    images = bytearray()
    offset = 6 + 16 * len(sizes)
    for size in sizes:
        name = "icon_32x32@2x.png" if size == 64 else f"icon_{size}x{size}@1x.png"
        data = (icons / name).read_bytes()
        side = size % 256
        directory.extend(struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(data), offset))
        images.extend(data)
        offset += len(data)
    return directory + images


if __name__ == "__main__":
    from release_version import configure

    version = configure(ROOT, "")
    build = ROOT / "build"
    exe = build / f"YarixAmp-{version}-Windows-x86_64.exe"
    if not exe.is_file():
        raise SystemExit("Run python scripts/package_desktop.py on Windows x64 first")
    compiler = shutil.which("ISCC.exe")
    if not compiler:
        compiler = Path(os.environ["ProgramFiles(x86)"]) / "Inno Setup 6/ISCC.exe"
        if not compiler.is_file():
            raise SystemExit("Install Inno Setup 6.3+ or add ISCC.exe to PATH")
    (build / "YarixAmp.ico").write_bytes(icon_bytes())
    subprocess.run([compiler, f"/DReleaseVersion={version}", f"/DNumericVersion={version.split('-')[0]}",
                    ROOT / "scripts/windows.iss"], check=True)
    installer = exe.with_name(exe.stem + "-Setup.exe")
    if not installer.stat().st_size:
        raise SystemExit("Empty Windows installer")
    print(installer)
