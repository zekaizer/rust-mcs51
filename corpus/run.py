#!/usr/bin/env python3
"""Compiles the cases of the corpus for the 8051, runs them in ucsim and compares what they write.

usage: run.py [-j N] [-O LEVELS] [-m xdata|idata|both] [-r FIRST:COUNT] [-k WORK_DIR] [--interrupts] [--emulator MCS51_EMU]
              [FILE or DIR]...
       default: every file of corpus/cases

-r says which bytes of internal RAM are the virtual registers, by default 0x30:24. A program that needs more of them than
that is refused by the compiler; the summary counts these cases by themselves.

A case is a .ll, .c or .rs file that defines `run_tests` and says in comments what to expect:
    RUN: ARGS => 05 7f        these bytes at XDATA 0x7C00 when the program halts
    REJECT: ARGS => TEXT      the build fails with a message that contains TEXT, or `stack needs` more than there is
    XFAIL: ARGS => 05 7f      a RUN that is known to fail; an error once it passes
ARGS go to clang or rustc and may be empty. A line holds for both meanings of a plain pointer, -mcs51-ram=xdata and
-mcs51-ram=idata (docs/adr/0003), and for the default optimization levels. `RUN(idata): ...` limits it to one meaning,
`RUN -O0: ...` to some levels, `RUN(idata) -O0: ...` to both. The program is called twice, with the input vectors of
support/crt0.s at XDATA 0x7D00. It fails as well when it does not halt, runs out of stack, loses a register that a
callee keeps or uses more stack than mcs51-ld computes from its machine code. With debug information (-g,
-Cdebuginfo=N) it also fails when the DWARF is not valid or the image is not the same without it.

A .rs file can end with a comment that is its other half in C:
    /* SDCC --model-small --stack-auto
    C code
    */
The options go to sdcc. RAM is `__xdata` or `__idata`, what a plain reference means. MCS51_LD links such a case, with its
own ld.lld and startup code and the libraries of SDCC for that model. Without SDCC these cases are left out.

Cases reach their input and output through `#include "io.h"` (IN, OUT, put, put16, in16) or `use io::*;` (inp, in16, arr,
put, put16; the crate has the panic handler). Both name XDATA, so the case does not depend on what a plain pointer means.

Tools: MCS51_BIN (llc, ld.lld and others, default llvm/build/bin), CLANG (any clang 23, for the IR of C cases),
MCS51_RUSTC (a rustc that knows mcs51-unknown-none), MCS51_RT (the runtime library; those for fewer virtual registers are
beside it), MCS51_LD (mcs51-ld, by default that of toolchain/).
"""
import argparse, concurrent.futures, dataclasses, os, pathlib, re, shlex, shutil, signal, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
BIN = pathlib.Path(os.environ.get('MCS51_BIN', ROOT / 'llvm/build/bin'))
CLANG = os.environ.get('CLANG', '/usr/lib/llvm-23/bin/clang')
RUSTC = os.environ.get('MCS51_RUSTC', str(ROOT / 'toolchain/bin/rustc'))
RT = os.environ.get('MCS51_RT', str(ROOT / 'rt/mcs51/libmcs51rt.a'))
LD = os.environ.get('MCS51_LD') or next(map(str, ROOT.glob('toolchain/lib/rustlib/*/bin/mcs51-ld')), 'mcs51-ld')
INPUT = bytes.fromhex('7f80ffff0080010000 80fdff2103fa09'.replace(' ', ''))  # the second vector of crt0.s
DATALAYOUT = ('e-p:16:8-p1:8:8-p2:8:8-p3:8:8-p4:16:8-p5:16:8-p6:8:8-p7:8:8-p8:32:8-A2-'
              'i1:8-i8:8-i16:8-i32:8-i64:8-f32:8-f64:8-n8:16')
SDCC_LIBRARIES = pathlib.Path('/usr/share/sdcc/lib')
SDCC_PART = re.compile(r'^/\* SDCC\b(.*)\n((?s:.*))^\*/\s*\Z', re.M)
LEVELS = {'ll': '02', 'c': '02', 'rs': 'z'}
EMULATOR = None  # the program mcs51-emu, in place of ucsim
REGISTERS = (0x30, 24)  # address of the first virtual register, and their number
TOO_FEW = 'virtual registers'  # in the message of the compiler when the program needs more of them
groups = set()   # process groups of the tools that run now


