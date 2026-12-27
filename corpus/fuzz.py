#!/usr/bin/env python3
"""Compiles random programs for the 8051, runs them in ucsim and sorts the failures by cause.

usage: fuzz.py [-j N] [-O LEVELS] [-m xdata|idata] [-r FIRST:COUNT] GENERATOR FROM TO
                                             seeds FROM to TO; one line per failure, then a summary
       fuzz.py ... --keep GENERATOR SEED     reduces a failure to corpus/cases/fuzz/GENERATOR-SEED, as XFAIL; SEED may
                                             also be the file of a program
       fuzz.py ... --like CAUSE GENERATOR FILE    whether a program fails like this, for reducing by hand
       fuzz.py ... --ir GENERATOR SEED       writes the module that the backend gets, a case for `--keep ir`
-m is what a plain pointer means, by default xdata. -r is as for run.py; a stored case does not say it.

GENERATOR   program                                  expected output from
    c       C without undefined behaviour            the generator itself; llubi while a case is reduced
    rust    safe Rust, as people write it            the same source, built by MCS51_RUSTC for the host
    ir      LLVM IR that the other two do not reach  llubi, the interpreter of LLVM that stops at undefined behaviour
    words   LLVM IR that uses the bytes of words     llubi
    mixed   Rust and C of SDCC that call each other  the generator itself; the virtual registers are 0x08:8 by default,
                                                     which leaves room for the parameters of C
    mir     machine functions for the passes that    the same functions without these passes
            run after register allocation

The same seed gives the same program. A failure is a kind and, where there is one, the message of the compiler without
numbers and names; equal ones count as one cause. The kinds:
    wrong result    has no message: reduce some of them to see what they share
    crash           the compiler stops at an error of its own
    rejected        the compiler refuses the program
    two memories    it refuses a reference that can mean a constant or RAM, as docs/adr/0003 decides; no defect
    too large       it refuses an object or a stack frame that internal RAM cannot hold; no defect
    registers       it refuses 128-bit arithmetic with 8 virtual registers; no defect
    hang, lost      the program does not halt, or jumps into erased code
    register lost   a register that a callee keeps is not kept
    stack           internal RAM is full; with -m idata no defect, unless a small program needs much
    depth           the program uses more stack than mcs51-ld computes: a defect of mcs51-ld
    oracle          the program itself is not valid: a mistake in the generator, not in the toolchain

--keep writes the failure into the case, `fails: KIND: MESSAGE`, by which a survey recognises it, and leaves `cause:` to be
filled in by hand. Three cases with one message are enough; it refuses a fourth.

The functions of `mir` do not run in ucsim but in fuzz/cpu.py, which also notes the order of volatile accesses, what memory
holds at each of them, and the use of anything that a call or an interrupt may change. The survey ends with how often each
peephole applied. --keep writes the reduced functions to mir-SEED.mir here, for a test in llvm/test/CodeGen/8051. Of the
options only -j counts.

--t51 builds the Rust programs with t51 instead, a second opinion on the oracle. It needs `cargo build` in the root and in
firmware/. Tools and their variables are those of run.py, and llubi and llvm-reduce in MCS51_BIN.
"""
import argparse, collections, concurrent.futures, os, pathlib, re, shlex, subprocess, sys, tempfile

import run

sys.path.insert(0, str(run.ROOT / 'fuzz'))
import gen, gen_ir, gen_mir, gen_mixed, gen_rust, gen_words, reduce

VECTORS = bytes(gen.VA + gen.VB)
STORE = run.HERE / 'cases/fuzz'
HALT = 4        # seconds; programs of the generators end in well under one


class Invalid(Exception):
    """The program has no defined result."""


class Failure(Exception):
    def __init__(self, kind, cause, detail=''):
        self.kind, self.cause, self.detail = kind, cause, detail

    def __str__(self):
        return f'{self.kind}: {self.cause}' if self.cause else self.kind


