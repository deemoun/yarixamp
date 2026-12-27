"""Generate the notices bundled with both Android ABIs."""
import argparse
import shutil

from package_macos import ROOT, notices

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wasm", action="store_true")
    args = parser.parse_args()
    assets = ROOT / "android/build/notices"
    assets.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / "LICENSE", assets / "YarixAmp-LICENSE.txt")
    notices(["aarch64-linux-android", "x86_64-linux-android"], assets / "Rust-notices.txt",
            "yarixamp-android", ["wasm-plugins"] if args.wasm else [])
