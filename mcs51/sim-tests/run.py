#!/usr/bin/env python3
"""Builds the examples and the programs of sim-tests with cargo for the 8051, runs them in ucsim and checks them. The
programs of misuse must not build.

usage: run.py [-v] [-m xdata|idata|both] [NAME]...
       default: every program, with references to XDATA and with references to internal RAM; -v prints the size of each image

Assembly in support/NAME.s belongs to the program NAME. A program says in comments what to expect:
    // AT 20 ms: P1 = fe                    a register, after this time at 12 MHz
    // AT 20 ms: xdata 7c00 = 05 7f         bytes of XDATA (or `iram`)
    // AT 20 ms: state = Idle               what the processor does
    // AT 20 ms: uart = text\\r\\n            what the serial port has sent begins with this
    // WHENEVER TF0: P1 = 02                a register at last, whenever this bit is set: before each instruction of the
                                           first 2 ms, a run for each
    // CODE name: setb 144; ret             the instructions of a function; `jz @2` jumps to the third of them
    // CODE(xdata) name: movx a, @dptr; ret only where a reference means XDATA (or `idata`)
    // WANT name: setb 144; ret             the same, but the backend is known to do worse; an error once it does not
    // SIZE <= 300                          bytes of program memory, without the start-up
    // REJECT: text                         the build fails with a message that contains the text
    // XFAIL: text                          known to fail with a message that contains the text; an error once it works
    // XFAIL(xdata): text                   the same, only where a reference means this memory

Tools: MCS51_BIN and MCS51_RT as for corpus/run.py; MCS51_RUSTC, whose folder has the matching cargo as well.
"""
import argparse, concurrent.futures, os, pathlib, re, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
CRATE = HERE.parent
ROOT = CRATE.parent
BIN = pathlib.Path(os.environ.get('MCS51_BIN', ROOT / 'llvm/build/bin'))
RUSTC = pathlib.Path(os.environ.get('MCS51_RUSTC', ROOT / 'toolchain/bin/rustc'))
RT = os.environ.get('MCS51_RT', str(ROOT / 'rt/mcs51/libmcs51rt.a'))
TARGET = pathlib.Path(os.environ.get('CARGO_TARGET_DIR', CRATE / 'target'))
SFR = {'P0': 0x80, 'P1': 0x90, 'P2': 0xa0, 'P3': 0xb0, 'IE': 0xa8, 'PCON': 0x87}
BITS = {'TF0': 0x8d}


def tool(*cmd, **kw):
    r = subprocess.run([str(c) for c in cmd], capture_output=True, text=True, errors='replace', **kw)
    if r.returncode:
        sys.exit(f'{cmd[0]}: {r.stderr}')
    return r.stdout


def cargo(name, support, ram):
    """Builds the program `name`, where a reference means `ram`. Returns the messages of a build that failed."""
    link = ['-melf32-mcs51', RT, support / 'crt0.o', support / 'intrinsics.bc', f'-T{HERE}/support/sim.ld',
            '--gc-sections', '--no-check-sections', '--orphan-handling=error', '-mllvm', f'-mcs51-ram={ram}',
            *support.glob(f'{name}.o'), *os.environ.get('LINK_ARGS', '').split()]
    env = {**os.environ, 'RUSTC': str(RUSTC), 'RUSTC_BOOTSTRAP': '1', 'RUSTC_ICE': '0',
           'CARGO_TARGET_DIR': str(TARGET / ram), 'CARGO_TARGET_MCS51_UNKNOWN_NONE_LINKER': str(BIN / 'ld.lld'),
           'CARGO_TARGET_MCS51_UNKNOWN_NONE_RUSTFLAGS':
               ' '.join(['-Zunstable-options', '-Alinker_messages', *(f'-Clink-arg={a}' for a in link), *os.environ.get('RUST_ARGS', '').split()])}
    r = subprocess.run([RUSTC.parent / 'cargo', 'build', '--quiet', '--offline', '--release', '--target',
                        'mcs51-unknown-none', '-p', package(name), '--bin', name],
                       cwd=CRATE, env=env, capture_output=True, text=True, errors='replace')
    return r.stderr if r.returncode else ''


