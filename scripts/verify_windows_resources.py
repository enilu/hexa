"""Read PE resources without executing the app. Ensure every embedded icon matches source."""
from pathlib import Path
import ctypes
from ctypes import wintypes
import json
import struct

root = Path(__file__).resolve().parents[1]
exe = root / 'dist/windows/Hexa.exe'
ico = (root / 'apps/windows/resources/hexa.ico').read_bytes()
kernel = ctypes.WinDLL('kernel32', use_last_error=True)
kernel.LoadLibraryExW.argtypes = [wintypes.LPCWSTR, wintypes.HANDLE, wintypes.DWORD]
kernel.LoadLibraryExW.restype = wintypes.HMODULE
kernel.FindResourceW.argtypes = [wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p]
kernel.FindResourceW.restype = wintypes.HANDLE
kernel.SizeofResource.argtypes = [wintypes.HMODULE, wintypes.HANDLE]
kernel.SizeofResource.restype = wintypes.DWORD
kernel.LoadResource.argtypes = [wintypes.HMODULE, wintypes.HANDLE]
kernel.LoadResource.restype = wintypes.HANDLE
kernel.LockResource.argtypes = [wintypes.HANDLE]
kernel.LockResource.restype = ctypes.c_void_p
kernel.FreeLibrary.argtypes = [wintypes.HMODULE]
module = kernel.LoadLibraryExW(str(exe), None, 2)
assert module, ctypes.WinError(ctypes.get_last_error())
def resource(kind, number):
    ref = kernel.FindResourceW(module, number, kind)
    assert ref, f'Missing resource type={kind}, id={number}'
    return ctypes.string_at(kernel.LockResource(kernel.LoadResource(module, ref)), kernel.SizeofResource(module, ref))
try:
    group = resource(14, 1)  # GPUI explicitly loads icon resource ID 1.
    count = struct.unpack_from('<H', group, 4)[0]
    assert count == struct.unpack_from('<H', ico, 4)[0] == 9
    dimensions = []
    for index in range(count):
        source = struct.unpack_from('<BBBBHHII', ico, 6 + 16 * index)
        embedded = struct.unpack_from('<BBBBHHIH', group, 6 + 14 * index)
        # rc.exe normalizes an ICO's zero plane count to one.
        assert source[:4] == embedded[:4] and source[5:7] == embedded[5:7]
        assert resource(3, embedded[7]) == ico[source[7]:source[7]+source[6]], 'Embedded icon does not match current source'
        dimensions.append(source[0] or 256)
    version = resource(16, 1)
    assert 'Hexa（赫克萨）'.encode('utf-16-le') in version
    assert 'Hexa.exe'.encode('utf-16-le') in version
    print(json.dumps({'embedded_icon_sizes': dimensions, 'source_match': True, 'version_resource': True}))
finally:
    kernel.FreeLibrary(module)