def interpret(ir, work):
    """The first bytes of the global @OUT when `main` ends, up to the last one that the program writes. `main` gives them to
    @result one by one."""
    outs = []
    # What is not written keeps the first value of @OUT; an uninitialized byte reads as another value for another seed.
    for seed, start in enumerate((0, 255)):
        fill = ', '.join([f'i8 {start}'] * gen_ir.ROOM)
        (work / 'ub.ll').write_text(re.sub(r'(?m)^(@OUT = .*\[\d+ x i8\]) zeroinitializer', lambda m: f'{m[1]} [{fill}]', ir))
        r = subprocess.run([run.BIN / 'llubi', '--verbose', '--max-steps=2000000', f'--seed={seed}', 'ub.ll'], cwd=work,
                           capture_output=True, text=True, errors='replace', timeout=60)
        log = r.stderr          # one line per instruction, with its value
        if r.returncode:
            why = [l for l in log.splitlines() if re.search('error|UB|Unrecog', l)]
            raise Invalid('llubi: ' + ' | '.join(l.strip() for l in why[-2:]))
        outs.append([int(x) & 255 for x in re.findall(r'(?m)^Entering function: result\n  i8 %\w+ = i8 (-?\d+)', log)])
    if [len(o) for o in outs] != [256, 256]:
        raise Invalid('writes poison')
    n = max((i + 1 for i, (x, y) in enumerate(zip(*outs)) if x != 0 or y != 255), default=0)
    if outs[0][:n] != outs[1][:n]:
        raise Invalid('leaves gaps in its output or depends on uninitialized memory')
    return bytes(outs[0][:n])


class C:
    suffix, levels, comment = '.c', '02', '//'

    def __init__(self, base):
        self.base = base

    def source(self, seed):
        return gen.Prog(seed).build().replace('#define XMEM\n', '#define XMEM __attribute__((address_space(4)))\n')

    def known(self, seed):
        p = gen.Prog(seed)
        p.build()
        return bytes(p.expect())

    def expect(self, text, work):
        ptr = r'\(\(volatile XMEM uint8_t \*\)0x7[CD]00\)'
        text = re.sub(rf'#define IN {ptr}', '#define IN (OUT + 256)', text)
        text = re.sub(rf'#define OUT {ptr}', f'static volatile uint8_t OUT[{gen_ir.ROOM}];', text)
        text = re.sub(r'#define AT\(high, low\) .*', '#define AT(high, low) IN[((uint16_t)(high) << 8 | (low)) - 0x7D00]', text)
        load = ''.join(f'  for (i = 0; i < 16; i++) IN[i] = vectors[{v}][i];\n  run_tests();\n' for v in (0, 1))
        rows = ', '.join('{' + ', '.join(map(str, VECTORS[k:k + 16])) + '}' for k in (0, 16))
        text += ('\nNOINLINE void result(uint8_t v) {}\nint main(void) {\n'
                 f'  static const uint8_t vectors[2][16] = {{{rows}}};\n  uint16_t i;\n{load}'
                 '  for (i = 0; i < 256; i++) result(OUT[i]);\n  return 0;\n}\n')
        (work / 'host.c').write_text(text)
        try:
            run.tool([run.CLANG, '--target=msp430-none-elf', '-O0', '-ffreestanding', '-w', '-Werror=implicit-function-declaration',
                      '-Werror=return-type', '-S', '-emit-llvm', 'host.c', '-o', 'host.ll'], work)
        except run.BuildError as e:
            raise Invalid(str(e))
        return interpret((work / 'host.ll').read_text(), work)

    def reduce(self, text, fails, pool, width, log):
        at = text.index('static uint16_t (*const HF[2])')     # the prelude above stays
        return text[:at] + reduce.reduce(text[at:], lambda t: fails(text[:at] + t), pool, width, log)


class Rust:
    suffix, levels, comment = '.rs', 'z', '//'

    def __init__(self, base):
        self.base = base
        run.tool([run.RUSTC, '--edition=2024', '--crate-type=rlib', '--crate-name=io', '-O', run.HERE / 'support/io_host.rs',
                  '-o', base / 'libio.rlib'], base)

    def source(self, seed):
        return gen_rust.Program(seed).src

    known = None

    def expect(self, text, work):
        (work / 'host.rs').write_text(text)
        try:
            run.tool([run.RUSTC, '--edition=2024', '--cap-lints=allow', '-Coverflow-checks=on', '-Cdebug-assertions=on',
                      f'--extern=io={self.base}/libio.rlib', 'host.rs', '-o', 'host'], work)
        except run.BuildError as e:
            raise Invalid(str(e))
        try:
            r = subprocess.run([work / 'host'], input=VECTORS, capture_output=True, timeout=HALT)
        except subprocess.TimeoutExpired:
            raise Invalid('does not end')
        if r.returncode:
            raise Invalid('panics: ' + r.stderr.decode(errors='replace')[:200].replace('\n', ' '))
        return r.stdout

    def reduce(self, text, fails, pool, width, log):
        return reduce.reduce(text, fails, pool, width, log)


