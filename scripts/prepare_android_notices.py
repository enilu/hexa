"""Bundle locally available locked Rust licenses and the project dependency notice."""
from pathlib import Path
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
subprocess.run([sys.executable, str(root/'scripts/package_windows.py'), '--notices-only'], check=True)
destination = root/'apps/android/app/src/main/assets/licenses'
destination.mkdir(parents=True, exist_ok=True)
for source in (root/'dist/gpui-licenses').iterdir():
    if source.is_file():
        shutil.copy2(source, destination/source.name)
for name in ['LICENSE', 'THIRD_PARTY_NOTICES.md']:
    shutil.copy2(root/name, destination/name)
for source in (root/'third_party/licenses').iterdir():
    if source.is_file():
        shutil.copy2(source, destination/source.name)
print('Prepared Android dependency license assets')
