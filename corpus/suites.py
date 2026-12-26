#!/usr/bin/env python3
"""Runs test collections that others wrote on the 8051 and compares the outcome of every test with its recorded state.

usage: suites.py [-j N] [SUITE]...           a sample of every list, about a minute
       suites.py --all [SUITE]...            every test
       suites.py -t REGEX [-k DIR] SUITE     tests by name; -k keeps the work files
       suites.py --update [SUITE]...         tries everything again, n/a included, and rewrites the lists
       suites.py --fetch [SUITE]...          gets the sources into corpus/suites/src

The tests stay where they come from. corpus/suites/lists/SUITE.list says where that is, which version, which licence, and
has one line per test: STATE NAME [# cause]. Suites that build a test in two ways, for size and without optimization (NAME@0),
have both states in one line: STATE,STATE NAME [# cause] [# cause of the second].
    pass     runs to its end on the 8051
    fail     builds, but ends in another way
    reject   the compiler or the linker refuses it
    n/a      cannot run on an 8051, or does not pass on this computer with the same harness either
Any other outcome than the recorded one is an error, a better one as well: --update records it.

A plain pointer means XDATA (docs/adr/0003). With `-m idata` it means internal RAM; that is for looking only, there are no
lists for it.

Tools as in run.py. Sources: corpus/suites/src/NAME, a clone or a link to one; LLVM: llvm/src.
"""
import argparse, concurrent.futures, dataclasses, hashlib, os, pathlib, re, subprocess, sys, tarfile, tempfile
import urllib.request, zlib

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(1, str(HERE / 'suites'))
import run
from run import BIN, BuildError, tool

SUPPORT = HERE / 'suites/support'
SOURCES = HERE / 'suites/src'
STATES = ('pass', 'fail', 'reject', 'n/a')
SAMPLE = 600     # tests of the short run
ARCHIVE = '.archive.sha256'     # in the folder of a collection that came as an archive


class List:
    """The recorded states of one collection."""

    def __init__(self, path):
        self.path = path
        self.header, self.info, self.states, self.causes = [], {}, {}, {}
        for line in path.read_text().splitlines():
            if line.startswith('#'):
                self.header.append(line)
                if m := re.match(r'# (\w+): (.*)', line):
                    self.info[m[1]] = m[2]
            elif line:
                states, rest = line.split(None, 1)
                name, *causes = re.split(r' # ?', rest)
                for n, state, cause in zip((name, name + '@0'), states.split(','), causes + ['', '']):
                    if state not in STATES or n in self.states:
                        raise SystemExit(f'{path}: {line}')
                    self.states[n], self.causes[n] = state, cause

    def write(self, results):
        lines = []
        for name, (state, cause) in sorted(results.items()):
            other = results.get(name + '@0')
            if name.endswith('@0'):
                if name[:-2] not in results:
                    raise SystemExit(f'{name} without {name[:-2]}')
                continue
            causes = [cause, other[1]] if other else [cause]
            while causes and not causes[-1]:
                causes.pop()
            lines.append(' '.join([(state + (f',{other[0]}' if other else '')).ljust(13), name, *(f'# {c}' for c in causes)]))
        self.path.write_text('\n'.join(self.header + lines) + '\n')


# Error text of the backend or linker -> cause, for messages that carry names or numbers. With several errors the first
# entry that matches counts: what the backend cannot do before what it refuses by design.
CAUSES = [
    (r'the address of a local is used in a way', 'unknown use of the address of a local'),
    (r'the optimizer took offsets into it', 'offsets of eight bits into a large local'),
    (r'Cannot select: .*? = ([\w:]+(?:<[^>]*>)?)', r'cannot select \1'),
    (r'undefined symbol: (\S+)', r'undefined \1'),
    (r'a plain pointer can mean', 'a pointer into two memories'),
    (r'writes to constant', 'writes to a constant'),
    (r'variable arguments', 'variable arguments'),
    (r'a local of variable size', 'a local of variable size'),
    (r'to code outside the program', 'a pointer for code outside the program'),
    (r'is outside of internal RAM', 'an address outside of the RAM'),
    (r'an object in internal RAM can have', 'an object too large for internal RAM'),
    (r'unsupported library call operation', 'no runtime function for an operation'),
    (r'stack frame .*can be active more than once', 'recursion with a frame too large for the stack'),
    (r'the stack frame of|stack frame exceeds', 'a frame too large for the stack'),
    (r'stack needs \d+ bytes', 'needs more stack than there is'),
    (r"section '\.text' will not fit|region 'CODE' overflowed", 'code does not fit in 64 KiB'),
    (r"region 'XRAM' overflowed", 'needs more XDATA'),
    (r"region 'DATA_RAM' overflowed", 'needs more internal RAM'),
    (r"thread 'rustc' \(\d+\) panicked at (\S+?):", r'rustc crashes in \1'),
    (r'no end after', 'the compiler does not come to an end'),
    (r'ran out of registers', 'ran out of registers'),
    (r'Assertion `(.*?)\' failed', r'assertion in LLVM: \1'),
]