class IR:
    suffix, levels, comment = '.ll', '02', ';'
    known = None

    def __init__(self, base):
        self.base = base

    def source(self, seed):
        return gen_ir.Program(seed).src

    def expect(self, text, work):
        return interpret(gen_ir.hosted(text, VECTORS, run.DATALAYOUT), work)

    def reduce(self, text, fails, pool, width, log):
        """llvm-reduce, with `--like` as its test."""
        layout = f'target datalayout = "{run.DATALAYOUT}"\n'
        (self.base / 'all.ll').write_text(layout + text)
        test = self.base / 'like.sh'
        test.write_text(f'#!/bin/sh\nexec {shlex.join(self.like)} "$1" > /dev/null 2>&1\n')
        test.chmod(0o755)
        run.tool([run.BIN / 'llvm-reduce', f'--test={test}', f'-j={width}', '-o', 'small.ll', 'all.ll'], self.base, 1800)
        small = (self.base / 'small.ll').read_text()
        return re.sub(r"^; ModuleID.*\n|^source_filename.*\n|^target datalayout.*\n", '', small, flags=re.M).lstrip()


class Words(IR):
    def source(self, seed):
        return gen_words.Program(seed).src


class Mixed:
    suffix, levels, comment, registers = '.rs', 'z', '//', (0x08, 8)
    known = None

    def __init__(self, base):
        if not run.has_sdcc():
            raise SystemExit(f'the generator mixed needs SDCC: there is no program sdcc or no {run.SDCC_LIBRARIES}')

    def source(self, seed):
        return gen_mixed.Program(seed).source()

    def expect(self, text, work):
        return gen_mixed.expected(text)

    def reduce(self, text, fails, pool, width, log):
        """Leaves out calls, with the functions on both sides."""
        i, step = 0, len(gen_mixed.calls(text))
        while step:
            numbers = gen_mixed.calls(text)
            log(f'{len(numbers)} calls')
            smaller = gen_mixed.without(text, numbers[i:i + step])
            if len(numbers) > step and i < len(numbers) and fails(smaller):
                text = smaller
            elif (i := i + step) >= len(numbers):
                i, step = 0, step // 2
        return text