def package(name):
    [source] = CRATE.glob(f'*/src/bin/{name}.rs')
    return f'mcs51-{source.parts[-4]}'


def functions(elf):
    """The instructions of each function, as text without addresses. `@2` is a jump to the third instruction."""
    found, name = {}, None
    for line in tool(BIN / 'llvm-objdump', '-d', '--no-show-raw-insn', elf).splitlines():
        if m := re.match(r'[0-9a-f]+ <(.+)>:', line):
            # The backend marks loops with labels of its own.
            name = name if m[1].startswith('.L') else m[1]
            found.setdefault(name, {})
        elif m := re.match(r'\s+([0-9a-f]+):\s+(.+)', line):
            found[name][int(m[1], 16)] = re.sub(r'\s+', ' ', m[2]).strip()
    out = {}
    for name, code in found.items():
        index = {address: f'@{k}' for k, address in enumerate(code)}
        jump = lambda m: m[1] + index.get(int(m[2]), 'outside')
        out[name] = [re.sub(r'^((?:s|l|a)?jmp |(?:j|cj|dj)\w+ .*, |j\w+ )(\d+)$', jump, i) for i in code.values()]
    return out


def run(image, ms, out):
    """The state after `ms` milliseconds at 12 MHz: SFRs, XDATA, internal RAM and what the processor does. The serial
    output goes to `out`."""
    commands = f'step {round(ms * 12000)} clk\ndump sfr 0x80 0xff\ndump xram 0x7c00 0x7cff\ndump iram 0 0xff\nstate\nquit\n'
    log = subprocess.run(['s51', '-t', 'C52', '-X', '12M', '-S', f'uart=0,in=/dev/null,out={out}', image],
                         input=commands, capture_output=True, text=True, errors='replace', timeout=60).stdout
    sfr, xram, iram = {}, {}, {}
    for m in re.finditer(r'(?m)^0x([0-9a-f]{2,4}) +((?:[0-9a-f]{2} )+)', log):
        for k, byte in enumerate(m[2].split()):
            (xram if len(m[1]) == 4 else iram)[int(m[1], 16) + k] = int(byte, 16)
    for m in re.finditer(r'(?m)^0x([0-9a-f]{2}) \w+:.* 0x([0-9a-f]{2}) ', log):
        sfr[int(m[1], 16)] = int(m[2], 16)
    return {'sfr': sfr, 'xdata': xram, 'iram': iram, 'state': re.search(r'CPU state= (\w+)', log)[1]}


def judge(source, ram, work, verbose):
    bad = check(source, ram, work, verbose)
    if m := re.search(rf'(?m)^// XFAIL(?:\({ram}\))?: (.*)$', source.read_text()):
        if not bad:
            return ['works now, remove XFAIL']
        if m[1] in '\n'.join(bad):
            if verbose:
                print(f'{source.stem}: known to fail: {m[1]}')
            return []
    return bad


