"""Audit local release ZIPs without installing or running their tools."""

import hashlib
import json
import runpy
import stat
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile


def check_linkage(path, listing, libraries):
    for line in listing.splitlines():
        if not line.startswith("\t"):
            continue
        dependency = line.strip().split(" (compatibility version")[0]
        if "/libswift" in dependency:
            sys.exit(f"{path}: rebuild without Swift")
        if dependency.startswith(("/System/Library/", "/usr/lib/")) or dependency in libraries:
            continue
        sys.exit(f"{path}: missing or external library {dependency}")


def check(path, binary, item=None):
    if path.is_symlink() or not path.is_file() or path.stat().st_size > 32 << 20:
        sys.exit(f'{path}: expected a regular ZIP up to 32 MiB')
    if item and hashlib.sha256(path.read_bytes()).hexdigest() != item['sha256']:
        sys.exit(f'{path}: SHA-256 differs from the embedded catalog')
    with ZipFile(path) as archive:
        entries = archive.infolist()
        if len(entries) > 1024 or sum(e.file_size for e in entries) > 128 << 20:
            sys.exit(f'{path}: archive exceeds catalog limits')
        seen = set()
        for entry in entries:
            name = entry.filename.removesuffix('/')
            kind = stat.S_IFMT(entry.external_attr >> 16)
            if (entry.orig_filename != entry.filename or ':' in name or '\\' in name
                    or any(part in ('', '.', '..') for part in name.split('/'))
                    or name.casefold() in seen or kind not in (0, stat.S_IFREG, stat.S_IFDIR)):
                sys.exit(f'{path}: invalid or duplicate archive entry')
            seen.add(name.casefold())
        files = [f for f in entries if not f.is_dir()]
        roots = {f.filename.split('/')[0] for f in entries}
        if len(roots) != 1 or not next(iter(roots)).endswith('.yarixplugin'):
            sys.exit(f'{path}: expected one .yarixplugin')
        root = roots.pop() + '/'
        libraries = {
            '@executable_path/../Frameworks/' + Path(f.filename).name for f in files
            if f.filename.startswith(root + 'bin/Frameworks/') and f.filename.endswith('.dylib')
            and f.filename.count('/') == 3
        }
        if not any(f.filename == root + 'manifest.json' and f.file_size <= 1 << 20 for f in files):
            sys.exit(f'{path}: missing or oversized manifest')
        manifest = json.loads(archive.read(root + 'manifest.json'))
        if not isinstance(manifest, dict) or type(manifest.get('formatVersion')) is not int or manifest['formatVersion'] != 1:
            sys.exit(f'{path}: unsupported manifest')
        if item and (manifest.get('id') != item['id'] or manifest.get('version') != item['version']
                     or manifest.get('network', False) is not item['network']):
            sys.exit(f'{path}: catalog identity or network declaration differs')
        tool = manifest.get('tool') or manifest.get('renderer')
        if not tool and manifest.get('id') != 'com.yarixamp.plugin.ffmpeg':
            sys.exit(f'{path}: missing tool or renderer')
        names = [tool] if tool else ['ffmpeg', 'ffprobe']
        expected = {f'macos-{platform}/{name}': arch
                    for platform, arch in [('arm64', 'arm64'), ('x64', 'x86_64')]
                    for name in names}
        portable = item['portable'] if item else any(
            f.filename.startswith((root + 'bin/linux-', root + 'bin/windows-')) for f in files
        )
        if portable:
            for target in ('linux-x64', 'linux-arm64', 'windows-x64'):
                expected[f"{target}/{tool}" + (".exe" if target == "windows-x64" else "")] = target
        for entry in files:
            data = archive.read(entry)
            if (str(Path.home()) + '/').encode() in data:
                sys.exit(f'{path}: local home directory in {entry.filename}')
            if not entry.filename.startswith(root + 'bin/'):
                continue
            name = entry.filename[len(root + 'bin/'):]
            arch = expected.pop(name, None)
            if arch:
                if not (entry.external_attr >> 16) & 0o111:
                    sys.exit(f'{path}: {name} is not executable')
            elif not (name.startswith('Frameworks/') and name.endswith('.dylib')):
                sys.exit(f'{path}: unexpected binary {name}')
            if arch and arch.startswith(('linux-', 'windows-')):
                sdk = runpy.run_path(str(Path(__file__).resolve().parents[1] / 'plugins/tools/plugin-check'))
                report = sdk['Report']()
                native = binary.parent / 'bin' / name
                native.parent.mkdir(parents=True, exist_ok=True)
                native.write_bytes(data)
                sdk['check_native_tool'](binary.parent, native, arch, 32 << 20, report)
                if report.fails:
                    sys.exit(f'{path}: invalid {name}')
                continue
            binary.write_bytes(data)
            binary.chmod(0o700)
            archs = subprocess.check_output(['lipo', '-archs', binary], text=True).split()
            if sorted(archs) != ([arch] if arch else ['arm64', 'x86_64']):
                sys.exit(f'{path}: wrong architecture for {name}')
            subprocess.run(['codesign', '--verify', '--strict', binary], check=True)
            listing = subprocess.check_output(['otool', '-arch', 'all', '-L', binary], text=True)
            check_linkage(path, listing, libraries)
        if expected:
            sys.exit(f'{path}: missing {", ".join(expected)}')


if __name__ == '__main__':
    if len(sys.argv) < 2 or (sys.argv[1] == '--catalog' and len(sys.argv) < 4):
        sys.exit('Usage: check_plugin_archives.py [--catalog TAG] ARCHIVE.zip ...')
    with TemporaryDirectory() as tmp:
        if sys.argv[1] == '--catalog':
            catalog = json.loads(Path('plugins/catalog.json').read_text())
            if catalog['tag'] != sys.argv[2] or sorted(sys.argv[3:]) != sorted(i['archive'] for i in catalog['items']):
                sys.exit('Release tag or archive list differs from the embedded catalog')
            for item in catalog['items']:
                if Path(item['archive']).name != item['archive'] or not item['archive'].endswith('.zip'):
                    sys.exit('Expected a ZIP filename in the catalog')
                path = Path('build') / item['archive']
                check(path, Path(tmp) / 'tool', item)
        else:
            for archive_path in sys.argv[1:]:
                check(Path(archive_path), Path(tmp) / 'tool')