class MIR:
    """Machine functions, not programs: they run in the interpreter of gen_mir.py, with the passes and without them."""
    suffix, levels, known = '.mir', '2', None

    def __init__(self, base):
        self.base, self.applied = base, collections.Counter()

    def source(self, seed):
        return gen_mir.Module(seed).text

    def build(self, source, work, name, *options):
        """The code from address 0 on, the symbols, and how often each peephole applies."""
        r = subprocess.run([str(run.BIN / 'llc'), '-mtriple=mcs51', *options, '-filetype=obj', source, '-o', f'{name}.o'],
                           cwd=work, capture_output=True, text=True)
        if r.returncode:
            why = re.findall(r'\*\*\* Bad machine code: (.*) \*\*\*|(.*(?:error:|Assertion).*)', r.stderr)
            raise run.BuildError(f'llc: LLVM ERROR: {"".join(why[0]) if why else r.stderr[:200]}')
        applied = {what: int(n) for n, what in re.findall(r'(?m)^ *(\d+) mcs51-peephole +- (.*)$', r.stderr)}
        places = [f'--defsym={g}={at}' for g, at in gen_mir.callees(source.read_text()).items()] + ['--defsym=port=0x90', run.RT]
        run.tool([run.BIN / 'ld.lld', '-m', 'elf32-mcs51', '-T', run.HERE / 'support/xdata.ld', '-e', '0',
                  '--defsym=__mcs51_registers=0x30', '--defsym=__mcs51_registers_end=0x48', f'{name}.o', *places, '-o', 't.elf'],
                 work)
        run.tool([run.BIN / 'llvm-objcopy', '-O', 'binary', '-j', '.text', 't.elf', 't.bin'], work)
        return (b'\xa5' * 0x30 + (work / 't.bin').read_bytes(), run.symbols(work)), applied

    def judge(self, source, work):
        # The sharing of branch islands has no name and is the only one of these passes behind the branch relaxation.
        text = source.read_text()
        relaxed, plain = work / 'relaxed.mir', work / 'plain.mir'
        plain.write_text(gen_mir.plain(text))
        try:
            run.tool([run.BIN / 'llc', '-mtriple=mcs51', '-verify-machineinstrs', '-start-before=branch-relaxation',
                      '-stop-after=branch-relaxation', plain, '-o', relaxed], work)
            before, _ = self.build(relaxed, work, 'without', '-start-before=funclet-layout')
        except run.BuildError as e:
            raise Invalid(str(e))
        passes = f'-start-after={"stack-slot-coloring" if gen_mir.is_early(text) else "patchable-function"}'
        try:
            after, applied = self.build(source, work, 'with', passes, '-stats')
        except run.BuildError as e:
            raise Failure(*cause(str(e)))
        self.applied.update(applied)
        try:
            different = list(gen_mir.compare(text, before, after))
        except gen_mir.Undefined as e:
            raise Invalid(str(e))
        if different:
            raise Failure('wrong result', '', '; '.join(f'{name} {how}' for name, how in different))
        try:
            self.build(source, work, 'verified', passes, '-verify-machineinstrs')
        except run.BuildError as e:
            raise Failure(*cause(str(e)))

    def reduce(self, text, fails, pool, width, log):
        """Leaves out functions, then lines."""
        head, *functions = re.split(r'(?m)^(?=---\n)', text)

        def alone(f):
            name = re.search(r'(?m)^name: +(\w+)', f)[1]
            return re.sub(rf'(?m)^  define void @(?!{name}\().*\n', '', head) + f
        small = next((t for t in map(alone, functions) if fails(t)), text)
        head, *functions = re.split(r'(?m)^(?=---\n)', small)
        lines = ''.join(functions).splitlines(True)
        size = len(lines)
        while size:
            at = 0
            while at < len(lines):
                less = lines[:at] + lines[at + size:]
                if fails(head + ''.join(less)):
                    lines = less
                    log(f'{len(lines)} lines')
                else:
                    at += size
            size //= 2
        return head + ''.join(lines)


GENERATORS = {'c': C, 'rust': Rust, 'ir': IR, 'words': Words, 'mixed': Mixed, 'mir': MIR}


def cause(message):
    """The kind of a build failure, and the message without what differs from program to program."""
    if 'no end after' in message:
        return 'hang', message
    parts = [p for p in re.sub(r'^[\w.-]+: ', '', message).split(' | ') if not re.search(r'linking with|aborting due to|PLEASE submit', p)]
    if not parts:
        return 'crash', (re.findall(r'SIG[A-Z]+', message) or [message])[0]
    text = parts[0]
    kind = 'too large' if re.search(r'cannot fit in internal RAM|do not fit below 0x80|object in internal RAM can have|will not fit in region', text) else \
        'registers' if run.TOO_FEW in text else \
        'crash' if re.search(r'LLVM ERROR|Assertion|UNREACHABLE', text) else \
        'two memories' if 'must have one memory' in text else 'rejected'
    text = re.sub(r'.*(Assertion `)', r'\1', text)
    text = re.sub(r'^(?:= note: )?(?:[\w.-]+: )?(?:error: |LLVM ERROR: )*(?:<unknown>:0:0: )?', '', text)
    text = re.sub(r'in function \S+ .*?\(.*?\): ', '', text)
    text = re.sub(r',? ?\bt\d+(?::\d+)?:?|,? ?Constant:\w+<-?\w+>', '', text)     # nodes of the selection DAG
    text = re.sub(r"'(?:<|case|core|_|anon|alloc|f\d|t\d|run_)[^']*'(?: \(\"[^\"]*\"\))?", 'NAME', text)
    text = re.sub(r'(?:/[\w.+-]+)+/', '', text)
    text = re.sub(r'%[\w.]+', '%x', text)
    text = re.sub(r"\b_[RZ]\w+|\b(?:anon|alloc|f|t)[._]?[0-9a-f.]*\d\b", 'NAME', text)
    return kind, re.sub(r'(?<![iuf])\b\d+\b', 'N', text).strip(' ,')[:160]


