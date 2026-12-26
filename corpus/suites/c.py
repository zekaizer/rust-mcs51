"""The collections written in C.

A test passes when main returns 0 or calls exit(0), and prints what it should where the collection says so. The front end
is a stock clang for msp430, a target with a 16-bit int as well, as in run.py. The backend gets a test and support/libc.c
as one module, because the memory of a plain pointer is a matter of the whole program. Every test must also pass on this
computer or, where the size of int matters, in the interpreter of LLVM: its verdict on the same IR decides between fail
and n/a.
"""
import itertools, os, pathlib, re, shutil, signal, subprocess

import run
from run import BIN, BuildError, tool
from suites import SUPPORT, cause_of, execute, interpret, judge, link, support_objects

FRONT = [run.CLANG, '--target=msp430-none-elf', '-nostdlibinc', '-isystem', SUPPORT / 'include', '-w',
         '-fpack-struct=1']     # mcs51 aligns nothing, see run.py
NO_CALL = 'calls nothing of compiler_builtins'
LEVELS = {'z': ('-Oz', '2'), '0': ('-O0', '0')}
# Functions of support/libc.c with variable arguments, and how many of their arguments are not.
FIXED = {'printf': 1, 'fprintf': 2, 'sprintf': 2, 'snprintf': 3, '__printf': 1}
SDCC = ['sdcc', '-mmcs51', '--model-large', '--std-c11']


def fold(text):
    """The hash and length that putchar of support/libc.c keeps of an output."""
    h = 0
    for c in text:
        h = (h << 5 | h >> 11) & 0xffff ^ c
    return h, len(text) & 0xffff


def split(text):
    """The arguments of a call, and what comes behind its last bracket."""
    parts, depth, start = [], 0, 0
    for i, c in enumerate(text):
        if depth == 0 and c in ',)':
            parts.append(text[start:i].strip())
            start = i + 1
            if c == ')':
                return parts, text[start:]
        depth += (c in '([{<') - (c in ')]}>')


def without_varargs(ir):
    """Calls to the functions of FIXED leave their variable arguments in support/libc.c instead."""
    def change(m):
        name, indent = m['name'], re.match(' *', m[0])[0]
        values, rest = split(m['args'])
        format_ = re.search(re.escape(values[FIXED[name] - 1].split()[-1]) + r' = .* c"(.*)"', ir)
        no_text = '%p' in (format_[1] if format_ else '')     # but the address of an object
        lines, at, pointers = [], 0, 0
        for v in values[FIXED[name]:]:
            type_, value = re.fullmatch(r'(\S+) (?:(?:noundef|nonnull|signext|zeroext|[a-z_]+\([^()]*(?:\([^()]*\))?[^()]*\)|'
                                        r'align \d+) )*(.*)', v).groups()
            if type_ == 'ptr':
                lines.append(f'{indent}store ptr {value}, ptr getelementptr (ptr, ptr @__addresses, i16 {pointers})')
                pointers += 1
                if not no_text:
                    text = f'%__text.{m.start()}.{at}'
                    lines.append(f'{indent}{text} = call ptr @__text(ptr {value})')
                    value = text
            if type_ != 'double':   # nothing here prints them, and all operations on them are refused
                lines.append(f'{indent}store {type_} {value}, ptr getelementptr (i8, ptr @__arguments, i16 {at})')
            at += {'ptr': 2, 'double': 8, 'float': 4}.get(type_) or (int(type_[1:]) + 7) // 8
        return '\n'.join([*lines, f'{m["head"]} @{name}({", ".join(values[:FIXED[name]])}){rest}'])

    names = '|'.join(FIXED)
    if not re.search(rf'(?m)^declare .*@(?:{names})\(', ir):
        return ir
    ir = re.sub(r'(?m)^(?P<head> *(?:%\S+ = )?(?:tail |notail )?call [^@\n]*?)(?: \([^()]*\))? '
                rf'@(?P<name>{names})\((?P<args>.*)$', change, ir)
    ir = re.sub(rf'(?m)^(declare .*@(?:{names})\()(.*?)(?:, )?\.\.\.\)', r'\1\2)', ir)
    if re.search(rf'(?m)^(?!declare|.*call [^@\n]*@(?:{names})\().*@(?:{names})\b', ir):
        raise BuildError('variable arguments: the address of printf')
    return ir + ('\n@__arguments = external global [96 x i8]\n@__addresses = external global [16 x ptr]\n'
                 'declare ptr @__text(ptr)\n')