class BuildError(Exception):
    pass


@dataclasses.dataclass
class Case:
    path: pathlib.Path
    kind: str            # RUN, REJECT or XFAIL
    rams: list           # the meanings of a plain pointer it holds for
    args: list
    expect: str
    levels: str          # '' for the default ones

    def __str__(self):
        p = self.path
        return f'{p.relative_to(ROOT) if p.is_relative_to(ROOT) else p} {shlex.join(self.args)}'.strip()


@dataclasses.dataclass
class Outcome:
    out: bytes           # XDATA 0x7C00-0x7CFF
    rom: int
    problem: str = ''    # why the run does not count, whatever it wrote
    need: int | None = None     # bytes of stack that mcs51-ld computes, None if it cannot
    overflow: str = ''   # set if that is more than there is: then nothing that the program does means anything


@dataclasses.dataclass
class State:
    """Of the 8051 when the simulator stops."""
    xdata: dict          # or bytes; the same for iram
    iram: dict
    sp: int
    top: int             # the highest SP of the run
    problem: str         # why it stopped anywhere but at `halt`


def cases(path):
    found = re.findall(r'^\s*(?://|;)\s*(RUN|REJECT|XFAIL)(?:\((xdata|idata)\))?(?: -O(\w+))?:(.*?)=>[ \t]*(.*?)\s*$',
                       path.read_text(), re.M)
    if not found:
        raise SystemExit(f'{path}: no RUN, REJECT or XFAIL line')
    return [Case(path, kind, [ram] if ram else ['xdata', 'idata'], shlex.split(args), expect, levels)
            for kind, ram, levels, args, expect in found]


def kill(group):
    try:
        os.killpg(group, signal.SIGKILL)
    except ProcessLookupError:
        pass


def execute(cmd, cwd, timeout, input=None, env=None):
    """subprocess.run, but what `cmd` starts ends with it: rustc leaves its linker behind when it is killed."""
    with subprocess.Popen(cmd, cwd=cwd, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          text=True, errors='replace', process_group=0) as p:
        groups.add(p.pid)
        try:
            out, err = p.communicate(input, timeout)
        finally:
            if p.returncode is None:
                kill(p.pid)
            groups.discard(p.pid)
    return subprocess.CompletedProcess(cmd, p.returncode, out, err)


def tool(cmd, cwd, timeout=120, env=None):
    try:
        r = execute([str(c) for c in cmd], cwd, timeout, env=env)
    except subprocess.TimeoutExpired:
        raise BuildError(f'{pathlib.Path(cmd[0]).name}: no end after {timeout} s')
    if r.returncode:
        lines = r.stderr.splitlines()
        why = [l.strip() for l in lines
               if re.search(r'error|Assertion|UNREACHABLE', l, re.I) and not re.match(r' *#\d', l)]
        raise BuildError(f'{pathlib.Path(cmd[0]).name}: ' + ' | '.join(why[:3] or lines[:3] or [f'exit {r.returncode}']))
    return r.stdout


def retarget(ir):
    """IR for msp430, the 16-bit target of a stock clang, as IR for mcs51."""
    ir = re.sub(r'(?m)^target datalayout = .*', f'target datalayout = "{DATALAYOUT}"', ir)
    ir = re.sub(r'(?m)^target triple = .*', 'target triple = "mcs51"', ir)
    return re.sub(r' "target-(?:cpu|features)"="[^"]*"', '', ir)


def runtime():
    """The runtime library for this number of virtual registers. The one for 24 has no number in its name."""
    count = REGISTERS[1]
    return RT if count == 24 else RT.removesuffix('.a') + f'-{count}.a'


def registers(text):
    """FIRST:COUNT, the value of -r."""
    first, count = (int(n, 0) for n in text.split(':'))
    return first, count


def backend(ram):
    first, count = REGISTERS
    return [f'-mcs51-ram={ram}', f'-mcs51-first-register={first}', f'-mcs51-registers={count}']