def cause_of(message):
    message = re.sub(r'\s+', ' ', message)
    for pattern, cause in CAUSES:
        if m := re.search(pattern, message):
            return m.expand(cause)[:110]
    message = re.sub(r'<unknown>:0:0: |in function \S+ .*?: |\S*/|t\d+: ', '', message)
    return message[:110]


def support_objects(work, ram):
    tool([BIN / 'llvm-mc', '-triple=mcs51', '-filetype=obj', HERE / 'support/crt0.s', '-o', work / 'crt0.o'], work)
    tool([BIN / 'llc', *run.backend(ram), '-O2', '-filetype=obj', SUPPORT / 'external.ll', '-o', work / 'external.o'],
         work)
    return [work / 'crt0.o', work / 'external.o']


def link(work, inputs, entry, ram, options=()):
    """Links work/t.elf and work/t.ihx; the test starts at the symbol `entry`. `ram` is what plain pointers mean."""
    first, count = run.REGISTERS
    tool([BIN / 'ld.lld', '-m', 'elf32-mcs51', *(f'-mllvm={o}' for o in run.backend(ram)), '-T',
          HERE / 'support/xdata.ld', '--gc-sections', '--no-check-sections', '--no-warnings', '-Map=t.map',
          f'--defsym=__mcs51_registers={first}', f'--defsym=__mcs51_registers_end={first + count}',
          f'--defsym=external_test="{entry}"', '--save-temps=precodegen', *options, *inputs, '-o', 't.elf'], work,
         timeout=60)
    if missing := re.findall(r' U (\S+)', tool([BIN / 'llvm-nm', '-u', 't.elf'], work)):    # not the weak ones
        raise BuildError('undefined symbol: ' + ' '.join(missing))
    if overflow := run.stack_overflow(run.stack_need(work), run.symbols(work)):     # mcs51-ld refuses it
        raise BuildError(overflow)
    tool([BIN / 'llvm-objcopy', '-O', 'ihex', 't.elf', 't.ihx'], work)


ENDS = {'E': 'end', 'A': 'assertion', 'P': 'panic in core', 'X': 'exit'}


CLOCKS = 2_500_000_000      # of the 8051, between 10 and 20 s of ucsim
SECONDS = 40
STACK = 'stack reaches the end of internal RAM'


def execute(work, panics=False):
    """Runs the image: '' when the test passes, else what happened, and the Outcome of run.py. The clocks of the 8051 decide
    what is too slow, because the speed of this computer differs from run to run."""
    r = run.simulate(work, SECONDS)
    if r.problem.startswith('does not halt') or clocks(work) > CLOCKS:
        r = dataclasses.replace(r, out=b'', problem=f'does not halt in {CLOCKS / 1e9} * 10^9 clocks')
    wrong = judge(r, panics)
    return STACK if wrong and r.need is None and wraps(work) else wrong, r


def clocks(work):
    found = re.search(r'(?m)^Total time since last reset=.* \((\d+) clks\)', (work / 'sim.log').read_text())
    return int(found[1]) if found else 0


