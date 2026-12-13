"""Check the publishable source inventory, documentation links and offline manifest."""
from pathlib import Path
import json
import re
import subprocess
import tomllib
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]

def main():
    files = subprocess.check_output(
        ['git', 'ls-files', '--cached', '--others', '--exclude-standard', '-z'], cwd=ROOT
    ).decode('utf-8').split('\0')
    files = sorted(set(f for f in files if f))
    allowed = {
        'tests/fixtures/windows.pvault', 'tests/fixtures/android-roundtrip.pvault',
        'apps/android/app/src/debug/assets/windows.pvault',
        'apps/android/app/src/androidTest/assets/windows.pvault',
    }
    errors = []
    locale_keys = set(json.loads((ROOT/'locales/en.json').read_text(encoding='utf-8')))
    for name in files:
        p = ROOT / name
        if not p.is_file():
            continue
        if p.suffix.lower() in {'.jks', '.keystore', '.dpapi', '.p12', '.pem', '.key', '.apk', '.exe', '.so', '.dll'}:
            errors.append(f'Private/generated artifact in source inventory: {name}')
        if p.suffix == '.pvault' and name not in allowed:
            errors.append(f'Undocumented vault fixture: {name}')
        if name.endswith('local.properties') or name.startswith(('dist/', 'target/', 'artifacts/', 'vendor/')):
            errors.append(f'Local output in source inventory: {name}')
        if p.suffix == '.md':
            for link in re.findall(r'\]\(([^)]+)\)', p.read_text(encoding='utf-8')):
                link = link.split('#', 1)[0].split(' "', 1)[0]
                if link and not re.match(r'[a-z]+:', link) and not (p.parent / link).exists():
                    errors.append(f'Broken link in {name}: {link}')
        if p.suffix in {'.rs', '.kt'}:
            for key in re.findall(r'\b(?:tr|tx)\(\s*"([^"]+)"', p.read_text(encoding='utf-8')):
                if key not in locale_keys:
                    errors.append(f'Unknown translation key in {name}: {key}')
    ns = '{http://schemas.android.com/apk/res/android}'
    manifest = ET.parse(ROOT/'apps/android/app/src/main/AndroidManifest.xml').getroot()
    for permission in manifest.findall('uses-permission'):
        if permission.get(ns+'name', '').endswith(('INTERNET', 'ACCESS_NETWORK_STATE', 'ACCESS_WIFI_STATE')):
            errors.append('Android network permission is forbidden')
    if manifest.find('application').get(ns+'allowBackup') != 'false':
        errors.append('Android backup must remain disabled')
    cargo = tomllib.loads((ROOT/'Cargo.toml').read_text(encoding='utf-8'))
    version = cargo['workspace']['package']['version']
    gradle = (ROOT/'apps/android/app/build.gradle.kts').read_text(encoding='utf-8')
    installer = (ROOT/'installer/windows/Hexa.iss').read_text(encoding='utf-8')
    if 'namespace = "cn.enilu.hexa"' not in gradle or 'applicationId = "cn.enilu.hexa"' not in gradle:
        errors.append('Android source namespace and application ID must use the Hexa identity')
    if '#define AppIdentity "Hexa.PersonalVault"' not in installer:
        errors.append('Windows installer must use the Hexa application identity')
    if f'versionName = "{version}"' not in gradle or f'#define AppVersion "{version}"' not in installer:
        errors.append('Windows, Android and installer versions differ')
    for readme in ['README.md', 'README.zh-CN.md', 'README.ja.md']:
        if not (ROOT/readme).is_file():
            errors.append(f'Missing {readme}')
    if errors:
        raise SystemExit('\n'.join(errors))
    print(f'PASS: {len(files)} source files; documentation links, fixture inventory, versions and offline manifest')

if __name__ == '__main__':
    main()