def attempt(source, work, level, want, ram, t51):
    """Raises Failure unless the 8051 computes `want`."""
    try:
        if t51:
            build_t51(source, work, level)
        else:
            run.build(source, work, level, ram=ram)
    except run.BuildError as e:
        raise Failure(*cause(str(e)))
    if t51:
        got = simulate_t51(work, len(want))
    else:
        r = run.simulate(work, HALT)
        if r.problem:
            kind = 'register lost' if 'changed for' in r.problem else 'depth' if 'mcs51-ld computes' in r.problem else \
                'stack' if 'stack' in r.problem else 'hang' if 'halt' in r.problem else \
                'lost' if 'erased' in r.problem else 'wrong result'
            raise Failure(kind, '' if kind == 'hang' else re.sub(r'\d+', 'N', r.problem) if kind in ('stack', 'depth') else r.problem)
        got = r.out[:len(want)]
        if got != want and r.overflow:
            raise Failure('stack', re.sub(r'\d+', 'N', r.overflow))
    if got != want:
        raise Failure('wrong result', '')


def build_t51(source, work, level):
    """work/t.t51/image.ihx, from a Rust program."""
    deps = run.ROOT / 'firmware/target/msp430-none-elf/debug/build'
    libraries = [(c, f) for c in ('core', 'compiler_builtins') for f in sorted(deps.glob(f'{c}/*/out/lib*.r*'))]
    if len(libraries) != 4:
        raise SystemExit(f'{deps}: no `core`, or more than one; run `cargo build` in firmware/')
    extern = [a for c, f in libraries for a in (f'--extern=noprelude:{c}={f}', f'-Ldependency={f.parent}')]
    toolchain = re.search(r'channel = "(.*?)"', (run.ROOT / 'firmware/rust-toolchain.toml').read_text())[1]
    rustc = ['rustc', f'+{toolchain}', '--edition=2024', '--target=msp430-none-elf', f'-Copt-level={level}', '-Ccodegen-units=1',
             '-Zunstable-options', '-Cpanic=immediate-abort', '-Zlocation-detail=none', '-Zfmt-debug=none', '-Awarnings', *extern]
    access = ('fn io_read(address: u16) -> u8 { unsafe { (address as *const u8).read_volatile() } }\n'
              'fn io_write(address: u16, value: u8) { unsafe { (address as *mut u8).write_volatile(value) } }')
    io = (run.HERE / 'support/io.rs').read_text()
    work.mkdir(parents=True, exist_ok=True)
    (work / 'io.rs').write_text(re.sub(r'unsafe extern "Rust" \{.*?\n\}', access, io, flags=re.S))
    run.tool([*rustc, '--crate-type=rlib', '-Clinker-plugin-lto', 'io.rs', '-o', 'libio.rlib'], work)
    r = subprocess.run([*rustc, '-Clto=fat', '-Clinker-plugin-lto', '-Clinker-flavor=ld', f'-Clinker={run.ROOT}/target/debug/t51-ld',
                        f'-Clink-arg=--t51-image=harness={run.HERE}/support/t51.c', '--extern=io=libio.rlib', source, '-o', 't'],
                       cwd=work, capture_output=True, text=True, errors='replace')
    if r.returncode:
        # rustc quotes what t51-ld says; the reason is on the lines after its first.
        said = [l.strip() for l in r.stderr.partition('t51-ld: ')[2].splitlines()[1:] if l.strip()] or r.stderr.splitlines()
        raise run.BuildError('error: ' + said[0])


def simulate_t51(work, n):
    try:
        log = subprocess.run(['s51', '-t', '8052', '-I', 'if=xram[0xffff]', 't.t51/image.ihx'], cwd=work, text=True, errors='replace',
                             input='run\ndump xram 0x7c00 0x7cff\nquit\n', capture_output=True, timeout=HALT).stdout
    except subprocess.TimeoutExpired:
        raise Failure('hang', '')
    if 'Program stopped itself' not in log:
        raise Failure('hang', 'stopped elsewhere')
    return bytes(int(b, 16) for m in re.finditer(r'(?m)^0x7c[0-9a-f]{2} +((?:[0-9a-f]{2} ){8})', log) for b in m[1].split())[:n]