def needs_sdcc(path):
    return path.suffix == '.rs' and bool(SDCC_PART.search(path.read_text()))


def has_sdcc():
    return bool(shutil.which('sdcc')) and SDCC_LIBRARIES.is_dir()


def sdcc_link(source, work, ram):
    """Compiles the C part of a case and gives the arguments of rustc that link it with mcs51-ld, or None if there is none."""
    part = SDCC_PART.search(source.read_text())
    if not part:
        return None
    options = part[1].split()
    (work / 'part.c').write_text(f'#define RAM __{ram}\n{part[2]}')
    tool(['sdcc', '-mmcs51', '-c', *options, 'part.c'], work)
    tool([BIN / 'llvm-mc', '-triple=mcs51', '-filetype=obj', '-defsym=MCS51_LD=1', HERE / 'support/crt0.s', '-o', 'crt0.o'], work)
    first, count = REGISTERS
    # Calls through pointers to functions that take a pointer to a function look like a recursion, so the depth of the
    # stack is set.
    (work / 'mcs51.toml').write_text(f'ram = "{ram}"\n[iram]\nregisters = {{ first = {first}, count = {count} }}\n'
                                     '[xdata]\nranges = [[0x0100, 0x7aff]]\n[stack]\nsize = 60\n')
    model = next(o for o in options if o.startswith('--model-')).removeprefix('--model-')
    libraries = SDCC_LIBRARIES / (model + '-stack-auto' * ('--stack-auto' in options))
    return [f'-Clinker={LD}', *(f'-Clink-arg={a}' for a in [
        'crt0.o', 'io.bc', 'part.rel', '-L.', f'-L{libraries}', *(f'-l{name}' for name in ['mcs51', 'sdcc', 'int', 'long', 'longlong', 'float']),
        f'--defsym=__mcs51_registers_end={first + count}'])]


def build(source, work, level, args=(), ram='xdata', interrupts=False):
    """Builds the image work/t.elf and work/t.ihx from a .ll, .c or .rs file. `ram` is what plain pointers mean."""
    work.mkdir(parents=True, exist_ok=True)
    script = HERE / 'support/xdata.ld'
    crt0 = work / 'crt0.o'
    tool([BIN / 'llvm-mc', '-triple=mcs51', '-filetype=obj', HERE / 'support/crt0.s', '-o', crt0], work)
    first, count = REGISTERS
    link = ['-T', script, '--gc-sections', '-Map=t.map', f'--defsym=__mcs51_registers={first}',
            f'--defsym=__mcs51_registers_end={first + count}']
    if interrupts:
        tool([BIN / 'llc', *backend(ram), '-O2', '-filetype=obj', HERE / 'support/interrupts.ll', '-o',
              'interrupts.o'], work)
        link += ['--wrap=run_tests', work / 'interrupts.o']
    if source.suffix == '.rs':
        tool([BIN / 'llvm-as', HERE / 'support/io.ll', '-o', 'io.bc'], work)
        env = {**os.environ, 'RUSTC_BOOTSTRAP': '1', 'RUSTC_ICE': '0'}
        rustc = [RUSTC, '-Zunstable-options', '--edition=2024', '--target=mcs51-unknown-none', f'-Copt-level={level}',
                 '-Cpanic=abort', '-Awarnings', '-Ccodegen-units=1']
        tool([*rustc, '--crate-type=rlib', HERE / 'support/io.rs', '-o', 'libio.rlib'], work, env=env)
        flags = sdcc_link(source, work, ram)
        if flags is None:
            # RT comes before the crates: compiler_builtins has a memcpy too, and lld takes the first one.
            flags = [f'-Clinker={BIN / "ld.lld"}', f'-Zpre-link-arg={runtime()}', *(
                f'-Clink-arg={a}' for a in ['-melf32-mcs51', *(f'-mllvm={o}' for o in backend(ram)), crt0, 'io.bc', *link])]
        tool([*rustc, '-Clto=fat', *flags, '--extern=io=libio.rlib', *args, source, '-o', 't.elf'], work, env=env)
    else:
        ir = source
        if source.suffix == '.c':
            opt = {'0': '-O0', '2': '-Oz'}[level]
            # mcs51 aligns nothing: with padding from clang, a getelementptr would mean another offset after retarget().
            tool([CLANG, '--target=msp430-none-elf', opt, '-fpack-struct=1', '-ffreestanding', '-w', '-I',
                  HERE / 'support', *args, '-S',
                  '-emit-llvm', source, '-o', 'm.ll'], work)
            ir = work / 't.ll'
            ir.write_text(retarget((work / 'm.ll').read_text()))
        tool([BIN / 'llc', *backend(ram), f'-O{level}', '-filetype=obj', ir, '-o', 't.o'], work)
        # The options are for the bitcode in the runtime library.
        tool([BIN / 'ld.lld', '-m', 'elf32-mcs51', *(f'-mllvm={o}' for o in backend(ram)), *link, 'crt0.o', 't.o', runtime(),
              '-o', 't.elf'], work)
    tool([BIN / 'llvm-objcopy', '-O', 'ihex', 't.elf', 't.ihx'], work)


