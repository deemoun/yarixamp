"""Recover only the player and installer from a previous Windows CI artifact, without running them."""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import zipfile


def extract(archive, digest, destination):
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
            raise ValueError("Artifact SHA-256 differs from the original build log")
        with zipfile.ZipFile(stream) as package:
            files = [item for item in package.infolist() if item.filename.lower().endswith((".exe", ".msi"))]
            names = {item.filename for item in files}
            players = [name for name in names if re.fullmatch(
                r"YarixAmp-[0-9][0-9A-Za-z.-]*-Windows-x86_64\.exe", name)]
            if len(files) != 2 or len(players) != 1 or not any(
                    players[0][:-4] + suffix in names for suffix in (".msi", "-Setup.exe")):
                raise ValueError("Expected one Windows player and matching installer")
            destination.mkdir()
            for item in files:
                if not 0 < item.file_size <= 128 * 1024 * 1024:
                    raise ValueError("Unexpected Windows executable size")
                (destination / item.filename).write_bytes(package.read(item))


if __name__ == "__main__":
    artifact = os.environ["ARTIFACT_ID"]
    digest = os.environ["ARTIFACT_SHA256"].lower()
    if not re.fullmatch("[0-9]+", artifact) or not re.fullmatch("[a-f0-9]{64}", digest):
        raise SystemExit("Provide the artifact ID and ZIP SHA-256 from the build log")
    archive = Path(os.environ["RUNNER_TEMP"]) / "windows-artifact.zip"
    with archive.open("xb") as output:
        subprocess.run(["gh", "api", f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/artifacts/{artifact}/zip"],
                       stdout=output, check=True)
    extract(archive, digest, Path("scan"))