class Bench:
    """Runs programs of one generator, each in its own folder."""
    def __init__(self, name, base, ram, t51):
        self.name, self.ram = name, ram
        self.gen, self.base, self.t51 = GENERATORS[name](base), base, t51
        self.compared = []      # bytes of output that each passing program got right; for mir, functions

    def expect(self, text, work):
        want = self.gen.expect(text, work)
        if not want:
            raise Invalid('no output')
        return want

    def judge(self, text, level, want=None, first=None):
        """The failure of a program or None. With `first`, a compiler failure of that kind needs no expected output yet."""
        with tempfile.TemporaryDirectory(dir=self.base) as work:
            work = pathlib.Path(work)
            source = work / f'case{self.gen.suffix}'
            source.write_text(text)
            try:
                if self.name == 'mir':
                    self.gen.judge(source, work)
                    self.compared.append(text.count('\n---\n'))
                    return None
                if first and first.kind in ('crash', 'rejected'):
                    try:
                        attempt(source, work, level, b'', self.ram, self.t51)
                        return None
                    except Failure as e:
                        if str(e) != str(first):
                            return e
                        self.expect(text, work)
                        return e
                want = want or self.expect(text, work)
                attempt(source, work, level, want, self.ram, self.t51)
                self.compared.append(len(want))
            except Invalid as e:
                return Failure('oracle', cause(str(e))[1])
            except Failure as e:
                return e
        return None

    def seed(self, seed, level):
        return self.judge(self.gen.source(seed), level, self.gen.known(seed) if self.gen.known else None)


def stored():
    """Failures that have a case already: the failure -> names of the cases."""
    found = collections.defaultdict(list)
    for f in sorted(STORE.iterdir()):
        for text in re.findall(r'(?m)^(?://|;) fails: (.*)$', f.read_text()):
            found[text].append(f.name)
    return found


def survey(bench, name, todo, jobs):
    failures, known = collections.defaultdict(list), stored()
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for (seed, level), bad in zip(todo, pool.map(lambda t: bench.seed(*t), todo)):
            if bad:
                print(f'{name} {seed} -O{level}: {bad}{" (" + bad.detail + ")" if bad.detail else ""}', flush=True)
                failures[bad.kind, str(bad)].append((seed, level))
    kinds = collections.Counter()
    for (kind, _), seeds in failures.items():
        kinds[kind] += len(seeds)
    right = sorted(bench.compared) or [0]
    several = len({l for _, l in todo}) > 1
    print(f'\n{len(todo)} programs, {len(todo) - sum(kinds.values())} pass; '
          f'they compare {sum(right)} {"functions" if name == "mir" else "bytes"}, {right[0]} to {right[-1]} each')
    if name == 'mir':
        for what in sorted(bench.gen.applied):
            print(f'{bench.gen.applied[what]:8} {what}')
    for kind, n in kinds.most_common():
        print(f'{n:6} {kind}')
        for (k, text), seeds in sorted(failures.items(), key=lambda x: -len(x[1])):
            if k == kind:
                where = ' '.join(f'{s}{"/" + l if several else ""}' for s, l in seeds[:6])
                print(f'       {len(seeds):6} {text.removeprefix(kind).removeprefix(": ") or "-"}'
                      + f'\n              seeds {where}{" ..." if len(seeds) > 6 else ""}'
                      + (f'; stored as {", ".join(known[text][:3])}' if ': ' in text and text in known else ''))
    return any(k not in ('two memories', 'too large', 'registers') for k in kinds)


def module(bench, seed, level):
    """The module that the backend gets for a seed or a file, as a case for the generator ir."""
    path = pathlib.Path(seed)
    text, name = (bench.gen.source(int(seed)), f'{bench.name}-{seed}') if seed.isdigit() else (path.read_text(), path.stem)
    work = bench.base / 'module'
    work.mkdir()
    source = work / f'case{bench.gen.suffix}'
    source.write_text(text)
    try:
        run.build(source, work, level, ['-Clink-arg=--save-temps'] if source.suffix == '.rs' else [], bench.ram)
    except run.BuildError as e:
        print(e, file=sys.stderr)
    made = next(work.glob('*.precodegen.bc'), work / 't.ll')
    ir = run.tool([run.BIN / 'llvm-dis', made, '-o', '-'], work) if made.suffix == '.bc' else made.read_text()
    ir = re.sub(r'(?m)^(?:; ModuleID|source_filename|target datalayout|\^\d+ = ).*\n', '', ir)
    # llubi does not know this one; `false` is always a valid answer.
    ir = re.sub(r'(?:tail )?call i1 @llvm\.is\.constant\.\w+\(.*?\)', 'icmp eq i8 0, 1', ir)
    pathlib.Path(f'{name}.ll').write_text(ir)
    print(f'{name}.ll')