def limited(cmd, work, timeout, input=None):
    """Runs a simulator. None after `timeout` seconds of processor time: the load of the computer must not count."""
    r = execute(['prlimit', f'--cpu={timeout}:{timeout + 1}', *cmd], work, None, input)
    (work / 'sim.log').write_text(r.stdout + r.stderr)
    return None if r.returncode == -signal.SIGXCPU else r


def ucsim(work, halt, timeout):
    # Erased code is 0xff, `mov r7, a`: a program that jumps there runs on to the last address.
    cmds = [f'break {halt:#06x}', 'break 0xffff', 'run', 'dump xram 0x7c00 0x7cff', 'dump xram 0x7d00 0x7d0f',
            'dump iram 0 0xff', 'dump sfr 0x81 0x81', 'state', 'quit']
    r = limited(['s51', '-t', '8052', 't.ihx'], work, timeout, '\n'.join(cmds) + '\n')
    if not r:
        return None
    xdata, iram = {}, {}
    for m in re.finditer(r'(?m)^0x([0-9a-f]{4}|[0-9a-f]{2}) {5,}((?:[0-9a-f]{2} ){8})', r.stdout):
        for k, byte in enumerate(m[2].split()):
            (xdata if len(m[1]) == 4 else iram)[int(m[1], 16) + k] = int(byte, 16)
    pc = re.search(r'(?m)^Stop at 0x([0-9a-f]+): .*Breakpoint', r.stdout)
    sp = re.search(r'(?m)^0x81 SP:.* 0x([0-9a-f]{2}) ', r.stdout)
    top = re.search(r'Most value of stack pointer= 0x([0-9a-f]+)', r.stdout)
    pc, sp, top = (int(m[1], 16) if m else 0 for m in (pc, sp, top))
    return State(xdata, iram, sp, top, '' if pc == halt else 'runs into erased code' if pc == 0xffff else 'does not reach halt')


def emulate(work, halt, timeout):
    """mcs51-emu ends the run where the program stops, or at the first fault."""
    r = limited([EMULATOR, 't.elf', '--dump'], work, timeout)
    if not r:
        return None
    xdata, iram = (bytes.fromhex(''.join(re.findall(rf'(?m)^{space} 0x\w+: (.*)$', r.stderr))) for space in ('xdata', 'iram'))
    registers = re.search(r'(?m)^pc=0x(\w+) .* sp=0x(\w+) .*\nhighest sp=0x(\w+)$', r.stderr)
    if not registers:
        raise SystemExit(f'{EMULATOR}: {r.stderr}')
    pc, sp, top = (int(value, 16) for value in registers.groups())
    fault = re.search(r'(?m)^error: \w+: (.*)$', r.stderr)
    return State(xdata, iram, sp, top, '' if pc == halt and not fault else 'runs into erased code'
                 if fault and 'there is no program' in fault[1] else fault[1] if fault else 'does not reach halt')


