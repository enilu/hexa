"""Package the GPUI Windows release, excluding review tools and synthetic vaults."""
from pathlib import Path
import hashlib
import json
import shutil
import tomllib
import zipfile
import sys
import os

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / 'Cargo.toml').read_text(encoding='utf-8'))['workspace']['package']['version']
dist = root / 'dist'
exe = dist / 'windows/Hexa.exe'
checks = root / 'artifacts/verification/release-artifacts.json'
licenses = dist / 'gpui-licenses'
licenses.mkdir(parents=True, exist_ok=True)
registry = Path(os.environ.get('CARGO_HOME', Path.home()/'.cargo')) / 'registry/src'
notices = [f'Hexa {version} — third-party notices', '',
           'Rust / GPUI Kit. License texts follow. The inventory includes build and development dependencies.',
           'Versioned original sources: https://crates.io/crates/<name>/<version>', '']
for pkg in tomllib.loads((root / 'Cargo.lock').read_text(encoding='utf-8'))['package']:
    if not pkg.get('source', '').startswith('registry+'):
        continue
    sources = list(registry.glob(f"*/{pkg['name']}-{pkg['version']}"))
    if not sources:
        continue
    source = sources[0]
    metadata = tomllib.loads((source / 'Cargo.toml').read_text(encoding='utf-8'))['package']
    notices.append(f"{pkg['name']} {pkg['version']}: {metadata.get('license', 'See license text')}")
    for file in source.iterdir():
        if file.is_file() and file.name.upper().startswith(('LICENSE', 'COPYING', 'NOTICE')):
            shutil.copy2(file, licenses / f"{pkg['name']}-{pkg['version']}-{file.name}")
(licenses / 'THIRD-PARTY-NOTICES.txt').write_text('\n'.join(notices), encoding='utf-8')
if '--notices-only' in sys.argv:
    print(licenses)
    raise SystemExit(0)
report = json.loads(checks.read_text(encoding='utf-8'))
assert report['versions']['windows'] == version
assert next(item for item in report['files'] if item['file'] == 'dist/windows/Hexa.exe')['sha256'] == hashlib.sha256(exe.read_bytes()).hexdigest()
output = dist / f'Hexa-Windows-{version}-x64.zip'
with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED, strict_timestamps=False) as archive:
    archive.write(exe, 'Hexa.exe')
    for name in ['README.md', 'README.zh-CN.md', 'README.ja.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md']:
        archive.write(root/name, name)
    archive.write(checks, 'checks/release-artifacts.json')
    for file in licenses.iterdir():
        archive.write(file, 'licenses/' + file.name)
with zipfile.ZipFile(output) as archive:
    assert archive.testzip() is None
    assert not any(name.endswith(('.pvault', '.jks', '.keystore', '.dpapi')) for name in archive.namelist())
print(json.dumps({'package': str(output), 'bytes': output.stat().st_size,
                  'sha256': hashlib.sha256(output.read_bytes()).hexdigest()}, ensure_ascii=False))
