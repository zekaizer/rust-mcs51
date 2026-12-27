"""The collections of rust-lang/rust: tests of `core` and run-pass programs of the compiler.

Both build against support/std.rs, the same sources for this computer and for the 8051. What does not compile or does not
pass here says nothing about the 8051 and is n/a; the message of rustc gives the reason.
"""
import json, os, pathlib, re, shlex, shutil, subprocess, sys

import run
import rust_items
from run import BuildError, tool
from suites import SUPPORT, cause_of, on_target, support_objects

ENV = {**os.environ, 'RUSTC_BOOTSTRAP': '1', 'RUSTC_ICE': '0'}
SYSROOT = pathlib.Path(run.RUSTC).parent.parent / 'lib/rustlib'
# How each side is built. A test runs twice on the 8051: as a release build, where much of a small test is computed by the
# compiler, and as a debug build (NAME@0), where the backend gets all of it.
SIDES = {
    'host': ['-Copt-level=0'],
    'z': ['--target=mcs51-unknown-none', '-Copt-level=z'],
    '0': ['--target=mcs51-unknown-none', '-Copt-level=0'],
}
LTO = {'z': [], '0': ['--lto-O0']}

# Message of rustc -> why a test cannot run on an 8051 with support/std.rs.
REASONS = [
    (r'\b(Box|Vec|String|Rc|Arc|Cow|ToOwned|BTreeMap|BTreeSet|HashMap|HashSet|VecDeque|LinkedList|BinaryHeap|ToString|'
     r'to_owned|to_string|to_vec|into_vec|vec|format|alloc|boxed|collections|rc|string|borrow|into_boxed_slice|concat|join|'
     r'RandomState|repeat|to_uppercase|to_lowercase|to_ascii_uppercase|to_ascii_lowercase|sort|sort_by|sort_by_key|'
     r'sort_by_cached_key|LazyLock|HashExt|DefaultHasher)`', 'needs an allocator'),
    (r'\b(thread|mpsc|Mutex|RwLock|Condvar|Barrier|Once|OnceLock|thread_local|LocalKey)`', 'needs threads'),
    (r'\b(env|fs|io|net|os|path|Path|PathBuf|OsString|OsStr|Command|Instant|SystemTime|sys|stdin|stdout|stderr|Write)`',
     'needs an operating system'),
    (r'\b(catch_unwind|resume_unwind|panic_any|set_hook|take_hook|AssertUnwindSafe|UnwindSafe|RefUnwindSafe|panicking|'
     r'backtrace|Backtrace)`', 'needs unwinding'),
    (r'\b(rand|rand_xorshift|test_rng|libc|test)`', 'needs another crate'),
    (r'\bAtomic|\batomic', 'needs atomic operations'),
    (r'literal out of range for `[iu]size`|overflow.*[iu]size|too big for the (target|current) architecture|'
     r'cannot transmute between types of different sizes', 'needs more than 16 bits in usize'),
    (r'evaluation (of .*)?(panicked|failed)|this operation will panic|E0080', 'fails at compile time with a 16-bit usize'),
    (r'numeric type `\{integer\}` E0689', 'needs an allocator'),    # follows from a Vec that does not exist
    (r'numeric type `\{float\}` E0689|no (method|function|associated function).* named .*`f(16|32|64|128)`',
     'needs the mathematical functions of std'),
    (r'`asm!`|inline assembly|register class|invalid register|invalid instruction mnemonic', 'assembly of another processor'),
    (r'is not a supported ABI for the current target|is only supported on x86', 'a calling convention of another processor'),
    (r'link with|linking with|native static library', 'needs a library of this computer'),
]
# Of the 8051 side only, after the same source has compiled here.
MISSING = re.compile(r'E0425|E0412|E0433|E0432|E0601|E0046')


def reason(message):
    # first, since it has the name of the function in it
    if 'cannot be `extern' in message:
        return 'a type that has no place in the convention of SDCC'
    for pattern, why in REASONS:
        if re.search(pattern, message):
            return why
    return cause_of(message)