def check(source, ram, work, verbose):
    """What is wrong with a program, as lines."""
    name, text, bad = source.stem, source.read_text(), []
    messages = cargo(name, work.parent, ram)
    if rejects := re.findall(r'(?m)^// REJECT: (.*)$', text):
        missing = [r for r in rejects if r not in messages]
        return [f'not rejected with `{r}`' for r in missing] + [messages] * bool(missing and verbose)
    if messages:
        errors = [l.strip() for l in messages.splitlines() if 'error' in l]
        return ['does not build: ' + '\n    '.join(e[-400:] for e in errors[:6])]
    elf = TARGET / ram / f'mcs51-unknown-none/release/{name}.elf'
    size = sum(int(m[1]) for m in re.finditer(r'(?m)^\.(?:text|data) +(\d+)', tool(BIN / 'llvm-size', '-A', elf)))
    if verbose:
        print(f'{name} {ram}: {size} bytes')
    if (m := re.search(r'(?m)^// SIZE <= (\d+)', text)) and size > int(m[1]):
        bad.append(f'{size} bytes, more than {m[1]}')
    code = functions(elf)
    for kind, function, want in re.findall(rf'(?m)^ *// (CODE|WANT)(?:\({ram}\))? (\w+): (.*)$', text):
        got = '; '.join(code.get(function, ['no such function']))
        if kind == 'CODE' and got != want:
            bad.append(f'{function}: want {want}\n    got  {got}')
        elif kind == 'WANT' and got == want:
            bad.append(f'{function}: as wanted now, turn WANT into CODE')
        elif kind == 'WANT' and verbose:
            print(f'{name}: {function}: {got}\n    instead of {want}')
    image = work / f'{name}.ihx'
    tool(BIN / 'llvm-objcopy', '-O', 'ihex', elf, image)
    for m in re.finditer(r'(?m)^// AT ([\d.]+) ms: (?:(uart|state) = (.*)|(xdata|iram) (\w+) = (.*)|(\w+) = (\w+))$', text):
        out = work / f'{name}.uart'
        state = run(image, float(m[1]), out)
        if m[2] == 'state':
            want, got = m[3].encode(), state['state'].encode()
        elif m[2]:
            want = m[3].encode().decode('unicode_escape').encode()
            got = out.read_bytes()[:len(want)]
        elif m[4]:
            want = bytes.fromhex(m[6])
            got = bytes(state[m[4]].get(int(m[5], 16) + k, 0) for k in range(len(want)))
        else:
            want, got = bytes([int(m[8], 16)]), bytes([state['sfr'][SFR[m[7]]]])
        if got != want:
            bad.append(f'at {m[1]} ms: want {want if m[2] else want.hex(" ")}\n    got  {got if m[2] else got.hex(" ")}')
    for bit, register, value in re.findall(r'(?m)^// WHENEVER (\w+): (\w+) = (\w+)$', text):
        r = subprocess.run([TARGET / 'release/mcs51-whenever', elf, f'{BITS[bit]:x}', f'{SFR[register]:x}', value],
                           capture_output=True, text=True)
        if r.returncode:
            bad.append(f'{bit}: {r.stdout}{r.stderr}')
        elif verbose:
            print(f'{name}: {bit}: {r.stdout}', end='')
    if not re.search('// (AT|WHENEVER) ', text):
        bad.append('says nothing to expect at run time')
    return bad


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('-v', action='store_true')
    ap.add_argument('-m', choices=['xdata', 'idata', 'both'], default='both', help='what a reference means')
    ap.add_argument('names', nargs='*')
    a = ap.parse_args()
    sources = sorted(CRATE.glob('*/src/bin/*.rs'), key=lambda p: p.stem)
    sources = [s for s in sources if not a.names or s.stem in a.names]
    if not sources:
        sys.exit('no such program')
    failed = 0
    tool(RUSTC.parent / 'cargo', 'build', '--quiet', '--offline', '--release', cwd=HERE / 'whenever',
         env={**os.environ, 'RUSTC': str(RUSTC), 'CARGO_TARGET_DIR': str(TARGET)})
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(6) as pool:
        support = pathlib.Path(tmp)
        for assembly in HERE.glob('support/*.s'):
            tool(BIN / 'llvm-mc', '-triple=mcs51', '-filetype=obj', assembly, '-o', support / f'{assembly.stem}.o')
        tool(BIN / 'llvm-as', ROOT / 'rt/mcs51/intrinsics.ll', '-o', support / 'intrinsics.bc')
        todo = [(s, ram) for ram in ('xdata', 'idata') if a.m in (ram, 'both') for s in sources]
        work = [support / f'{s.stem}-{ram}' for s, ram in todo]
        for w in work:
            w.mkdir()
        for (source, ram), bad in zip(todo, pool.map(judge, *zip(*todo), work, [a.v] * len(work))):
            failed += bool(bad)
            for b in bad:
                print(f'FAIL {source.stem} {ram}: {b}')
    print(f'{len(todo) - failed} of {len(todo)} programs pass')
    sys.exit(failed > 0)


if __name__ == '__main__':
    main()