def wraps(work):
    """True when a frame reaches over the end of internal RAM. ucsim takes the highest value of the stack pointer after
    calls and pushes only, so run.py does not notice it when the pointer comes out at a low address."""
    code = tool([BIN / 'llvm-objdump', '-d', '--no-show-raw-insn', 't.elf'], work)
    frames = []
    for function in re.split(r'(?m)^\w+ <.*>:$', code):
        sizes = set()
        for size, address in re.findall(r'add a, #(\d+)\s+(\w+):\s+mov 129, a', function):
            if 256 - int(size) not in sizes:    # else it gives back what was taken before
                sizes.add(int(size))
                frames.append(address)
    ends = [f'0x{m}' for m in re.findall(r'(?m)^(\w+) <halt>:', code)] + ['0xffff']
    cmds = [*(f'break 0x{a} 1 if ACC<SP' for a in frames), *(f'break {a}' for a in ends), 'run', 'quit']
    r = subprocess.run(['prlimit', f'--cpu={SECONDS}:{SECONDS + 1}', 's51', '-t', '8052', 't.ihx'], cwd=work, input='\n'.join(cmds) + '\n',
                       capture_output=True, text=True, errors='replace')
    stop = re.search(r'(?m)^Stop at 0x(\w+): .*Breakpoint', r.stdout)
    return bool(stop) and int(stop[1], 16) in {int(a, 16) for a in frames}


def judge(r, panics):
    end = ENDS.get(chr(r.out[0])) if r.out else None
    if end is None:
        return r.problem or 'ends without a report'
    code = int.from_bytes(r.out[1:3], 'little')
    if panics:
        return '' if end in ('assertion', 'panic in core') else 'does not panic'
    if end == 'exit' and code == 0:
        return ''
    if end == 'end':
        return r.problem
    return end + (f' in line {code}' if end == 'assertion' and code else f' with code {code}' if end == 'exit' else '')


def interpret(work, module, entry):
    """Runs the IR that the backend got in the interpreter of LLVM, output in interpret.out. How it ended, or None when
    that says nothing: the interpreter does not know everything either."""
    try:
        tool([BIN / 'llvm-link', module, SUPPORT / 'interpret.ll', '-o', 'interpret.bc'], work)
        r = subprocess.run([BIN / 'llubi', f'--entry-function={entry}', '--max-steps=20000000', 'interpret.bc'], cwd=work,
                           capture_output=True, timeout=30)
    except (BuildError, subprocess.TimeoutExpired):
        return None
    (work / 'interpret.out').write_bytes(r.stdout)
    r.stderr, r.stdout = r.stderr.decode(errors='replace'), r.stdout.decode(errors='replace')
    if r.returncode == 0:
        return 'end'
    if m := re.search(r'Immediate UB detected: (.*)', r.stderr):
        return 'undefined behaviour: ' + m[1][:60]
    if r.returncode == 134:
        return 'assertion'
    if end := ENDS.get(chr(max(r.returncode, 0))):
        return end + (f' in line {r.stdout.split()[-1]}' if end == 'assertion' and r.stdout.strip() else '')
    return None if 'Error: ' in r.stderr or 'error: ' in r.stderr or r.returncode < 0 else f'exit with code {r.returncode}'


def on_target(work, inputs, entry, ram, options=(), panics=False):
    """State and cause of one test on the 8051."""
    try:
        link(work, inputs, entry, ram, options)
    except BuildError as e:
        return 'reject', cause_of(str(e))
    wrong, _ = execute(work, panics)
    if not wrong:
        return 'pass', ''
    if not panics:
        end = interpret(work, 't.elf.0.5.precodegen.bc', entry)
        if end and end != 'end':
            return 'n/a', f'the IR ends the same way without the backend: {end}'
    return 'fail', wrong


