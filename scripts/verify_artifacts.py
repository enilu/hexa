"""Audit final app artifacts. No user vaults or signing secrets are read."""
from pathlib import Path
import argparse
import hashlib
import json
import os
import re
import struct
import subprocess
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT/'artifacts/verification'

def run(*arguments):
    return subprocess.check_output([str(v) for v in arguments], text=True, encoding='utf-8', errors='replace')

def pe_imports(path):
    data = path.read_bytes()
    assert data[:2] == b'MZ'
    pe = struct.unpack_from('<I', data, 0x3c)[0]
    assert data[pe:pe+4] == b'PE\0\0'
    count = struct.unpack_from('<H', data, pe+6)[0]
    optional_size = struct.unpack_from('<H', data, pe+20)[0]
    optional = pe+24
    assert struct.unpack_from('<H', data, optional)[0] == 0x20b, 'Expected x64 PE'
    imports_rva, imports_size = struct.unpack_from('<II', data, optional+120)
    assert 0 < imports_size < 1024*1024
    sections = []
    for index in range(count):
        offset = optional+optional_size+40*index
        virtual_size, address, raw_size, raw_offset = struct.unpack_from('<IIII', data, offset+8)
        sections.append((address, max(virtual_size, raw_size), raw_offset))
    def at(rva):
        for start, size, offset in sections:
            if start <= rva < start+size: return offset+rva-start
        raise ValueError('Invalid PE RVA')
    cursor = at(imports_rva)
    names = []
    for index in range(imports_size//20+1):
        descriptor = struct.unpack_from('<IIIII', data, cursor+20*index)
        if not any(descriptor): break
        offset = at(descriptor[3])
        end = data.index(b'\0', offset, offset+256)
        names.append(data[offset:end].decode('ascii'))
    assert names
    return names

def windows(report):
    exe = ROOT/'dist/windows/Hexa.exe'
    executable = exe.read_bytes()
    for marker in [b'synthetic record password', b'--review-dir', b'gpui-main.png']:
        assert marker not in executable, 'Development review code in production EXE'
    imports = pe_imports(exe)
    assert not any(name.lower() in {'winhttp.dll','wininet.dll','urlmon.dll'} or name.lower().startswith(('vcruntime','msvcp')) for name in imports)
    tree = run('cargo','tree','--locked','-p','hexa','--target','x86_64-pc-windows-msvc','-e','normal','--prefix','none')
    names = {line.split()[0] for line in tree.splitlines() if line.strip()}
    assert not names.intersection({'reqwest','gpui-shell','gpui-webview','quick-js','rquickjs','wry','tauri','isahc','ureq'})
    features = run('cargo','tree','--locked','-p','hexa','--target','x86_64-pc-windows-msvc','-e','normal,features')
    for disabled in ['gpui-kit feature "shell"','gpui-kit feature "native-http"','gpui-kit feature "test-support"','gpui-pre feature "test-support"']:
        assert disabled not in features, disabled
    (OUTPUT/'windows-dependencies.txt').write_text(tree, encoding='utf-8')
    (OUTPUT/'windows-features.txt').write_text(features, encoding='utf-8')
    report['checks']['windows_no_http_transport_js_webview_or_external_vc_runtime'] = True
    report['checks']['windows_no_debug_review_code_or_fixtures'] = True
    report['windows_imports'] = imports
    report['windows_offline_note'] = 'GPUI executor may import Winsock; the app uses an always-deny HTTP implementation and exposes no network features.'
    report['versions']['windows'] = tomllib.loads((ROOT/'Cargo.toml').read_text(encoding='utf-8'))['workspace']['package']['version']
    return exe

def android(report, apk, allow_unsigned):
    sdk = Path(os.environ.get('ANDROID_HOME', Path.home()/'AppData/Local/Android/Sdk'))
    tools = sdk/'build-tools/35.0.0'
    suffix = '.exe' if os.name == 'nt' else ''
    manifest = run(tools/('aapt'+suffix),'dump','xmltree',apk,'AndroidManifest.xml')
    permissions = run(tools/('aapt'+suffix),'dump','permissions',apk)
    badging = run(tools/('aapt'+suffix),'dump','badging',apk)
    assert "package: name='cn.enilu.hexa' " in badging, 'Unexpected release application ID'
    for name in ['INTERNET','ACCESS_NETWORK_STATE','ACCESS_WIFI_STATE']:
        assert 'android.permission.'+name not in permissions
    for name in ['InitializationProvider','EmojiCompatInitializer','InteropProbeActivity','PatternTestActivity']:
        assert name not in manifest
    assert 'android:debuggable' not in manifest or 'android:debuggable(0x0101000f)=(type 0x12)0x0' in manifest
    assert 'android:allowBackup(0x01010280)=(type 0x12)0x0' in manifest
    signature_valid = False
    signer = tools/('apksigner.bat' if os.name == 'nt' else 'apksigner')
    if not allow_unsigned:
        run(signer,'verify','--verbose',apk)
        signature_valid = True
    run(tools/('zipalign'+suffix),'-c','-P','16','4',apk)
    libraries = []
    with zipfile.ZipFile(apk) as archive:
        assert archive.testzip() is None
        assert not any(name.endswith('.pvault') for name in archive.namelist())
        for name in archive.namelist():
            if name.endswith('.dex'):
                dex = archive.read(name)
                for marker in [b'synthetic gesture master 123456', 'interop-test 主密码 123456'.encode('utf-8')]:
                    assert marker not in dex, 'Synthetic test code in production APK'
            if not name.endswith('.so'): continue
            data = archive.read(name)
            assert data[:6] == b'\x7fELF\x02\x01'
            offset = struct.unpack_from('<Q',data,32)[0]
            stride, count = struct.unpack_from('<HH',data,54)
            alignments = [struct.unpack_from('<Q',data,offset+i*stride+48)[0] for i in range(count) if struct.unpack_from('<I',data,offset+i*stride)[0] == 1]
            assert alignments and min(alignments) >= 16384
            libraries.append({'name': name, 'alignment': min(alignments)})
    assert any('/arm64-v8a/' in entry['name'] for entry in libraries)
    assert any('/x86_64/' in entry['name'] for entry in libraries)
    report['checks'].update(android_no_network_permissions=True, android_backup_disabled=True, android_release_only=True,
                            android_application_id_hexa=True,
                            android_no_downloadable_font_initializer=True, android_no_debug_fixtures=True,
                            android_signature_verified=signature_valid, apk_and_elf_16k_alignment=True)
    report['libraries'] = libraries
    report['versions']['android'] = re.search(r"versionName='([^']+)'",badging).group(1)
    return apk

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--platform', choices=['all','windows','android'], default='all')
    parser.add_argument('--apk', type=Path, default=ROOT/'dist/android/Hexa.apk')
    parser.add_argument('--allow-unsigned', action='store_true', help='CI-only audit of an unsigned release; does not claim signature verification')
    args = parser.parse_args()
    OUTPUT.mkdir(parents=True, exist_ok=True)
    report = {'versions':{}, 'checks':{}, 'files':[]}
    files = []
    if args.platform in ['all','windows']: files.append(windows(report))
    if args.platform in ['all','android']: files.append(android(report,args.apk.resolve(),args.allow_unsigned))
    report['files'] = [{'file': str(path.relative_to(ROOT)).replace('\\','/'), 'size': path.stat().st_size,
                        'sha256': hashlib.sha256(path.read_bytes()).hexdigest()} for path in files]
    (OUTPUT/'release-artifacts.json').write_text(json.dumps(report,ensure_ascii=False,indent=2), encoding='utf-8')
    print(json.dumps(report,ensure_ascii=False,indent=2))

if __name__ == '__main__': main()
