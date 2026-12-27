# Builds smooth.exe and check-gemini.exe the way the released ones are built, into dist/:
#     python -X utf8 tools/build.py          (add "test" to run all tests first)
# Needs Rust for the GNU target of Windows, and no tools of Microsoft:
#     rustup toolchain install 1.101.0-x86_64-pc-windows-gnu
# It builds two small helpers from tools/shim (why they are needed is written in them). One of them, ld.exe, has to stand
# in the folder gcc-ld of that toolchain, so this adds one file there.
# Set RUSTC and CARGO to use a toolchain that is not managed by rustup.
import os
import shutil
import subprocess
import sys

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__))).replace('\\', '/')
env = dict(os.environ, CARGO_TERM_COLOR='never')
env.setdefault('RUSTUP_TOOLCHAIN', '1.101.0-x86_64-pc-windows-gnu')
rustc, cargo = env.get('RUSTC', 'rustc'), env.get('CARGO', 'cargo')
sysroot = subprocess.run([rustc, '--print', 'sysroot'], env=env, capture_output=True, text=True, check=True).stdout.strip().replace('\\', '/')
gnu = sysroot + '/lib/rustlib/x86_64-pc-windows-gnu/bin/'
if not os.path.isfile(gnu + 'self-contained/x86_64-w64-mingw32-gcc.exe'):
    sys.exit('this is not a toolchain for x86_64-pc-windows-gnu: ' + sysroot)
env['PATH'] = os.pathsep.join(os.path.normpath(d) for d in (sysroot + '/bin', gnu + 'self-contained')) + os.pathsep + env['PATH']
env['SMOOTH_LLD_LINK'] = os.path.normpath(gnu + 'gcc-ld/lld-link.exe')

shim = root + '/target/shim'
os.makedirs(shim, exist_ok=True)
for source, made in (('dlltool.rs', shim + '/dlltool.exe'), ('ld.rs', gnu + 'gcc-ld/ld.exe')):
    if not os.path.isfile(made):
        flags = [] if source == 'dlltool.rs' else ['-Cdlltool=' + shim + '/dlltool.exe']
        subprocess.run([rustc, '--edition', '2021', '-O', *flags, root + '/tools/shim/' + source, '-o', made], env=env, cwd=shim, check=True)

# The folders of whoever builds it do not stand in the programs.
home = env.get('CARGO_HOME') or os.path.expanduser('~/.cargo')
flags = ['-Dwarnings', '-Cdlltool=' + shim + '/dlltool.exe', '-Clink-arg=-fuse-ld=lld', '-Clink-arg=-B' + gnu + 'gcc-ld']
flags += ['--remap-path-prefix=%s=%s' % (d, n) for d, n in ((home, 'cargo'), (os.path.normpath(home), 'cargo'), (root, 'smooth'), (os.path.normpath(root), 'smooth'))]
env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
env['CARGO_TARGET_DIR'] = root + '/target/public'


def run(*args):
    subprocess.run([cargo, *args, '--profile', 'fast', '--locked'], cwd=root, env=env, check=True)


if 'test' in sys.argv[1:]:
    run('test', '--workspace')
run('build', '-p', 'smooth-shell')
run('build', '-p', 'smooth-platform', '--example', 'gemini')

made, dist = root + '/target/public/fast', root + '/dist'
os.makedirs(dist, exist_ok=True)
shutil.copyfile(made + '/examples/gemini.exe', dist + '/check-gemini.exe')
shutil.copyfile(made + '/smooth.exe', dist + '/smooth.exe')
with open(root + '/Cargo.toml', encoding='utf-8') as o:
    version = next(l.split('"')[1] for l in o if l.startswith('version'))
subprocess.run([sys.executable, '-X', 'utf8', root + '/tools/resources.py', dist + '/smooth.exe', root + '/crates/shell/res', version], check=True)
for name in ('ears.py', 'speak.py'):
    # The program starts no other helper than the one it was built with.
    with open(root + '/ears/' + name, 'rb') as a, open(dist + '/smooth.exe', 'rb') as b:
        if a.read() not in b.read():
            sys.exit(name + ' is not the one this program was built with: build again')
    shutil.copyfile(root + '/ears/' + name, dist + '/' + name)
print('ready:', dist)
