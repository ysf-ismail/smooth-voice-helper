# Writes THIRD-PARTY-LICENSES.txt: every library that is linked into smooth.exe and check-gemini.exe, with its version,
# licence and licence texts. Libraries of the build alone (procedural macros, build scripts) are not in either program.
# Usage, from anywhere: python tools/licences.py          (set CARGO and CARGO_HOME if yours are not the usual ones)
import io
import json
import os
import re
import subprocess
import sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGET = 'x86_64-pc-windows-gnu'
# The packages the two programs are built from. check-gemini.exe is an example of smooth-platform.
PROGRAMS = ('smooth-shell', 'smooth-platform')
cargo = os.environ.get('CARGO', 'cargo')


def run(*args):
    r = subprocess.run([cargo, *args], cwd=root, capture_output=True, text=True, encoding='utf-8')
    if r.returncode:
        sys.exit(r.stderr)
    return r.stdout


meta = json.loads(run('metadata', '--format-version', '1', '--locked', '--offline', '--filter-platform', TARGET))
packages = {(p['name'], p['version']): p for p in meta['packages']}
own = {p['name'] for p in meta['packages'] if p['source'] is None}

linked = set()
for program in PROGRAMS:
    tree = run('tree', '--locked', '--offline', '-p', program, '-e', 'normal', '--target', TARGET, '--prefix', 'depth', '--format', ' {p}')
    macros_at = None  # below a procedural macro nothing is linked
    for line in tree.splitlines():
        m = re.match(r'(\d+) (\S+) v(\S+)', line)
        if not m:
            continue
        depth, name, version = int(m[1]), m[2], m[3]
        if macros_at is not None and depth > macros_at:
            continue
        macros_at = None
        if any('proc-macro' in t['kind'] for t in packages[name, version]['targets']):
            macros_at = depth
        elif name not in own:
            linked.add((name, version))

NAMES = re.compile(r'^(licen[cs]e|copying|copyright|notice|unlicense)', re.I)
texts, entries, missing = {}, [], []
for name, version in sorted(linked):
    p = packages[name, version]
    folder = os.path.dirname(p['manifest_path'])
    files = sorted(f for f in os.listdir(folder) if NAMES.match(f) and os.path.isfile(os.path.join(folder, f)))
    numbers = []
    for f in files:
        with io.open(os.path.join(folder, f), encoding='utf-8-sig', errors='replace') as o:
            t = '\n'.join(l.rstrip() for l in o.read().splitlines()).strip('\n')
        numbers.append(texts.setdefault(t, len(texts) + 1))
    if not files:
        missing.append('%s %s' % (name, version))
    entries.append((name, version, p['license'] or 'see its files', p.get('repository') or '', sorted(set(numbers))))
if missing:
    sys.exit('no licence text for: ' + ', '.join(missing))

out = ['Third-party libraries in smooth.exe and check-gemini.exe', '',
       'These libraries are compiled into the two programs. Each entry names the licence and the texts further down that',
       'came with that library. The programs themselves are under GPL-3.0 (LICENSE); the parts in crates/motion,',
       'crates/shapes and crates/compose carry their own licence files.', '']
# What the GNU toolchain of Rust puts into every program, and the pictures of the orb. Their texts are in tools/licences.
kit = {}
for f in ('gcc-runtime-exception.txt', 'winpthreads.txt', 'ultron-notice.txt', 'ultron-license.txt'):
    with io.open(os.path.join(root, 'tools', 'licences', f), encoding='utf-8') as o:
        kit[f] = texts.setdefault('\n'.join(l.rstrip() for l in o.read().splitlines()).strip('\n'), len(texts) + 1)
plain = {k: next((n for t, n in texts.items() if t.lstrip().startswith(k)), None) for k in ('Permission is hereby granted', 'Apache License')}
if None in plain.values():
    sys.exit('no plain text of MIT or Apache-2.0 among the licences')
entries_of_the_kit = [
    'Rust standard library | MIT OR Apache-2.0, copyright The Rust Project Contributors | https://github.com/rust-lang/rust | text %d, %d' % (plain['Permission is hereby granted'], plain['Apache License']),
    'libgcc of GCC | GPL-3.0-or-later (LICENSE) with the GCC Runtime Library Exception | https://gcc.gnu.org | text %d' % kit['gcc-runtime-exception.txt'],
    'winpthreads of MinGW-w64 | MIT and BSD-3-Clause | https://www.mingw-w64.org | text %d' % kit['winpthreads.txt'],
    'start-up code of MinGW-w64 | COPYING.MinGW-w64-runtime.txt of its source | https://www.mingw-w64.org | not copied here', '']
for name, version, licence, repo, numbers in entries:
    out.append('%s %s | %s | %s | text %s' % (name, version, licence, repo, ', '.join(map(str, numbers))))
out += ['', 'What the tools that build them put into both programs:', ''] + entries_of_the_kit[:-1]
out += ['', 'Pictures in smooth.exe:', '',
        'the orb (crates/shell/orb/*.png), drawn with the neural orb of Ultron and changed, see THIRD-PARTY.md | Apache-2.0 | '
        'https://github.com/codeWithNitish01/OpenUltron | text %d, %d' % (kit['ultron-notice.txt'], kit['ultron-license.txt'])]
for t, n in sorted(texts.items(), key=lambda x: x[1]):
    out += ['', '=' * 100, 'Text %d' % n, '=' * 100, '', t]
with io.open(os.path.join(root, 'THIRD-PARTY-LICENSES.txt'), 'w', encoding='utf-8', newline='\n') as o:
    o.write('\n'.join(out) + '\n')
print('%d libraries, %d licence texts' % (len(entries), len(texts)))