def keep(bench, name, seed, levels, jobs):
    """Reduces the program of a seed, or the one in a file, and stores it."""
    if seed.isdigit():
        text = bench.gen.source(int(seed))
        path = (pathlib.Path() if name == 'mir' else STORE) / f'{name}-{seed}{bench.gen.suffix}'
    else:
        text = re.sub(r'(?m)^(?://|;) (?:RUN|XFAIL|fails|cause)\b.*\n', '', pathlib.Path(seed).read_text())
        path = STORE / pathlib.Path(seed).name
    level = next((l for l in levels if bench.judge(text, l)), None)
    if level is None:
        raise SystemExit(f'{name} {seed} passes')
    first = bench.judge(text, level)
    if first.kind == 'oracle':
        raise SystemExit(f'{name} {seed}: {first}')
    print(f'{name} {seed} -O{level}: {first}', file=sys.stderr)
    if first.cause and len(same := set(stored()[str(first)]) - {path.name}) >= 3:
        raise SystemExit(f'has cases already: {", ".join(sorted(same))}')
    bench.gen.like = [sys.executable, os.path.abspath(__file__), f'-O{level}', f'-m{bench.ram}',
                      '-r%d:%d' % run.REGISTERS, '--like', str(first), name]
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        small = bench.gen.reduce(text, lambda t: str(bench.judge(t, level, first=first)) == str(first), pool, jobs,
                                 lambda s: print(f'\r{s}      ', end='', file=sys.stderr, flush=True))
    print(file=sys.stderr)
    if name == 'mir':
        path.write_text(small)
        print(path, bench.judge(small, level).detail, sep='\n')
        return
    small = re.sub(r'\n{3,}', '\n\n', small).lstrip()
    with tempfile.TemporaryDirectory(dir=bench.base) as work:
        want = bench.expect(small, pathlib.Path(work))
    failing = ''.join(l for l in dict.fromkeys(bench.gen.levels + level) if bench.judge(small, l))
    where = ('' if bench.ram == 'xdata' else f'({bench.ram})') + ('' if failing == bench.gen.levels else f' -O{failing}')
    c = bench.gen.comment
    path.write_text(f'{c} XFAIL{where}: => {want.hex(" ")}\n{c} fails: {first}\n{c} cause: not looked into\n{small}')
    print(path)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('-j', type=int, default=8)
    ap.add_argument('-O', help='optimization levels; default: 0 and 2 for c, ir and words, z for rust')
    ap.add_argument('-m', choices=['xdata', 'idata'], default='xdata', help='what plain pointers mean')
    ap.add_argument('-r', type=run.registers, metavar='FIRST:COUNT', help='the virtual registers')
    ap.add_argument('--t51', action='store_true', help='build with t51; only for rust')
    ap.add_argument('--like', metavar='CAUSE', help='with a file for SEED: exit 0 if it fails like this, 1 if not')
    ap.add_argument('--ir', action='store_true', help='write the module that the backend gets for one program')
    ap.add_argument('--keep', action='store_true', help='reduce one failure and store it')
    ap.add_argument('generator', choices=GENERATORS)
    ap.add_argument('seeds', nargs='+', metavar='SEED')
    a = ap.parse_args()
    if len(a.seeds) != (1 if a.keep or a.like or a.ir else 2) or a.t51 and (a.generator != 'rust' or a.keep):
        ap.error('wrong arguments')
    levels = a.O or GENERATORS[a.generator].levels
    run.REGISTERS = a.r or getattr(GENERATORS[a.generator], 'registers', run.REGISTERS)
    with tempfile.TemporaryDirectory() as tmp:
        bench = Bench(a.generator, pathlib.Path(tmp).resolve(), a.m, a.t51)
        if a.ir:
            return module(bench, a.seeds[0], levels[-1])
        if a.keep:
            return keep(bench, a.generator, a.seeds[0], levels, a.j)
        if a.like:
            bad = bench.judge(pathlib.Path(a.seeds[0]).read_text(), levels[0], first=Failure(*(a.like.split(': ', 1) + [''])[:2]))
            print(bad or 'passes')
            sys.exit(str(bad) != a.like)
        todo = [(s, l) for s in range(int(a.seeds[0]), int(a.seeds[1]) + 1) for l in levels]
        sys.exit(survey(bench, a.generator, todo, a.j))


if __name__ == '__main__':
    main()