def simulate(work, halt):
    """Runs an image of SDCC until `halt`: the 256 bytes of its report, and what went wrong."""
    cmds = f'break 0x{halt:04x}\nrun\ndump xram 0x7c00 0x7cff\nquit\n'
    r = subprocess.run(['prlimit', '--cpu=20:21', 's51', '-t', '8052', 't.ihx'], cwd=work, input=cmds, text=True,
                       capture_output=True, errors='replace')
    log = r.stdout
    if r.returncode == -signal.SIGXCPU:
        return b'', 'does not halt in 20 s'
    if not re.search(r'(?m)^Stop at .*Breakpoint', log):
        return b'', 'does not reach halt'
    return bytes(int(b, 16) for m in re.findall(r'(?m)^0x7c[0-9a-f]{2} {5,}((?:[0-9a-f]{2} ){8})', log) for b in m.split()), ''


class C:
    std = ['-std=gnu17', '-std=gnu89']     # the first one that compiles

    def __init__(self, source, recorded, ram):
        self.source, self.recorded, self.ram = source, recorded, ram

    # What a collection defines ------------------------------------------------------------------------------------

    def names(self):
        """Every test of the collection."""
        raise NotImplementedError

    def get(self, name, work):
        """The C file of a test, options for the compiler, and the expected output or None. BuildError: n/a."""
        raise NotImplementedError

    @staticmethod
    def group(name):
        """Tests with the same group are together in the sample or not."""
        return name

    def modules(self, work, side):
        """More IR that the test needs."""
        return []

    # ----------------------------------------------------------------------------------------------------------------

    def prepare(self, work):
        self.work = work
        self.start = support_objects(work, self.ram)
        for side in LEVELS:
            (work / side).mkdir()
            self.front(work / side, SUPPORT / 'libc.c', ['-std=gnu17', '-fno-builtin'], side)
        self.front(work, SUPPORT / 'libc.c', ['-std=gnu17', '-fno-builtin', '-DINTERPRET'], 'z')

    def front(self, work, source, options, side):
        """work/t.ll of a C file."""
        tool([*FRONT, LEVELS[side][0], *options, '-S', '-emit-llvm', source, '-o', 'm.ll'], work)
        # Renamed here and not with -D: only a function called main returns 0 at its end without saying so.
        (work / 't.ll').write_text(re.sub(r'@main\b', '@test_main', run.retarget((work / 'm.ll').read_text())))

    def discover(self, work, pool, only):
        self.prepare(work)
        names = [n for n in self.names() if not only or re.search(only, n)]
        parts = pool.map(lambda t: self.guarded(t[0], t[1], self.both), enumerate(names))
        return {k: v for p in parts for k, v in p.items()}

    def run(self, work, pool, names):
        self.prepare(work)
        parts = pool.map(lambda t: self.guarded(t[0], t[1], self.single), enumerate(names))
        return {k: v for p in parts for k, v in p.items()}

    def guarded(self, number, name, what):
        work = self.work / f'{number:05}'
        work.mkdir()
        try:
            return what(name, work)
        finally:
            if not os.environ.get('KEEP'):
                shutil.rmtree(work, ignore_errors=True)

    def both(self, name, work):
        try:
            source, options, expected = self.get(name, work)
        except BuildError as e:
            return {name: ('n/a', str(e))}
        here = self.on_host(source, options, expected, work)
        results = {}
        for side in LEVELS:
            (work / side).mkdir()
            results[side] = self.target(source, options, expected, work / side, side, here)
        return {name + ('@0' if side == '0' else ''): r for side, r in results.items()}

    def single(self, name, work):
        base, _, side = name.partition('@')
        try:
            source, options, expected = self.get(base, work)
        except BuildError as e:
            return {name: ('n/a', str(e))}
        return {name: self.target(source, options, expected, work, side or 'z')}

    def reference(self, work, pool, names):
        """The tests compiled by SDCC, with the same support/libc.c and simulator: checks this harness, not the 8051."""
        self.work = work
        for name, options in (('libc.rel', []), ('libc0.rel', ['-DNO_RESULT'])):
            tool([*SDCC, *options, '-c', SUPPORT / 'libc.c', '-o', name], work)
        parts = pool.map(lambda t: self.guarded(t[0], t[1], self.with_sdcc), enumerate(names))
        return {k: v for p in parts for k, v in p.items()}

    def with_sdcc(self, name, work):
        source, options, expected = self.get(name, work)
        options = [o for o in options if not str(o).startswith(('-std', '-f'))]
        cmd = [*SDCC, '-Dmain=test_main', '-I', SUPPORT / 'include', *options, '-c', source, '-o', 't.rel']
        try:
            r = subprocess.run(list(map(str, cmd)), cwd=work, capture_output=True, text=True, errors='replace', timeout=60)
            if r.returncode:
                return {name: ('reject', re.sub(r'\S*/', '', (re.findall(r'(?i)error.*', r.stderr) or ['?'])[0])[:90])}
            libc = 'libc0.rel' if "function 'test_main' must return value" in r.stderr else 'libc.rel'
            tool([*SDCC, self.work / libc, 't.rel', '-o', 't.ihx'], work)
        except (BuildError, subprocess.TimeoutExpired) as e:
            return {name: ('reject', str(e)[:90])}
        halt = re.search(r'(?m)^ *C: +([0-9A-F]+) +_halt\b', (work / 't.map').read_text())[1]
        out, problem = simulate(work, int(halt, 16))
        return {name: self.verdict(judge(run.Outcome(out, 0, 0, problem), False), out, expected)}

    def on_host(self, source, options, expected, work):
        """'' when the test passes on this computer."""
        (work / 'host').mkdir()
        for std in self.std:
            r = subprocess.run(['clang', std, '-O1', '-w', *map(str, options), source, '-lm', '-o', 'host/t'], cwd=work,
                               capture_output=True, text=True, errors='replace')
            if r.returncode == 0:
                break
        else:
            return 'does not compile: ' + (re.findall(r'error: (.*)', r.stderr) or ['?'])[0][:80]
        try:
            r = subprocess.run([work / 'host/t'], cwd=work, capture_output=True, timeout=20, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            return 'no end'
        if r.returncode:
            return f'exit code {r.returncode}'
        return '' if expected is None or r.stdout == expected else 'prints something else'

    def target(self, source, options, expected, work, side, here=''):
        refused = None
        for std in self.std:
            try:
                self.front(work, source, [std, *options], side)
                break
            except BuildError as e:
                refused = refused or re.sub(r'^clang: (\S+ (fatal )?error: )?', '', str(e)).split(' | ')[0]
        else:
            return 'n/a', self.refused(refused)
        state, cause = self.image(work, side, expected)
        if state == 'pass':
            return state, cause
        own = {'exit with code 77': 'says that it does not apply', 'exit with code 76': 'prints floating point',
               'needs more XDATA': cause, NO_CALL: NO_CALL}
        if cause in own:
            return 'n/a', own[cause]
        # The interpreter decides: the same IR has to pass there.
        try:
            tool([BIN / 'llvm-link', 't.ll', *self.modules(work, side), self.work / 't.ll', '-o', 'whole.bc'], work)
        except BuildError as e:
            return 'n/a', 'does not link with support/libc.c: ' + cause_of(str(e))
        end = interpret(work, 'whole.bc', 'test_main')
        same = expected is None or (work / 'interpret.out').read_bytes() == expected if end == 'end' else False
        if same and state == 'fail' and expected is not None and not self.formats(source, [std, *options], work):
            return 'n/a', 'prints with a format for an int of another size'
        if end is None or same:
            if state == 'fail' and here and end is None:
                return 'n/a', f'on this computer: {here}'
            return state, cause
        if end in own:
            return 'n/a', own[end]
        return 'n/a', ('prints something else' if end == 'end' else end) + ' in the interpreter, with a 16-bit int' + (
            f'; on this computer: {here}' if here else '')

    @staticmethod
    def formats(source, options, work):
        """True when the formats fit the arguments. The interpreter knows the size of an argument, printf on the 8051 the
        format only."""
        try:
            tool([*(o for o in FRONT if o != '-w'), *options, '-fsyntax-only', '-Wno-everything', '-Werror=format', source],
                 work)
        except BuildError:
            return False
        return True

    @staticmethod
    def refused(message):
        if m := re.search(r"'(\S+\.h)' file not found", message):
            return f'needs <{m[1]}>'
        return 'clang: ' + re.sub(r'\S*/', '', message)[:90]

    def image(self, work, side, expected):
        try:
            (work / 'program.ll').write_text(without_varargs((work / 't.ll').read_text()))
            # What the test defines itself comes before the same function of libc.c.
            tool([BIN / 'llvm-link', *self.modules(work, side), self.work / side / 't.ll', '--override=program.ll', '-o',
                  'linked.bc'], work)
            tool([BIN / 'opt', '-passes=internalize,globaldce,function(dce)',
                  '-internalize-public-api-list=external_main', 'linked.bc', '-o', 'program.bc'], work)
            tool([BIN / 'llc', *run.backend(self.ram), f'-O{LEVELS[side][1]}', '-filetype=obj', 'program.bc', '-o',
                  't.o'], work, timeout=60)
            link(work, [*self.start, 't.o', run.runtime()], 'external_main', self.ram)
        except BuildError as e:
            return 'reject', cause_of(str(e))
        wrong, r = execute(work)
        return self.verdict(wrong, r.out, expected)

    @staticmethod
    def verdict(wrong, out, expected):
        if not wrong and expected is not None:
            seen = int.from_bytes(out[4:6], 'little'), int.from_bytes(out[6:8], 'little')
            if seen != fold(expected):
                wrong = 'prints ' + ascii(out[8:8 + min(seen[1], 40)].decode('latin-1'))[1:-1]
        return ('fail', wrong) if wrong else ('pass', '')


NEEDS = {
    'int32plus': 'an int of 32 bits', 'int32': 'an int of 32 bits', 'size32plus': 'objects of more than 64 KiB',
    'ptr32plus': 'a pointer of 32 bits', 'lp64': 'a pointer of 64 bits', 'int128': '__int128',
    'trampolines': 'functions in functions', 'nonlocal_goto': 'functions in functions', 'mmap': 'mmap', 'fileio': 'files',
    'untyped_assembly': '__builtin_apply', 'return_address': '__builtin_return_address',
    'size20plus': 'objects of more than 64 KiB', 'run_expensive_tests': 'too much time', 'signal': 'signals',
    'double64plus': 'a double of 64 bits', 'int32plus_runtime': 'an int of 32 bits',
}


class Torture(C):
    """gcc.c-torture/execute. The options are those of the dg- lines."""

    def names(self):
        return sorted(p.name for p in (self.source / 'gcc/testsuite/gcc.c-torture/execute').glob('*.c'))

    def get(self, name, work):
        path = self.source / 'gcc/testsuite/gcc.c-torture/execute' / name
        text = path.read_text(errors='replace')
        for need in re.findall(r'dg-require-effective-target\s+(\w+)', text):
            if need in NEEDS:
                raise BuildError(f'needs {NEEDS[need]}')
        options = []
        for o in re.findall(r'dg-(?:additional-)?options\s+"([^"]*)"\s*}', text):
            options += [f for f in o.split() if f.startswith(('-fwrapv', '-std', '-D', '-fgnu89'))]
        return path, options, None


class CTestsuite(C):
    """tests/single-exec: NAME.c with NAME.c.expected."""

    def names(self):
        return sorted(p.name for p in (self.source / 'tests/single-exec').glob('*.c'))

    def get(self, name, work):
        path = self.source / 'tests/single-exec' / name
        return path, [], path.with_name(name + '.expected').read_bytes()


class LlvmUnit(C):
    """SingleSource/UnitTests: the output, followed by a line with the exit code, is in NAME.reference_output."""

    def names(self):
        return sorted(p.name for p in (self.source / 'SingleSource/UnitTests').glob('*.c'))

    def get(self, name, work):
        path = self.source / 'SingleSource/UnitTests' / name
        reference = path.with_suffix('.reference_output')
        expected = re.sub(rb'exit 0\n$', b'', reference.read_bytes()) if reference.exists() else None
        return path, [], expected


class CompilerRt(C):
    """compiler-rt/test/builtins/Unit: the functions that a compiler calls for operations it has no code for. Subclasses
    say which functions those names mean; they get other names, so that they do not meet the ones the backend calls."""
    TESTS = 'compiler-rt/test/builtins/Unit'

    def names(self):
        return sorted(p.name for p in (self.source / self.TESTS).glob('*_test.c'))

    def get(self, name, work):
        path = self.source / self.TESTS / name
        lib = self.source / 'compiler-rt/lib/builtins'
        return path, ['-I', lib, '-I', path.parent, '-fforce-enable-int128'], None

    def on_host(self, source, options, expected, work):
        """With the C sources of the functions, which the library of this computer has only in part."""
        lib = self.source / 'compiler-rt/lib/builtins'
        used = {lib / f'{n}.c' for n in ['fp_mode', *re.findall(r'librt_has_(\w+)', source.read_text())]}
        return super().on_host(source, [*options, *(u for u in used if u.exists())], expected, work)

    @staticmethod
    def rename(path):
        path.write_text(re.sub(r'@__(\w+[a-z][2-4]|(?:fix|float)\w+)\b', r'@tested_\1', path.read_text()))

    def front(self, work, source, options, side):
        super().front(work, source, options, side)
        self.rename(work / 't.ll')


class Builtins(CompilerRt):
    """Those that our backend calls, through support/builtins.c."""
    FUNCTIONS = SUPPORT / 'builtins.c'

    def names(self):
        text = self.FUNCTIONS.read_text()
        ours = {'comparesf2', *re.findall(r'\b__(\w+)\(', text)}
        for kind, widths in ('SHIFTS', ('si', 'di', 'ti')), ('ARITHMETIC', ('si', 'di', 'ti')):
            ours |= {f'{a}{w}{b}' for a, b in re.findall(r'\b__(\w+)##w##(\d)', text) for w in widths}
        for name in super().names():
            needs = re.findall(r'librt_has_(\w+)', (self.source / self.TESTS / name).read_text())
            if needs and ours.issuperset(needs):
                yield name

    def prepare(self, work):
        super().prepare(work)
        for side in LEVELS:
            (work / 'functions' / side).mkdir(parents=True)
            self.front(work / 'functions' / side, self.FUNCTIONS, ['-fforce-enable-int128'], side)

    def modules(self, work, side):
        return [self.work / 'functions' / side / 't.ll']


class RustBuiltins(CompilerRt):
    """Those of compiler_builtins, which Rust brings along."""

    def get(self, name, work):
        if re.search(r'(tf|xf|ti|tc|xc|hf|bf)\d?|vfp|_l_|logbl|scalbnl|fmaxl', name):
            raise BuildError('for a type that neither C nor Rust has on the 8051')
        return super().get(name, work)

    def prepare(self, work):
        super().prepare(work)
        library = next((pathlib.Path(run.RUSTC).parent.parent / 'lib/rustlib/mcs51-unknown-none/lib').glob(
            'libcompiler_builtins-*.rlib'))
        unit = [m for m in tool([BIN / 'llvm-ar', 't', library], work).split() if re.search(r'cgu\.\d+\.rcgu\.o$', m)]
        tool([BIN / 'llvm-ar', 'x', library, *unit], work)
        tool([BIN / 'llvm-link', '-S', *unit, '-o', 'rust.ll'], work)
        self.rename(work / 'rust.ll')
        self.has = set(re.findall(r'(?m)^define .*@(tested_\w+)\(', (work / 'rust.ll').read_text()))

    def modules(self, work, side):
        """Only what the test calls: the backend does not compile all of them."""
        used = self.has & set(re.findall(r'(?m)^declare .*@(tested_\w+)\(', (work / 't.ll').read_text()))
        if not used:
            raise BuildError(NO_CALL)
        tool([BIN / 'opt', '-passes=internalize,globaldce', '-internalize-public-api-list=' + ','.join(sorted(used)),
              self.work / 'rust.ll', '-o', 'rust.bc'], work)
        return ['rust.bc']


class Sdcc(C):
    """support/regression/tests. NAME.c.in is a template: `key: a, b` in its first comment makes one test for each value of
    {key}; the name of a test gives the values."""
    TESTS = 'support/regression/tests'

    def names(self):
        for path in sorted((self.source / self.TESTS).iterdir()):
            if path.suffix not in ('.c', '.in'):
                continue
            keys = self.keys(path.read_text('latin-1'))
            for values in itertools.product(*keys.values()):
                yield path.name + (f'[{",".join(values)}]' if keys else '')

    @staticmethod
    def keys(text):
        keys = {}
        for line in text.split('*/')[0].splitlines():
            if m := re.match(r'\s*([^:]*?)\s*:(.*)', line):
                keys[m[1]] = [v.strip() for v in m[2].split(':')[0].split(',')]
        return {k: v for k, v in keys.items() if '{' + k + '}' in text}

    def get(self, name, work):
        file, _, values = name.partition('[')
        if file == 'bug1477149.c.in':
            raise BuildError('has a second source file')
        path = self.source / self.TESTS / file
        text = path.read_text('latin-1')
        if values:
            for key, value in zip(self.keys(text), values[:-1].split(',')):
                text = text.replace('{' + key + '}', value)
        tests = re.findall(r'(?m)^(?:\W*void\W+)?\W*(test\w*)\W*\(\W*void\W*\)', re.sub(r';', ' ;', text.split('*/', 1)[-1]))
        if not tests:
            raise BuildError('has no test function')
        calls = ''.join(f' {t}();' for t in dict.fromkeys(tests))
        source = work / 'sdcc.c'
        source.write_text(text + f'\nint main(void) {{{calls} return 0; }}\n', 'latin-1')
        return source, ['-DPORT_HOST', '-I', self.source / 'support/regression/fwk/include', '-I', path.parent], None

    def on_host(self, source, options, expected, work):
        fail = work / 'fail.c'
        fail.write_text('#include <stdlib.h>\nint __numTests; void __fail(const char *a, const char *b, const char *c, int l)'
                        '{ exit(1); } void __prints(const char *s) {} void __printd(int n) {} void __printu(unsigned n) {}'
                        'void __printf(const char *f, ...) {}\n')
        return super().on_host(source, [*options, fail], expected, work)


SUITES = {'c-torture': Torture, 'c-testsuite': CTestsuite, 'llvm-unit': LlvmUnit, 'builtins': Builtins,
          'builtins-rust': RustBuiltins, 'sdcc': Sdcc}