def rustc(args, cwd, timeout=300):
    """The errors as (message, spans), innermost span first; empty when the build succeeds."""
    try:
        r = subprocess.run([run.RUSTC, '-Zunstable-options', '-Awarnings', '--error-format=json', '-Cpanic=abort',
                            '-Ccodegen-units=1', *map(str, args)], cwd=cwd, env=ENV, capture_output=True, text=True,
                           errors='replace', timeout=timeout)
    except subprocess.TimeoutExpired:
        return [('rustc: no end', [])]
    if r.returncode == 0:
        return []
    errors = []
    for line in r.stderr.splitlines():
        d = json.loads(line) if line.startswith('{') else {}
        if d.get('level', '').startswith('error') and not d['message'].startswith('aborting due to'):
            spans = []
            for s in sorted(d['spans'], key=lambda s: not s['is_primary']):
                while s:
                    spans.append((s['file_name'], s['line_start']))
                    s = (s['expansion'] or {}).get('span')
            code = (d['code'] or {}).get('code', '')
            label = ' '.join(s['label'] or '' for s in d['spans'] if s['is_primary'])
            errors.append((f'{d["message"]} {label} {code}'.strip(), spans))
    return errors or [('rustc: ' + (r.stderr.strip().splitlines() or ['no message'])[0][:200], [])]


class Rust:
    def __init__(self, source, recorded, ram):
        self.source, self.recorded, self.ram = source, recorded, ram

    def prepare(self, work):
        """The stand-in std for both sides, the start-up code and `core`."""
        for side in SIDES:
            (work / side).mkdir()
        steps = [(['--edition=2024', '--crate-type=proc-macro', '--crate-name=external_test_macros',
                   SUPPORT / 'test_macros.rs', '--out-dir=host'])]
        for side, flags in SIDES.items():
            steps.append(['--edition=2024', '--crate-type=rlib', '--crate-name=std', *flags,
                          '--extern=external_test_macros=host/libexternal_test_macros.so', SUPPORT / 'std.rs',
                          f'--out-dir={side}'])
        for step in steps:
            if errors := rustc(step, work):
                raise SystemExit(f'support/std.rs: {errors[0]}')
        core = lambda triple, name: next((SYSROOT / triple / 'lib').glob(f'lib{name}-*.rlib'))
        self.host_libs = [work / 'host/libstd.rlib', *(core('x86_64-unknown-linux-gnu', n)
                                                       for n in ('core', 'compiler_builtins'))]
        # compiler_builtins is left out: the linker keeps its functions on f64, such as ldexp, when code that nobody calls
        # mentions them, and the backend refuses f64.
        self.target_libs = [core('mcs51-unknown-none', 'core'), run.runtime()]
        self.start = support_objects(work, self.ram)
        self.work = work

    @staticmethod
    def group(name):
        """Tests with the same group are together in the sample or not."""
        return name

    def flags(self, side):
        return [*SIDES[side], f'--extern=std={self.work}/{side}/libstd.rlib',
                f'-L{self.work}/host']


def on_host(cmd, cwd):
    """'' when the run comes to its end here."""
    try:
        r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, errors='replace', timeout=20)
    except subprocess.TimeoutExpired:
        return 'no end'
    last = r.stdout.splitlines()[-1:] or [f'signal or exit {r.returncode}']
    return '' if last[0] in ('E 0', 'X 0') else last[0]


def merge(parts):
    return {k: v for part in parts for k, v in part.items()}