def stack_need(work):
    """The bytes of stack that work/t.elf can use, computed from its code. None for a recursion and the like."""
    (work / 'mcs51.toml').write_text('[iram]\nregisters = { first = %d, count = %d }\n' % REGISTERS)
    try:
        r = subprocess.run([LD, '--stack', 't.elf', '-L.'], cwd=work, capture_output=True, text=True)
    except FileNotFoundError:
        raise SystemExit(f'there is no program {LD}: run rust/build.sh or set MCS51_LD')
    need = re.match(r'the program needs (\d+) bytes of stack\n', r.stdout)
    if not need and not r.stderr.startswith('error: '):
        raise SystemExit(f'{LD}: {r.stderr or r.stdout}')
    return int(need[1]) if need else None


def symbols(work):
    sym = {}
    for line in tool([BIN / 'llvm-nm', 't.elf'], work).splitlines():
        *addr, _, name = line.split()
        if addr:
            sym[name] = int(addr[0], 16)
    return sym


def stack_start(sym):
    """In xdata.ld, or in the script of mcs51-ld."""
    return sym.get('__stack_start', sym.get('__mcs51_stack_start')) & 0xff


def stack_overflow(need, sym):
    size = 0x100 - stack_start(sym)
    return f'stack needs {need} bytes, but there are {size}' if need and need > size else ''


def simulate(work, timeout=20):
    """Runs the image work/t.elf, which is also work/t.ihx, until `halt`."""
    sym = symbols(work)
    start = stack_start(sym)
    rom = sum(int(m[1]) for m in re.finditer(r'(?m)^\.(?:vectors|vector\.\d+|text|data|idata) +(\d+)',
                                             tool([BIN / 'llvm-size', '-A', 't.elf'], work)))
    need = stack_need(work)
    # The highest SP does not show it: a frame is allocated by adding to SP, which goes on at 0.
    overflow = stack_overflow(need, sym)
    result = Outcome(b'', rom, need=need, overflow=overflow)
    s = (emulate if EMULATOR else ucsim)(work, sym['halt'] & 0xffff, timeout)
    if not s:
        result.problem = overflow or f'does not halt in {timeout} s'
    elif need and not overflow and s.top - start + 1 > need:
        result.problem = f'mcs51-ld computes {need} bytes of stack, but the program uses {s.top - start + 1}'
    elif s.top >= 0xff and need != 0x100 - start:  # the program goes on with whatever it wrote over
        result.problem = overflow or 'stack reaches the end of internal RAM'
    elif s.problem:
        result.problem = overflow or s.problem
    if result.problem:
        return result
    result.out = bytes(s.xdata[0x7c00 + k] for k in range(256))
    lost = [f'R{k}' for k in range(2, 8) if s.iram[k] != k | 0x50]
    first, count = REGISTERS
    lost += [f'0x{k:02x}' for k in range(first + 8, first + count) if s.iram[k] != k | 0x80]
    if s.sp != start - 1:
        lost.append('SP')
    if lost:
        result.problem = overflow or 'changed for the caller: ' + ' '.join(lost)
    elif bytes(s.xdata[0x7d00 + k] for k in range(16)) != INPUT:
        result.problem = overflow or 'wrote to its input'
    return result


def debug_problem(case, level, ram, work, interrupts):
    """What is wrong with the debug information of work/t.elf, or ''."""
    verify = subprocess.run([str(BIN / 'llvm-dwarfdump'), '--verify', 't.elf'], cwd=work, capture_output=True, text=True)
    if verify.returncode or 'No errors.' not in verify.stdout:
        return 'llvm-dwarfdump --verify: ' + ' | '.join(re.findall(r'error: .*', verify.stdout + verify.stderr)[:3])
    plain = [a for a in case.args if not re.match(r'-g|-Cdebuginfo=', a)]
    build(case.path, work / 'plain', level, plain, ram, interrupts)
    same = (work / 'plain/t.ihx').read_bytes() == (work / 't.ihx').read_bytes()
    return '' if same else 'debug information changes the image'