def suites():
    import c, lit, rust
    return {**lit.SUITES, **rust.SUITES, **c.SUITES}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('-j', type=int, default=8)
    ap.add_argument('-k', type=pathlib.Path, help='keep the work files here')
    ap.add_argument('-m', choices=['xdata', 'idata'], default='xdata', help='what plain pointers mean')
    ap.add_argument('-t', metavar='REGEX', help='only tests whose name matches; with --update rust-core, modules')
    ap.add_argument('--all', action='store_true')
    ap.add_argument('--update', action='store_true')
    ap.add_argument('--fetch', action='store_true')
    ap.add_argument('--sdcc', action='store_true', help='the C tests compiled by SDCC: a check of this harness')
    ap.add_argument('suite', nargs='*')
    a = ap.parse_args()
    if a.update and a.m != 'xdata':
        ap.error('the lists are for -m xdata')
    known = suites()
    if bad := [s for s in a.suite if s not in known]:
        raise SystemExit(f'no suite {" ".join(bad)}; there are {" ".join(known)}')
    lists = {n: List(HERE / f'suites/lists/{n}.list') for n in a.suite or known
             if not a.sdcc or hasattr(known[n], 'reference')}
    if a.fetch:
        for l in lists.values():
            fetch(l.info)
        return
    runnable = sum(s != 'n/a' for l in lists.values() for s in l.states.values())
    changed = 0
    for name, l in lists.items():
        suite = known[name](source(l.info), l, a.m)
        with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(a.j) as pool:
            work = (a.k or pathlib.Path(tmp)).resolve() / name
            work.mkdir(parents=True, exist_ok=True)
            if a.sdcc:
                names = [n for n, s in l.states.items() if s != 'n/a' and '@' not in n and re.search(a.t or '', n)]
                for test, (state, cause) in suite.reference(work, pool, names).items():
                    print(f'{name}: {state:6} {test}' + (f' # {cause}' if cause else ''))
                continue
            if a.update:
                results = suite.discover(work, pool, a.t)
                # one entry is enough for what cannot run in either way
                results = {n: r for n, r in results.items() if not (
                    n.endswith('@0') and r[0] == 'n/a' == results[n[:-2]][0])}
                if a.t:
                    results = {n: (s, l.causes[n]) for n, s in l.states.items()} | results
            else:
                chosen = [n for n, s in l.states.items() if s != 'n/a' and re.search(a.t or '', n)]
                if not a.t and not a.all:   # at least one group of every list
                    rank = {n: zlib.crc32(suite.group(n).encode()) % runnable for n in chosen}
                    chosen = [n for n in chosen if rank[n] < max(SAMPLE, min(rank.values()) + 1)]
                results = suite.run(work, pool, chosen)
        count = {s: sum(r[0] == s for r in results.values()) for s in STATES}
        print(f'{name}: ' + ', '.join(f'{v} {k}' for k, v in count.items() if v or k == 'pass'))
        for test, (state, cause) in sorted(results.items()):
            if state != l.states.get(test):
                changed += 1
                if not a.update or l.states:
                    print(f'  {test}: {l.states.get(test, "new")} -> {state}' + (f' ({cause})' if cause else ''))
        if a.update:
            l.write(results)
    sys.exit(changed > 0 and not a.update and a.m == 'xdata')


def source(info):
    """The folder of a collection, after a check that it is the version of the list."""
    path = HERE.parent / 'llvm/src' if info['source'] == 'llvm' else SOURCES / info['source']
    if not path.exists():
        raise SystemExit(f'{path} is missing: corpus/suites.py --fetch, or a link to a checkout of {info["version"]}')
    if 'commit' in info:
        found = subprocess.run(['git', '-C', path, 'rev-parse', 'HEAD'], capture_output=True, text=True).stdout.strip()
    elif 'sha256' in info:
        found = (path / ARCHIVE).read_text() if (path / ARCHIVE).exists() else ''
    else:
        return path
    if found != info.get('commit', info.get('sha256')):
        raise SystemExit(f'{path} is not version {info["version"]} of {info["origin"]}')
    return path


def fetch(info):
    target = SOURCES / info['source']
    if info['source'] == 'llvm' or target.exists():
        return
    SOURCES.mkdir(exist_ok=True)
    # not complete until it has its final name
    with tempfile.TemporaryDirectory(dir=SOURCES) as tmp:
        new = pathlib.Path(tmp) / 'new'
        if 'commit' in info:
            git = ['git', '-C', new]
            for cmd in (['git', 'init', '-q', new], [*git, 'sparse-checkout', 'set', '--no-cone', *info['paths'].split()],
                        [*git, 'fetch', '-q', '--depth=1', '--filter=blob:none', info['origin'], info['commit']],
                        [*git, 'config', 'remote.origin.url', info['origin']],
                        [*git, 'config', 'remote.origin.promisor', 'true'],
                        [*git, 'checkout', '-q', info['commit']]):
                subprocess.run(cmd, check=True)
        else:
            archive = pathlib.Path(tmp) / 'archive'
            urllib.request.urlretrieve(info['origin'], archive)
            if (found := hashlib.sha256(archive.read_bytes()).hexdigest()) != info['sha256']:
                raise SystemExit(f'{info["origin"]} has the checksum {found}, not {info["sha256"]}')
            with tarfile.open(archive) as tar:
                for member in tar:
                    member.name = member.name.partition('/')[2]
                    if member.name.startswith(tuple(info['paths'].split())):
                        tar.extract(member, new, filter='data')
            (new / ARCHIVE).write_text(info['sha256'])
        new.rename(target)


if __name__ == '__main__':
    main()