class Ui(Rust):
    """Programs of tests/ui marked run-pass. NAME is the path below tests/ui, with #REVISION if there are any."""

    def discover(self, work, pool, only):
        self.prepare(work)
        names = []
        for path in sorted((self.source / 'tests/ui').rglob('*.rs')):
            text = path.read_text(errors='replace')
            if not re.search(r'(?m)^//@.*\brun-pass\b', text):
                continue
            name = str(path.relative_to(self.source / 'tests/ui'))
            revisions = re.search(r'(?m)^//@ ?revisions: *(.*)', text)
            for r in revisions[1].split() if revisions else [None]:
                if self.directives(text, r, 'run-pass'):
                    names.append(name + (f'#{r}' if r else ''))
        names = [n for n in names if not only or re.search(only, n)]
        return merge(pool.map(lambda t: self.test(t[0], t[1], True), enumerate(names)))

    def run(self, work, pool, names):
        self.prepare(work)
        return merge(pool.map(lambda t: self.test(t[0], t[1], False), enumerate(names)))

    @staticmethod
    def directives(text, revision, name):
        found = re.findall(r'(?m)^//@ *(?:\[([^]]*)\])? *' + name + r'\b(?:[:=] *(.*))?', text)
        return [value.strip() for r, value in found if not r or revision in re.split(r'[, ]+', r)]

    def options(self, path, revision):
        text = path.read_text(errors='replace')
        if other := re.search(r'(?m)^//@ *only-(?!16bit)(\S+)', text):
            raise BuildError(f'only for {other[1]}')
        edition = (self.directives(text, revision, 'edition') or ['2015'])[-1].split('..')[0] or '2015'
        flags = [f'--edition={edition}', *(['--cfg', revision.replace('-', '_')] if revision else [])]
        for f in self.directives(text, revision, 'compile-flags'):
            flags += shlex.split(f)
        return text, flags

    def auxiliary(self, path, revision, work, side):
        """Builds the crates that a test names, below work/SIDE, and returns what rustc needs to find them."""
        text = path.read_text(errors='replace')
        for kind in ('aux-build', 'aux-crate', 'proc-macro'):
            for value in self.directives(text, revision, kind):
                base = path.parent if path.parent.name == 'auxiliary' else path.parent / 'auxiliary'
                aux = base / value.split('=')[-1].split(':')[-1]
                if not aux.exists():
                    raise BuildError(f'{value} is missing')
                _, flags = self.options(aux, revision)
                nested = self.auxiliary(aux, revision, work, side)
                macro = kind == 'proc-macro' or 'proc_macro' in aux.read_text(errors='replace')
                kinds = ['--crate-type=proc-macro'] if macro else ['--crate-type=rlib', *self.flags(side)]
                if errors := rustc([*flags, *nested, *kinds, aux, f'--out-dir={side}'], work):
                    raise BuildError(errors[0][0])
        return [f'-L{side}']

    def host(self, path, revision, work):
        """Why the test is n/a, or ''."""
        (work / 'host').mkdir(parents=True)
        _, flags = self.options(path, revision)
        flags = [*flags, *self.auxiliary(path, revision, work, 'host'), *self.flags('host'), '--crate-name=t']
        if errors := rustc([*flags, path, '-o', 'host/t'], work):
            return reason(errors[0][0])
        end = on_host([work / 'host/t'], work)
        return end and f'does not pass on this computer: {end}'

    def target(self, path, revision, work, side):
        (work / side).mkdir(parents=True)
        _, flags = self.options(path, revision)
        flags = [*flags, *self.auxiliary(path, revision, work, side), *self.flags(side), '--crate-name=t']
        if errors := rustc([*flags, path, '--emit=obj', '-o', 't.o'], work):
            why = reason(errors[0][0])
            if MISSING.search(errors[0][0]):
                return 'n/a', 'has no code for a pointer of 16 bits'
            return ('n/a' if why in [w for _, w in REASONS] else 'reject'), why
        return on_target(work, [*self.start, 't.o', *(work / side).glob('*.rlib'), self.work / side / 'libstd.rlib',
                                *self.target_libs], 'main', self.ram, LTO[side])

    def test(self, number, name, with_host):
        """The outcomes as {name: (state, cause)}."""
        name, _, side = name.partition('@')
        file, _, revision = name.partition('#')
        path, work = self.source / 'tests/ui' / file, self.work / f'{number:05}'
        try:
            if with_host and (why := self.host(path, revision, work)):
                return {name: ('n/a', why)}
            return {name + ('@0' if s == '0' else ''): self.target(path, revision, work / s, s)
                    for s in (LTO if with_host else [side or 'z'])}
        except BuildError as e:
            return {name: ('n/a', reason(str(e)))}
        finally:
            if not os.environ.get('KEEP'):
                shutil.rmtree(work, ignore_errors=True)