def judge(case, level, ram, work, interrupts):
    """'' when the case behaves as its comment says, else what is wrong. The second value is the Outcome if it ran."""
    try:
        build(case.path, work, level, case.args, ram, interrupts)
    except BuildError as e:
        if case.kind == 'REJECT':
            return ('' if case.expect in str(e) else f'fails with another message: {e}'), None
        return (TOO_FEW if TOO_FEW in str(e) else '' if case.kind == 'XFAIL' else str(e)), None
    if case.kind == 'REJECT':  # a link with mcs51-ld fails as well when the stack is too small
        overflow = stack_overflow(stack_need(work), symbols(work))
        return ('' if overflow and case.expect in overflow else 'builds, but must be rejected'), None
    r = simulate(work, 120 if interrupts else 20)
    if not r.problem and any(re.match(r'-g|-Cdebuginfo=', a) for a in case.args):
        r.problem = debug_problem(case, level, ram, work, interrupts)
    want = bytes.fromhex(case.expect)
    wrong = r.problem or (r.overflow or f'\n    want {want.hex(" ")}\n    got  {r.out[:len(want)].hex(" ")}'
                          if r.out[:len(want)] != want else '')
    if case.kind == 'XFAIL':
        return ('' if wrong else 'passes now: turn XFAIL into RUN'), r
    return wrong, r


def stop(number, _):
    # The tools have groups of their own, so a signal to the group of this program does not reach them.
    for group in list(groups):
        kill(group)
    sys.exit(128 + number)


def main():
    global EMULATOR, REGISTERS
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('-j', type=int, default=8)
    ap.add_argument('-O', help='optimization levels, such as 02 or z; default: 0 and 2 for .ll and .c, z for .rs')
    ap.add_argument('-m', choices=['xdata', 'idata', 'both'], default='both', help='what plain pointers mean')
    ap.add_argument('-r', type=registers, default=REGISTERS, metavar='FIRST:COUNT', help='place and number of the virtual registers')
    ap.add_argument('-k', type=pathlib.Path, help='keep the work files here')
    ap.add_argument('--interrupts', action='store_true',
                    help='run an interrupt handler after every instruction; leaves out interrupt-*, cases with SDCC, and '
                         'ops/*.ll and *-random.c, which would take up to an hour each: ops/arithmetic.rs, '
                         'backend/f32-arithmetic.c and memory/library.c call most of the runtime library')
    ap.add_argument('--emulator', help='run the cases on this mcs51-emu in place of ucsim')
    ap.add_argument('paths', nargs='*', type=pathlib.Path, default=[HERE / 'cases'])
    a = ap.parse_args()
    REGISTERS = a.r
    if a.emulator:
        EMULATOR = os.path.abspath(shutil.which(a.emulator) or ap.error(f'there is no program {a.emulator}'))
    files = sorted(f.resolve() for p in a.paths
                   for f in ([p] if p.is_file() else p.rglob('*')) if f.suffix in ('.ll', '.c', '.rs')
                   and not (a.interrupts and (f.name.startswith('interrupt-') or f.match('ops/*.ll') or f.match('*-random.c') or needs_sdcc(f))))
    if not has_sdcc() and (without := [f for f in files if needs_sdcc(f)]):
        print(f'{len(without)} files need SDCC, which is not here: no program sdcc or no {SDCC_LIBRARIES}')
        files = [f for f in files if f not in without]
    todo = [(c, l, r) for f in files for c in cases(f) for r in c.rams if a.m in (r, 'both')
            for l in a.O or c.levels or LEVELS[f.suffix[1:]] if l in (c.levels or l)]
    if not todo:
        raise SystemExit('no cases')
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(a.j) as pool:
        base = (a.k or pathlib.Path(tmp)).resolve()
        results = list(pool.map(lambda t: judge(*t[1], base / f'{t[0]:05}', a.interrupts), enumerate(todo)))
    bad = refused = 0
    for (case, level, ram), (wrong, _) in zip(todo, results):
        if wrong == TOO_FEW:
            refused += 1
        elif wrong:
            bad += 1
            print(f'FAIL {case} -O{level} {ram}: {wrong}')
    known = sum(c.kind == 'XFAIL' for c, _, _ in todo)
    ran = [r for _, r in results if r]
    print(f'{len(todo) - bad - refused} of {len(todo)} pass, {known} of them known failures; '
          + (f'{refused} need more virtual registers; ' if refused else '')
          + f'{sum(r.rom for r in ran)} bytes of code; '
          + f'{sum(r.need is None for r in ran)} programs without a known depth of the stack')
    sys.exit(bad > 0)


if __name__ == '__main__':
    main()
