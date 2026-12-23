"""Package the native Linux or Windows desktop and smoke-test the extracted app."""
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def anonymous_owner(info):
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    return info


def package(binary, system, arch):
    suffix = ".zip" if system == "Windows" else ".tar.gz"
    output = ROOT / "build" / f"YarixAmp-Desktop-{system}-{arch}{suffix}"
    output.parent.mkdir(exist_ok=True)
    files = [binary, ROOT / "LICENSE"]
    if system == "Windows":
        with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
            for file in files:
                archive.write(file, f"YarixAmp/{file.name}")
    else:
        with tarfile.open(output, "w:gz") as archive:
            for file in files:
                archive.add(file, f"YarixAmp/{file.name}", filter=anonymous_owner)
    return output


if __name__ == "__main__":
    system = platform.system()
    if system not in ("Linux", "Windows"):
        raise SystemExit("Use scripts/build_desktop.sh on macOS")
    binary = "yarixamp-desktop.exe" if system == "Windows" else "yarixamp-desktop"
    archive = package(ROOT / "target/release" / binary, system,
                      os.environ.get("RUNNER_ARCH", platform.machine()))
    with tempfile.TemporaryDirectory(prefix="YarixAmp test ") as temp:
        shutil.unpack_archive(archive, temp)
        exe = Path(temp) / "YarixAmp" / binary
        subprocess.run([exe, "--smoke-test"], cwd=temp, check=True, timeout=45)
    print(archive)