class Core(Rust):
    """library/coretests, one crate for each module of lib.rs, one image for each #[test].

    A test is named by its path. A function or item that does not compile is blanked out of the copy that is built and
    recorded as FILE:LINE:ITEM, n/a.
    """

    @staticmethod
    def group(name):
        """A module: rustc needs longer for it than the simulator for its tests."""
        return name.split('::')[0]

    def discover(self, work, pool, only):
        self.prepare(work)
        return self.each(pool, [m for m in self.modules() if not only or re.search(only, m)], None)

    def run(self, work, pool, names):
        self.prepare(work)
        chosen = {}
        for n in names:
            chosen.setdefault(n.split('::')[0], []).append(n)
        return self.each(pool, chosen, chosen)

    def modules(self):
        return re.findall(r'(?m)^mod (\w+);$', (self.source / 'library/coretests/tests/lib.rs').read_text())

    def each(self, pool, modules, chosen):
        jobs = [pool.submit(self.build, m, chosen is None) for m in modules]
        tests, results = [], {}
        for m, job in zip(modules, jobs):
            names, found = job.result()
            results |= found
            if chosen:
                sides = {n: ['z', '0'][n.endswith('@0')] for n in chosen[m]}
                tests += [(m, n.removesuffix('@0'), s) for n, s in sides.items()]
            else:
                tests += [(m, n, s) for n in names for s in LTO]
        return results | merge(pool.map(self.one, tests))

    def build(self, module, with_host):
        """Compiles one module for the 8051. The names of its tests, and what is n/a in it."""
        work = self.work / module
        shutil.copytree(self.source / 'library/coretests/tests', work / 'src')
        for side in SIDES:
            (work / side).mkdir()
        root = re.sub(r'(?m)^mod (\w+);$', lambda m: m[0] if m[1] == module else '', (work / 'src/lib.rs').read_text())
        root = root[:root.index('/// Copied from `std::test_helpers')]
        for side in SIDES:
            (work / f'src/{side}.rs').write_text(root)
        crate = lambda side, *output: ['--edition=2024', '--crate-name=coretests', '--crate-type=rlib',
                                       f'src/{side}.rs', *self.flags(side), *output]
        dropped = {}
        if with_host:
            # metadata first: it is quick and finds all but the errors in constants of functions that are used
            for side, output in (('host', ['--emit=metadata', '--out-dir=host']), ('z', ['--emit=metadata', '--out-dir=z']),
                                 *((s, ['--emit=obj', '-o', f'{s}/t.o']) for s in ('z', '0', 'host'))):
                if stuck := self.reduce(work, crate(side, *output), dropped):
                    return [], {module: ('n/a', stuck)}
            tool(['cc', '-shared', '-o', 'host/t.so', 'host/t.o', *self.host_libs, '-Wl,--gc-sections'], work)
        else:
            for name, state in self.recorded.states.items():
                if state == 'n/a' and (m := re.fullmatch(r'([\w/]+\.rs):(\d+):\S+', name)):
                    if re.split(r'[/.]', m[1])[0] == module:
                        self.drop(work / 'src' / m[1], int(m[2]))
            for side in LTO:
                if errors := self.compile(work, crate(side, '--emit=obj', '-o', f'{side}/t.o')):
                    raise SystemExit(f'{module}: {errors[0]}; see corpus/suites.py --update rust-core')
        names = re.findall(r'(?m) T (?:test|panics):coretests::(\S+)$',
                           tool([run.BIN / 'llvm-nm', 'z/t.o'], work))
        if with_host:
            loader = 'import ctypes, sys; l = ctypes.CDLL(sys.argv[1]); l[sys.argv[2]](); l.external_end()'
            passing = []
            here = set(tool(['nm', '-D', '--defined-only', '-j', 'host/t.so'], work).split())
            for n in names:
                symbol = self.symbol(work, n, 'z')
                if symbol not in here:      # behind a cfg for 16 bits
                    passing.append(n)
                    continue
                end = on_host([sys.executable, '-I', '-c', loader, work / 'host/t.so', symbol], work)
                if symbol.startswith('panics:'):
                    end = '' if end[:1] in ('A', 'P') and end else 'does not panic'
                if end:
                    dropped[n] = ('n/a', f'does not pass on this computer: {end}')
                else:
                    passing.append(n)
            names = passing
        return names, dropped

    def symbol(self, work, name, side):
        """The function of a test. Some tests panic only with the overflow checks of -O0."""
        symbols = tool([run.BIN / 'llvm-nm', '--defined-only', '--just-symbol-name', f'{side}/t.o'], work).split()
        return next(s for s in (f'test:coretests::{name}', f'panics:coretests::{name}') if s in symbols)

    @staticmethod
    def drop(path, line):
        text = path.read_text()
        start, end, name = rust_items.item_at(text, line)
        path.write_text(rust_items.blank(text, start, end))
        return text.count('\n', 0, start) + 1, name

    @staticmethod
    def compile(work, command):
        """rustc without the features of lib.rs that this side does not know."""
        while True:
            errors = rustc(command, work)
            unknown = [spans[0] for message, spans in errors if message.endswith('E0635')]
            if not unknown:
                return errors
            for file, line in unknown:
                lines = (work / file).read_text().split('\n')
                lines[line - 1] = ''
                (work / file).write_text('\n'.join(lines))

    def reduce(self, work, command, dropped):
        """Blanks out what does not compile, until the rest does. Returns why it cannot, or None."""
        for _ in range(60):
            errors = self.compile(work, command)
            if not errors:
                return None
            targets = {}
            for message, spans in errors:
                here = [(f, n) for f, n in spans if f.startswith('src/') and f[4:-3] not in SIDES]
                # An error in the expansion of a macro belongs to the place that uses it, unless it lies in a function that
                # the macro defines.
                place = next((h for h in here if not rust_items.in_macro((work / h[0]).read_text(), h[1])), here and here[0])
                if place:
                    targets.setdefault(place, (reason(message), message))
            if not targets:
                return reason(errors[0][0])
            for (file, line), (why, message) in sorted(targets.items(), reverse=True):
                if dropped and MISSING.search(message) and why not in [w for _, w in REASONS]:
                    why = 'uses an item that is n/a'
                path = work / file
                if not path.read_text().splitlines()[line - 1].strip():
                    continue    # gone with another error of the same item
                start, name = self.drop(path, line)
                dropped[f'{path.relative_to(work / "src")}:{start}:{name}'] = ('n/a', why)
        return 'does not compile after 60 rounds'

    def one(self, job):
        module, name, side = job
        full = name + ('@0' if side == '0' else '')
        symbol = self.symbol(self.work / module, name, side)
        work = self.work / re.sub(r'\W', '_', full)
        work.mkdir()
        try:
            return {full: on_target(work, [*self.start, self.work / module / side / 't.o', self.work / side / 'libstd.rlib',
                                           *self.target_libs], symbol, self.ram, LTO[side], symbol.startswith('panics:'))}
        finally:
            if not os.environ.get('KEEP'):
                shutil.rmtree(work, ignore_errors=True)


SUITES = {'rust-core': Core, 'rust-ui': Ui}
