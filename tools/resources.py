# Puts the icon, the manifest and the version text into smooth.exe, which winresource would do if windres were
# here. Usage: resources.py <exe> <res folder> <version a.b.c>
import ctypes
import struct
import sys
from ctypes import wintypes as w

k = ctypes.WinDLL('kernel32', use_last_error=True)
k.BeginUpdateResourceW.restype = w.HANDLE
k.BeginUpdateResourceW.argtypes = [w.LPCWSTR, w.BOOL]
k.UpdateResourceW.argtypes = [w.HANDLE, ctypes.c_void_p, ctypes.c_void_p, w.WORD, ctypes.c_char_p, w.DWORD]
k.EndUpdateResourceW.argtypes = [w.HANDLE, w.BOOL]
ICON, GROUP, VERSION, MANIFEST = 3, 14, 16, 24
exe, res, version = sys.argv[1:4]


def pad(b):
    return b + b'\0' * (-len(b) % 4)


def block(key, value=b'', kids=b'', text=False, length=None):
    head = key.encode('utf-16-le') + b'\0\0'
    body = pad(b'\0' * 6 + head)
    body += value
    if kids:
        body = pad(body) + kids
    n = length if length is not None else (len(value) // 2 if text else len(value))
    return struct.pack('<HHH', len(body), n, 1 if text else 0) + body[6:]


def join(parts):
    out = b''
    for p in parts:
        out = pad(out) + p
    return out


def version_info():
    a, b, c = (int(x) for x in version.split('.'))
    ms, ls = a << 16 | b, c << 16
    fixed = struct.pack('<13I', 0xFEEF04BD, 0x10000, ms, ls, ms, ls, 0x3F, 0, 0x40004, 1, 0, 0, 0)
    words = {'CompanyName': 'Own build', 'FileDescription': 'Smooth (own build)', 'ProductName': 'Smooth', 'InternalName': 'smooth', 'OriginalFilename': 'smooth.exe', 'FileVersion': version, 'ProductVersion': version, 'LegalCopyright': 'Smooth contributors, GPL-3.0'}
    strings = join([block(n, (v + '\0').encode('utf-16-le'), text=True) for n, v in words.items()])
    table = block('040904b0', kids=strings, text=True, length=0)
    info = block('StringFileInfo', kids=table, text=True, length=0)
    var = block('VarFileInfo', kids=block('Translation', struct.pack('<HH', 0x409, 0x4B0)), text=True, length=0)
    return block('VS_VERSION_INFO', fixed, join([info, var]))


ico = open(res + '/smooth.ico', 'rb').read()
_, kind, count = struct.unpack_from('<3H', ico)
assert kind == 1 and count
h = k.BeginUpdateResourceW(exe, False)
assert h, ctypes.get_last_error()


def put(kind, name, data):
    if not k.UpdateResourceW(h, kind, name, 0x409, data, len(data)):
        raise SystemExit('refused: %s %s, error %d' % (kind, name, ctypes.get_last_error()))


group = struct.pack('<3H', 0, 1, count)
for i in range(count):
    width, height, colours, _, planes, bits, size, at = struct.unpack_from('<4B2H2I', ico, 6 + 16 * i)
    put(ICON, i + 1, ico[at:at + size])
    group += struct.pack('<4B2HIH', width, height, colours, 0, planes, bits, size, i + 1)
put(GROUP, 1, group)
put(MANIFEST, 1, open(res + '/smooth.manifest', 'rb').read())
put(VERSION, 1, version_info())
if not k.EndUpdateResourceW(h, False):
    raise SystemExit('not written, error %d' % ctypes.get_last_error())
print('icon (%d sizes), manifest and version %s are in' % (count, version))
