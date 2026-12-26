#!/usr/bin/env python3
"""Tests of the toolchain as its user sees it: cargo builds small programs, ucsim runs their images.

usage: rust/test.py [-t FOLDER] [unittest arguments, such as -k PATTERN]
  -t FOLDER  test this toolchain. Without it, rust/build.sh makes two new ones first (what it needs, it says itself).
Needs s51, the simulator of ucsim, and llvm-mc of llvm/build. `cargo` is started from the folder itself, so rustup stays as it is.
"""
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

RUST = pathlib.Path(__file__).resolve().parent
REPO = RUST.parent
TARGET = 'mcs51-unknown-none'
MC = pathlib.Path(os.environ.get('MCS51_BIN', REPO / 'llvm/build/bin')) / 'llvm-mc'

MANIFEST = '[package]\nname = "app"\nversion = "0.1.0"\nedition = "2024"\n[features]\nother = []\n[workspace]\n' \
           '[profile.release]\nopt-level = "z"\n'
CONFIG = f'[build]\ntarget = "{TARGET}"\n'
PROFILE_HERE = 'fn main() {\n    println!("cargo::rustc-link-search={}", env!("CARGO_MANIFEST_DIR"));\n' \
               '    println!("cargo::rerun-if-changed=mcs51.toml");\n}\n'
HEAD = '#![no_std]\n#![no_main]\n#[panic_handler]\nfn panic(_: &core::panic::PanicInfo) -> ! { loop {} }\n'


def program(body, items=''):
    """A program that runs `body` and then stops. `out(byte)` stores the next result in OUT."""
    return HEAD + '''
        #[unsafe(no_mangle)] static mut OUT: [u8; 32] = [0; 32];
        #[unsafe(no_mangle)] static mut COUNT: u8 = 0;
        #[inline(never)]
        fn out(byte: u8) {
            unsafe {
                let n = (&raw mut COUNT).read_volatile();
                (&raw mut OUT).cast::<u8>().add(n as usize).write_volatile(byte);
                (&raw mut COUNT).write_volatile(n + 1);
            }
        }
    ''' + items + '#[unsafe(no_mangle)] extern "C" fn main() -> ! {\n' + body + '\nloop {}\n}\n'


def cargo(folder, *args, toolchain=None, target=None):
    """Runs cargo as rustup would: with the tools of one toolchain, and without settings of the tester. `target` is the
    folder for the results, also for a cargo that a test starts."""
    env = {k: v for k, v in os.environ.items() if not k.startswith(('RUST', 'MCS51', 'CARGO_'))}
    tools = str(toolchain or Project.toolchain)
    env |= {'PATH': f'{tools}/bin:/usr/bin:/bin'}
    # cargo finds `cargo-clippy` in ~/.cargo/bin first. With rustup that is a proxy, which would take the default toolchain.
    env |= {'RUSTUP_TOOLCHAIN': tools}
    env |= {k: os.environ[k] for k in ('CARGO_HOME', 'CARGO_NET_OFFLINE') if k in os.environ}
    env |= {'CARGO_TARGET_DIR': str(target)} if target else {}
    return subprocess.run(['cargo', *args], cwd=folder, env=env, text=True, capture_output=True)


class Project:
    """A package in a folder of its own, removed at the end of the test."""

    toolchain: pathlib.Path

    def __init__(self, test, files):
        self.path = pathlib.Path(tempfile.mkdtemp(prefix='mcs51-test-'))
        test.addCleanup(shutil.rmtree, self.path)
        self.write({'Cargo.toml': MANIFEST, '.cargo/config.toml': CONFIG, **files})
        self.test = test

    def write(self, files):
        for name, text in files.items():
            (self.path / name).parent.mkdir(parents=True, exist_ok=True)
            (self.path / name).write_text(text)

    def build(self, *args, **kwargs):
        """Builds without a warning and returns the folder of the results."""
        args = args or ('--release',)
        r = cargo(self.path, 'build', *args, **kwargs)
        if r.returncode:
            raise AssertionError(r.stderr)
        self.test.assertNotIn('warning', r.stderr)
        return self.path / 'target' / TARGET / ('release' if '--release' in args else 'debug')

    def rejected(self, *args):
        """The messages of a build that must fail, and must leave no image."""
        r = cargo(self.path, 'build', '--release', *args)
        self.test.assertNotEqual(r.returncode, 0, 'builds, but must be rejected')
        self.test.assertEqual([p for p in self.path.glob('target/**/*') if p.suffix in ('.hex', '.elf')], [])
        return r.stderr


def symbols(image):
    table = {}
    for line in image.with_suffix('.map').read_text().splitlines():
        if m := re.match(r' *([0-9a-f]+) +[0-9a-f]+ +[0-9a-f]+ +\d+ .{12} {17}(\S+)$', line):
            table[m[2]] = int(m[1], 16)
    return table


def simulate(image, address, size, steps=100000):
    """XDATA from `address` after `steps` instructions of the Intel HEX file `image`. RAM starts with any contents."""
    commands = f'step {steps}\ndump xram {address} {address + size - 1}\nquit\n'
    log = subprocess.run(['s51', '-t', '8052', image], input=commands, text=True, capture_output=True, errors='replace',
                         timeout=60).stdout
    dump = {}
    for m in re.finditer(r'(?m)^0x([0-9a-f]{4}) +((?:[0-9a-f]{2} )+)', log.split('Simulated')[-1]):
        dump |= {int(m[1], 16) + i: int(b, 16) for i, b in enumerate(m[2].split())}
    return bytes(dump[address + i] for i in range(size))


def simulate_symbol(image, name, size):
    """`size` bytes of XDATA from the variable `name` when the program has stopped."""
    return simulate(image, symbols(image)[name], size)


def results(image):
    """What a `program` passed to `out`."""
    at = symbols(image)
    count = simulate(image, at['COUNT'], 1)[0]
    return simulate(image, at['OUT'], count) if count else b''


def internal_ram(image):
    """Internal RAM when the program stops. mcs51-emu takes the memory of the chip from the ELF file beside `image`: using
    any other is an error, and RAM starts with any contents."""
    r = subprocess.run([Project.toolchain / 'bin/mcs51-emu', '--dump', image.with_suffix('.elf')], text=True,
                       capture_output=True, timeout=60)
    if r.returncode:
        raise AssertionError(r.stderr)
    return bytes.fromhex(''.join(re.findall(r'(?m)^iram 0x\w+: (.*)$', r.stderr)))


def emulate(image, name, size):
    """`size` bytes of internal RAM from the variable `name` when the program stops."""
    at = symbols(image)[name]
    return internal_ram(image)[at:at + size]


def code(image):
    """The bytes of an Intel HEX file by address."""
    out = {}
    for line in image.read_text().splitlines():
        record = bytes.fromhex(line[1:])
        assert sum(record) & 0xff == 0, f'checksum of {line}'
        if record[3] == 0:
            out |= {int.from_bytes(record[1:3], 'big') + i: b for i, b in enumerate(record[4:-1])}
    return out


class Hello(unittest.TestCase):
    """examples/hello, in its place, because it uses the crate `mcs51` beside it."""

    def cargo(self, *args):
        """Runs cargo without an error and returns its output and the folder of the results."""
        target = pathlib.Path(tempfile.mkdtemp(prefix='mcs51-test-'))
        self.addCleanup(shutil.rmtree, target)
        r = cargo(REPO / 'examples/hello', *args, target=target)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return r, target

    def greets(self, profile):
        _, target = self.cargo('build', '--locked', '--profile', profile)
        image = target / TARGET / ('debug' if profile == 'dev' else profile) / 'hello.hex'
        subprocess.run(['s51', '-t', 'C52', '-X', '11.0592M', '-S', f'uart=0,in=/dev/null,out={target}/sent', image],
                       input='step 1 s\nquit\n', text=True, capture_output=True, timeout=60)
        self.assertEqual((target / 'sent').read_bytes(), b'Hello, 8051!\r\n')

    def test_release(self):
        self.greets('release')

    def test_dev(self):
        self.greets('dev')

    def test_on_a_chip_with_nothing_but_128_bytes(self):
        """The same package with another profile."""
        files = {f: (REPO / 'examples/hello' / f).read_text() for f in ('src/main.rs', 'build.rs', '.cargo/config.toml')}
        manifest = (REPO / 'examples/hello/Cargo.toml').read_text()
        files['Cargo.toml'] = re.sub(r'(?m)^(members|default-members) = .*\n', '', manifest).replace('../../mcs51', f'{REPO}/mcs51')
        p = Project(self, {**files, 'mcs51.toml': InternalRam.SMALL + '[code]\nranges = [[0, 0x0fff]]\n'})
        r = cargo(p.path, 'run', '--release')
        self.assertEqual((r.returncode, r.stdout), (0, 'Hello, 8051!\n'), r.stderr)

    def test_cargo_run(self):
        r, _ = self.cargo('run', '--locked', '--release')
        self.assertEqual(r.stdout, 'Hello, 8051!\n')
        self.assertRegex(r.stderr, r'the program stops at 0x[0-9a-f]{4} \(main\+')

    def test_cargo_test(self):
        r, _ = self.cargo('test', '--locked')
        self.assertIn('test result: ok. 2 passed; 0 failed', r.stdout)


class Outputs(unittest.TestCase):
    def test_all_files_hold_the_same_image(self):
        folder = Project(self, {'src/main.rs': program('out(7);')}).build()
        image = code(folder / 'app.hex')
        binary = (folder / 'app.bin').read_bytes()
        self.assertEqual(len(binary), max(image) + 1)
        self.assertEqual({a: binary[a] for a in image}, image)
        self.assertIn(f'CODE   {len(image):6}', (folder / 'app.size').read_text())
        self.assertTrue((folder / 'app.elf').exists())

    def test_image_follows_the_features(self):
        """cargo links nothing when it goes back to features it has built before."""
        p = Project(self, {'src/main.rs': program('out(if cfg!(feature = "other") { 2 } else { 1 });')})
        for features, expected in [((), 1), (('--features', 'other'), 2), ((), 1), (('--features', 'other'), 2)]:
            folder = p.build('--release', *features)
            self.assertEqual(results(folder / 'app.hex'), bytes([expected]))

    def test_the_target_can_be_an_argument_of_cargo(self):
        p = Project(self, {'src/main.rs': program('out(7);'), '.cargo/config.toml': ''})
        self.assertEqual(results(p.build('--release', '--target', TARGET) / 'app.hex'), b'\7')

    def test_examples_have_a_folder_of_their_own(self):
        p = Project(self, {'src/main.rs': program('out(1);'), 'examples/app.rs': program('out(2);')})
        for _ in range(2):
            p.build('--release', '--bins')
            folder = p.build('--release', '--examples')
            self.assertEqual(results(folder / 'app.hex'), b'\1')
            self.assertEqual(results(folder / 'examples/app.hex'), b'\2')


class Rust(unittest.TestCase):
    def run_program(self, *args, **files):
        folder = Project(self, {'src/main.rs': program(*args), **files}).build()
        return results(folder / 'app.hex')

    def test_statics_have_their_values(self):
        self.assertEqual(self.run_program(
            'unsafe { for p in [&raw mut SET, &raw mut CLEAR] { out(p.read_volatile()); } }',
            '#[unsafe(no_mangle)] static mut SET: u8 = 0xa5; #[unsafe(no_mangle)] static mut CLEAR: u8 = 0;'),
            b'\xa5\0')

    def test_references_to_locals(self):
        """A plain reference means the RAM of the profile, and locals live there, at any size."""
        self.assertEqual(self.run_program(
            '''let mut a = [1u8; 300];
            fill(&mut a, 7);
            let last = if a[0] == 7 { a.iter_mut().last() } else { None };
            if let Some(x) = last { *x += 1; }
            out(a[44]); out(a[299]);''',
            '#[inline(never)] fn fill(to: &mut [u8], x: u8) { for (i, t) in to.iter_mut().enumerate() { *t = x + (i >> 8) as u8; } }'),
            bytes([7, 9]))

    def test_c_types_are_those_of_sdcc(self):
        self.assertEqual(self.run_program('''
            use core::ffi::*;
            out(size_of::<c_short>() as u8); out(size_of::<c_int>() as u8); out(size_of::<c_long>() as u8);
            out(size_of::<c_longlong>() as u8); out(size_of::<c_float>() as u8); out(size_of::<c_double>() as u8);
            out(size_of::<*const c_void>() as u8); out(c_char::MIN as u8);'''), bytes([2, 2, 4, 8, 4, 4, 2, 0]))

    def test_the_host_sees_a_stable_compiler(self):
        """Build scripts and procedural macros are compiled as by the stable release."""
        r = Project(self, {'src/main.rs': program('out(0);'), 'build.rs': '#![feature(rustc_private)]\nfn main() {}'})
        self.assertIn('may not be used on the stable release channel', r.rejected())


class Emulator(unittest.TestCase):
    RUNNER = CONFIG + f'[target.{TARGET}]\nrunner = "mcs51-emu"\n'

    def test_memory_that_the_profile_does_not_have(self):
        """The profile belongs to another crate, and the program reaches the emulator only as an ELF file."""
        chip = {'chip/Cargo.toml': '[package]\nname = "chip"\nversion = "0.1.0"\nedition = "2024"\n',
                'chip/src/lib.rs': '#![no_std]', 'chip/build.rs': PROFILE_HERE,
                'chip/mcs51.toml': '[xdata]\nranges = [[0, 0x3ff], [0x800, 0xfff]]'}
        body = 'unsafe { (0x%x as *mut u8).write_volatile(1) }'
        p = Project(self, {'Cargo.toml': MANIFEST + '[dependencies]\nchip = { path = "chip" }\n',
                           '.cargo/config.toml': self.RUNNER, **chip})
        for address, status in [(0x3ff, 0), (0x400, 1), (0x7ff, 1), (0x800, 0), (0xfff, 0), (0x1000, 1)]:
            with self.subTest(hex(address)):
                p.write({'src/main.rs': program(body % address) + 'use chip as _;'})
                r = cargo(p.path, 'run', '--release')
                self.assertEqual(r.returncode, status, r.stderr)
                if status:
                    self.assertRegex(r.stderr, f'error: 0x....: there is no XDATA at 0x{address:04x}\nin main\\+0x')
        # A HEX file says nothing about the chip.
        image = p.path / 'target' / TARGET / 'release/app.hex'
        self.assertEqual(subprocess.run([Project.toolchain / 'bin/mcs51-emu', image]).returncode, 0)


class CAbi(unittest.TestCase):
    def rustc(self, source, *args):
        p = Project(self, {'lib.rs': '#![no_std]\n' + source})
        r = subprocess.run([Project.toolchain / 'bin/rustc', '--target', TARGET, '--edition=2024', '--crate-type=lib',
                            '-O', 'lib.rs', *args], cwd=p.path, text=True, capture_output=True)
        return p.path, r

    def test_shapes(self):
        """The types in the LLVM IR of `extern "C" fn(T, u8) -> T`, see rust/backend/abi.rs."""
        shapes = {'u8': 'i8', 'i16': 'i16', 'u32': 'i32', 'u64': 'i64', 'f32': 'float', 'f64': 'double', 'bool': 'i1',
                  '*const u8': 'ptr', 'extern "C" fn(S<9>) -> S<9>': 'ptr', 'W': 'i16', 'U': 'i32',
                  'S<1>': 'i8', 'S<2>': 'i16', 'S<3>': 'i32', 'S<4>': 'i32', 'S<5>': 'i64', 'S<8>': 'i64'}
        source = '''#![allow(improper_ctypes_definitions, dead_code)]
            #[derive(Clone, Copy)] #[repr(C)] pub struct S<const N: usize>([u8; N]);
            #[derive(Clone, Copy)] #[repr(transparent)] pub struct W(u16);
            #[derive(Clone, Copy)] #[repr(C)] pub union U { a: u32, b: f32 }
            #[unsafe(no_mangle)] pub extern "C" fn large(x: S<9>, _: u8) -> S<9> { x }
            #[unsafe(no_mangle)] pub extern "C" fn empty(_: S<0>, x: u8) -> S<0> { let _ = x; S([]) }
            #[unsafe(no_mangle)] pub fn call(f: extern "C" fn(S<3>, S<9>) -> S<3>, a: S<3>, b: S<9>) -> S<3> { f(a, b) }
        ''' + ''.join(f'#[unsafe(no_mangle)] pub extern "C" fn f{i}(x: {t}, _: u8) -> {t} {{ x }}\n'
                      for i, t in enumerate(shapes))
        folder, r = self.rustc(source, '--emit=llvm-ir')
        self.assertEqual(r.returncode, 0, r.stderr)
        kind = r'(void|ptr|float|double|i\d+|\[\d+ x i\d+\])(?= |$)'
        found = {}
        for line in (folder / 'lib.ll').read_text().splitlines():
            line = re.sub(r'range\([^)]*\) |captures\([^)]*\) ?|initializes\(\(.*?\)\) ?|sret\([^)]*\) ?', '', line)
            if m := re.match(r'(?:define|  %\S+ = (?:tail )?(call)) (.*?)([@%][\w.]+)\((.*)\)', line):
                arguments = [re.match(kind, a)[1] for a in m[4].split(', ')]
                found['indirect' if m[1] else m[3][1:]] = [re.search(kind, m[2])[1], *arguments]
        self.assertEqual({t: found[f'f{i}'] for i, t in enumerate(shapes)}, {t: [k, k, 'i8'] for t, k in shapes.items()})
        self.assertEqual(found['large'], ['void', 'ptr', '[5 x i16]', 'i8'])
        self.assertEqual(found['empty'], ['void', 'i8'])
        self.assertEqual(found['indirect'], ['i32', 'i32', '[5 x i16]'])

    def test_what_rustc_cannot_do_is_an_error(self):
        source = '#[unsafe(no_mangle)] pub fn f() {}'
        for args, message in [(['-Ctarget-cpu=cc2530'], 'the profile of the chip'),
                              (['--emit=asm'], 'ld.lld generates the machine code')]:
            with self.subTest(args):
                _, r = self.rustc(source, *args)
                self.assertNotEqual(r.returncode, 0)
                self.assertIn(message, r.stderr)


class Crate(unittest.TestCase):
    """What the crate `mcs51` expects from the linker."""

    def project(self, source, profile=''):
        dependency = f'[dependencies]\nmcs51 = {{ path = "{REPO}/mcs51", default-features = false, features = ["panic-halt"] }}\n'
        return Project(self, {'Cargo.toml': MANIFEST + dependency, 'build.rs': PROFILE_HERE, 'mcs51.toml': profile,
                              'src/main.rs': '#![no_std]\n#![no_main]\n' + source})

    def place(self, declarations, reads):
        source = 'use mcs51::*;\nmcs51::place! {' + declarations + '}\n' + '''
            const RESULT: Xdata<[u8; 8]> = unsafe { Xdata::new(0x700) };
            #[mcs51::entry]
            fn main() -> ! {''' + ''.join(f'RESULT.at({i}).write({r});' for i, r in enumerate(reads)) + 'loop {} }'
        folder = self.project(source, '[xdata]\nranges = [[0, 0xff]]\n').build()
        return simulate(folder / 'app.hex', 0x700, len(reads))

    def test_place_in_xdata(self):
        self.assertEqual(self.place('static A: Xdata<[u8; 9]>; static B: Xdata<u8> = 0x5a;',
                                    ['A.at(0).read()', 'A.at(8).read()', 'B.read()']), b'\0\0\x5a')

    def test_place_in_internal_ram_and_code(self):
        self.assertEqual(self.place('static A: Idata<[u8; 9]>; static B: Code<[u8; 2]> = [3, 4]; static C: Idata<u8> = 5;',
                                    ['A.at(0).read()', 'A.at(8).read()', 'B.at(1).read()', 'C.read()']), b'\0\0\4\5')

    def test_tables_of_every_size(self):
        """Those of 4, 8, 16 and 32 bytes are in sections that the linker merges."""
        tables = ''.join(f'static T{n}: Code<[u8; {n}]> = {[n + i for i in range(n)]};' for n in (3, 4, 8, 16, 32))
        last = [f'T{n}.at(ONE.read() as usize * {n - 1}).read()' for n in (3, 4, 8, 16, 32)]
        self.assertEqual(self.place('static ONE: Idata<u8> = 1;' + tables, last), bytes([5, 7, 15, 31, 63]))

    def test_an_interrupt_handler(self):
        folder = self.project('''use mcs51::reg51::*;
            #[mcs51::interrupt(TIMER0)]
            fn tick() { P1.toggle_bits(1); }
            #[mcs51::entry]
            fn main() -> ! { ET0.set(); loop {} }''').build()
        self.assertEqual(code(folder / 'app.hex')[0x0b], 2)

    def test_startup_has_only_what_the_program_needs(self):
        folder = self.project('''use mcs51::reg51::*;
            #[mcs51::entry]
            fn main() -> ! { P1.write(0x55); loop {} }''').build()
        # mov sp, #0x47; ljmp main; mov P1, #0x55; sjmp .
        self.assertEqual((folder / 'app.bin').read_bytes().hex(' '), '75 81 47 02 00 06 75 90 55 80 fe')


class Tasks(unittest.TestCase):
    """`#[mcs51::task]` with the linker, which places the stacks."""

    # OUT gets what each says in its turn: 0x81, 1, 0x82, 2 and so on. Everyone waits in `turns`, which has locals.
    SOURCE = '''
        use mcs51::task::Task;
        #[unsafe(no_mangle)] static mut OUT: [u8; 8] = [0; 8];
        mcs51::place! { static COUNT: Idata<u8>; }
        fn turns(first: u8, other: Task<blink>) {
            let mut numbers = [first; 4];
            for (number, i) in numbers.iter_mut().zip(0..) { *number += i; }
            for i in COUNT.read() & 0..4 {
                let n = COUNT.read();
                unsafe { (&raw mut OUT).cast::<u8>().add(n.into()).write_volatile(numbers[usize::from(i)]) };
                COUNT.write(n + 1);
                unsafe { other.switch() }
            }
        }
        #[mcs51::task]
        fn blink(main: Task<blink>) -> ! { turns(1, main); loop { unsafe { main.switch() } } }
        #[mcs51::entry]
        fn main(blink: Task<blink>) -> ! { turns(0x81, blink); loop {} }'''
    TURNS = bytes([0x81, 1, 0x82, 2, 0x83, 3, 0x84, 4])

    def build(self, profile):
        return Crate.project(self, self.SOURCE, profile).build()

    # Waits for the backend (the record `task blink`) and for mcs51-ld (the stack and the section `.mcs51.task.blink`).
    @unittest.expectedFailure
    def test_they_take_turns(self):
        folder = self.build('ram = "idata"\n')
        self.assertEqual(emulate(folder / 'app.hex', 'OUT', 8), self.TURNS)
        self.assertRegex((folder / 'app.size').read_text(), r'the task blink needs \d+')

    # Waits for the same, and for places in XDATA that take a task for a caller of its own.
    @unittest.expectedFailure
    def test_locals_of_a_function_that_two_of_them_call(self):
        folder = self.build('')
        self.assertEqual(simulate_symbol(folder / 'app.hex', 'OUT', 8), self.TURNS)

    # Waits for the same as the first.
    @unittest.expectedFailure
    def test_the_stack_that_the_profile_names(self):
        folder = self.build('ram = "idata"\n[tasks.blink]\nrange = [0xc0, 0xff]\n')
        self.assertEqual(emulate(folder / 'app.hex', 'OUT', 8), self.TURNS)
        self.assertRegex((folder / 'app.size').read_text(), r'stack: 64 bytes, 0xc0 to 0xff; the task blink needs \d+')


class Linking(unittest.TestCase):
    def project(self, profile, body='out(1);', items=''):
        files = {'src/main.rs': program(body, items)}
        if profile is not None:
            files |= {'build.rs': PROFILE_HERE, 'mcs51.toml': profile}
        return Project(self, files)

    def test_code_and_data_stay_in_their_ranges(self):
        """Neither CODE nor XDATA fits in its first range."""
        items = ''.join(f'''
            #[inline(never)] fn f{i}(x: u8) {{ out(x ^ {i}); out(unsafe {{ (&raw const D{i}).read_volatile()[29] }}); }}
            #[unsafe(no_mangle)] static mut D{i}: [u8; 30] = [{i + 1}; 30];
            #[unsafe(no_mangle)] static mut B{i}: [u8; 30] = [0; 30];''' for i in range(4))
        body = 'let x = unsafe { (&raw const COUNT).read_volatile() };' + ''.join(f'''
            f{i}(x);
            unsafe {{ (&raw mut B{i}).cast::<u8>().add(29).write_volatile(1); }}''' for i in range(4))
        folder = self.project('[code]\nranges = [[0x0000, 0x017f], [0x1000, 0x1fff]]\n'
                              '[xdata]\nranges = [[0x0000, 0x007f], [0x0200, 0x02ff]]', body, items).build()
        self.assertEqual(results(folder / 'app.hex'), bytes([0, 1, 1, 2, 2, 3, 3, 4]))
        used = code(folder / 'app.hex')
        self.assertTrue(any(a < 0x180 for a in used) and any(a >= 0x1000 for a in used))
        self.assertFalse([hex(a) for a in used if 0x180 <= a < 0x1000 or a >= 0x2000])
        at = [a for name, a in symbols(folder / 'app.hex').items() if re.fullmatch('[BD][0-3]|OUT|COUNT', name)]
        self.assertTrue(any(a < 0x80 for a in at) and any(a >= 0x200 for a in at))
        self.assertFalse([hex(a) for a in at if a == 0 or 0x80 - 30 < a < 0x200 or a > 0x300 - 30])

    def test_initial_values_on_both_sides_of_a_hole(self):
        items = ''.join(f'#[unsafe(no_mangle)] static mut D{i}: [u8; 40] = [{i + 1}; 40];' for i in range(3))
        body = ''.join(f'out(unsafe {{ (&raw const D{i}).cast::<u8>().add(39).read_volatile() }});' for i in range(3))
        folder = self.project('[xdata]\nranges = [[0x0000, 0x005f], [0x0200, 0x02ff]]', body, items).build()
        self.assertEqual(results(folder / 'app.hex'), b'\1\2\3')
        self.assertEqual(sorted(symbols(folder / 'app.hex')[f'D{i}'] for i in range(3)), [0x01, 0x29, 0x200])

    def with_assembly(self, assembly, *args):
        p = self.project(*args)
        (p.path / 'part.s').write_text(assembly)
        subprocess.run([MC, '-triple=mcs51', '-filetype=obj', 'part.s', '-o', 'part.o'], cwd=p.path, check=True)
        link = f'    println!("cargo::rustc-link-arg={p.path}/part.o");\n'
        p.write({'build.rs': PROFILE_HERE.replace('}\n', link + '}\n')})
        return p

    def test_a_vector_is_at_its_place_and_code_after_it(self):
        assembly = '.section .mcs51.vector.1,"ax"\nljmp tick\n.text\ntick: reti\n'
        used = code(self.with_assembly(assembly, '').build() / 'app.hex')
        self.assertEqual([a for a in used if a < 0x0e], [0, 1, 2, 0x0b, 0x0c, 0x0d])
        self.assertEqual((used[0], used[0x0b], used[used[0x0c] << 8 | used[0x0d]]), (0x02, 0x02, 0x32))
        self.assertIn('[interrupts] count = 1', self.with_assembly(assembly, '[interrupts]\ncount = 1').rejected())

    def test_variables_in_internal_ram_are_cleared(self):
        """One in each of the two places that the virtual registers leave."""
        assembly = '''
            .section .mcs51.data1.bss,"aw",@nobits
            low: .space 40
            .section .mcs51.data2.bss,"aw",@nobits
            high: .space 80
            .section .text.sum,"ax"
            .globl sum
            sum:                    ; ORs the first and last byte of both into OUT
              mov r0, #low
              mov a, @r0
              mov r0, #low + 39
              orl a, @r0
              mov r0, #high
              orl a, @r0
              mov r0, #high + 79
              orl a, @r0
              mov dptr, #OUT
              movx @dptr, a
              ret'''
        body, items = 'out(9); out(8); unsafe { sum() }', 'unsafe extern "C" { fn sum(); }'
        for profile, places in [('', 'variables 120\nstack: 104 bytes, 0x98 to 0xff'),
                                ('[iram]\nranges = [[0x20, 0xef]]\n[stack]\nrange = [0xc0, 0xef]',
                                 'variables 120\nstack: 48 bytes, 0xc0 to 0xef')]:
            p = self.with_assembly(assembly, profile, body, items)
            folder = p.build()
            self.assertIn(places, (folder / 'app.size').read_text())
            image = folder / 'app.hex'
            self.assertEqual(simulate(image, symbols(image)['OUT'], 2), b'\0\x08')
        self.assertIn('internal RAM needs to be cleared',
                      self.with_assembly(assembly, '[startup]\nclear = false', body, items).rejected())

    def test_memories_without_a_place_are_an_error(self):
        for section in ['.mcs51.pdata.bss,"awR",@nobits', '.mcs51.bit.bss,"awR",@nobits']:
            with self.subTest(section):
                p = self.with_assembly(f'.section {section}\n.space 1\n', '')
                self.assertIn('the startup code cannot do it', p.rejected())

    def test_a_vector_without_a_jump_is_an_error(self):
        """Two bytes, like the address of a handler. A backend that makes vectors does not accept them either."""
        items = '#[used] #[unsafe(link_section = ".mcs51.vector.1")] static V: [u8; 2] = [0x12, 0x34];'
        self.assertRegex(self.project('', items=items).rejected(),
                         'interrupt 1 is not a jump|must hold the address of a function')

    def test_an_image_for_another_start(self):
        """No vectors, no startup beyond the jump to `main`: the first byte is the first of the program."""
        profile = '[code]\nranges = [[0x4000, 0x7fff]]\n[interrupts]\ncount = 0\n' \
                  '[startup]\nstack = false\ncopy = false\nclear = false'
        folder = Project(self, {
            'src/main.rs': HEAD + '#[unsafe(no_mangle)] extern "C" fn main() -> ! { loop {} }',
            'build.rs': PROFILE_HERE, 'mcs51.toml': profile}).build()
        self.assertEqual((folder / 'app.bin').read_bytes()[:3], b'\x02\x40\x03')
        self.assertEqual(min(code(folder / 'app.hex')), 0x4000)

    def test_what_startup_does_not_do_is_an_error(self):
        self.assertIn('needs to be cleared', self.project('[startup]\nclear = false').rejected())
        items = '#[unsafe(no_mangle)] static mut SET: u8 = 5;'
        body = 'out(unsafe { (&raw const SET).read_volatile() });'
        for ram in ('', 'ram = "idata"\n'):
            self.assertIn('has an initial value', self.project(ram + '[startup]\ncopy = false', body, items).rejected())

    def test_what_does_not_fit_is_an_error(self):
        for profile, message in [
                ('[code]\nranges = [[0, 0x3f]]', 'will not fit in region'),
                ('[xdata]\nranges = [[0, 0x0f]]', 'in the XDATA of the profile. The largest, in bytes: OUT 32, COUNT 1\n'),
                ('[stack]\nsize = 200', 'less than 200 bytes of internal RAM are left for the stack'),
                ('[budget]\ncode = 50', 'more than its budget'),
                ('[budget]\nxdata = 32', 'the program takes 33 bytes of XDATA, 1 more than its budget'),
                ('[budget]\niram = 31', 'the program takes 32 bytes of IRAM, 1 more than its budget'),
                ('[xdata]\nranges = []', 'a chip without XDATA has ram = "idata"'),
                ('[code]\nstart = 0', 'unknown field `start`')]:
            with self.subTest(profile):
                self.assertIn(message, self.project(profile).rejected())
        items = '#[used] #[unsafe(link_section = ".special")] static S: u8 = 1;'
        self.assertIn('no place to the section .special', self.project(None, items=items).rejected())

    def report(self, folder):
        """What the program needs of the stack, and the functions of the deepest chains with the bytes of each."""
        text = (folder / 'app.size').read_text()
        needs = int(re.search(r'(?m)^stack: .*; the program needs (\d+)$', text)[1])
        chains = {}
        for what, functions in re.findall(r'(?m)^ {1,4}\d+  (.*)\n((?: {5,8}\d+  .*\n)*)', text):
            chains[what] = {name: int(n) for n, name in re.findall(r'(\d+)  (.*)', functions)}
        return needs, chains

    def test_the_stack_that_a_chain_of_calls_needs(self):
        items = '''
            #[inline(never)] fn outer(x: u8) -> u8 { middle(x) ^ x }
            #[inline(never)] fn middle(x: u8) -> u8 { if x == 9 { deep(x) + 1 } else { x } }
            #[inline(never)] fn deep(x: u8) -> u8 { out(x); out(x ^ 1); x }'''
        body = 'let x = unsafe { (&raw const COUNT).read_volatile() }; out(outer(x));'
        needs, chains = self.report(self.project('', body, items).build())
        chain = chains['program']
        self.assertEqual([name for name in chain if name.startswith('app::')],
                         ['app::outer', 'app::middle', 'app::deep', 'app::out'])
        self.assertEqual(sum(chain.values()), needs)

        enough = f'[stack]\nrange = [0x80, {0x80 + needs - 1}]'
        self.assertEqual(results(self.project(enough, body, items).build() / 'app.hex'), b'\0')
        message = self.project(f'[stack]\nrange = [0x80, {0x80 + needs - 2}]', body, items).rejected()
        self.assertIn(f'the program needs {needs} bytes of stack, but there are only {needs - 1} bytes', message)
        self.assertRegex(message, r'(?s)\d  app::outer\n.*\d  app::middle\n.*\d  app::deep\n.*\d  app::out\n')

    def test_a_recursion_needs_a_claim(self):
        items = '#[inline(never)] fn walk(n: u8) { if n > 0 { out(n); walk(n - 1); out(n); } }'
        body = 'walk(unsafe { (&raw const COUNT).read_volatile() } + 3);'
        message = self.project('', body, items).rejected()
        self.assertIn('a function calls itself: app::walk -> app::walk', message)
        self.assertIn('[stack] size', message)
        folder = self.project('[stack]\nsize = 80', body, items).build()
        self.assertIn('it is not known how much the program needs: a function calls itself: app::walk',
                      (folder / 'app.size').read_text())
        self.assertEqual(results(folder / 'app.hex'), b'\3\2\1\1\2\3')

    def test_the_stack_of_calls_through_pointers(self):
        items = '''
            #[allow(dead_code)]
            trait Shape { fn area(&self) -> u8; fn name(&self, at: u16) -> u8; }
            struct Flat(u8);
            struct Round(u8);
            impl Shape for Flat {
                fn area(&self) -> u8 { self.0 }
                fn name(&self, at: u16) -> u8 { b"flat"[at as usize & 3] }
            }
            impl Shape for Round {
                fn area(&self) -> u8 { half(self.0) }
                fn name(&self, at: u16) -> u8 { recursive(at as u8) }
            }
            #[inline(never)] fn half(x: u8) -> u8 { out(x); x / 2 }
            #[inline(never)] fn recursive(x: u8) -> u8 { if x > 0 { out(x); recursive(x - 1); out(x); } x }
            #[inline(never)] fn total(shapes: &[&dyn Shape]) -> u8 { shapes.iter().map(|s| s.area()).sum() }'''
        shapes = 'let shapes: [&dyn Shape; 2] = [&Flat(3), &Round(8)];'
        folder = self.project('', f'{shapes} out(total(&shapes));', items).build()
        self.assertEqual(results(folder / 'app.hex'), b'\x08\x07')
        needs, chains = self.report(folder)
        # The deeper one of the two, but not `name`, which has another signature.
        self.assertEqual([name.rsplit('::', 1)[-1] for name in chains['program'] if 'app::' in name],
                         ['total', 'area', 'half', 'out'])
        message = self.project('', f'{shapes} out(total(&shapes) + shapes[COUNT as usize].name(1));'.replace(
            'COUNT', 'unsafe { (&raw const COUNT).read_volatile() }'), items).rejected()
        self.assertIn('app::recursive -> app::recursive', message)

    def test_the_stack_of_interrupt_handlers(self):
        """Without priorities a handler does not interrupt another: the program needs the deepest one. As soon as the program
        sets a priority, or the profile does not say how it would, it needs the two deepest."""
        items = ''.join(f'''
            extern "C" fn handler{n}() {{ {body} }}
            #[used] #[unsafe(link_section = ".mcs51.vector.{n}")]
            static VECTOR{n}: extern "C" fn() = handler{n};''' for n, body in [
                (0, 'unsafe { (&raw mut OUT).cast::<u8>().write_volatile(1) }'), (1, 'out(1)'), (3, 'step()')])
        items += '#[inline(never)] fn step() { out(2); out(3); }'
        needs, chains = self.report(self.project('', items=items).build())
        depths = {what: sum(chain.values()) for what, chain in chains.items()}
        self.assertEqual(depths.keys(), {'program', 'interrupt 0', 'interrupt 1', 'interrupt 3'})
        self.assertIn('app::step', chains['interrupt 3'])
        self.assertLess(depths['interrupt 0'], depths['interrupt 1'])
        self.assertLess(depths['interrupt 1'], depths['interrupt 3'])
        self.assertEqual(needs, depths['program'] + depths['interrupt 3'])

        def with_two(folder, why):
            needs, chains = self.report(folder)
            depths = {what: sum(chain.values()) for what, chain in chains.items()}
            self.assertEqual(needs, depths['program'] + depths['interrupt 1'] + depths['interrupt 3'])
            report = (folder / 'app.size').read_text()
            self.assertRegex(report, f'\nhandlers that count: the 2 deepest, one for each priority, as {why}\n$')
        with_two(self.project('[interrupts]\npriority_registers = []', items=items).build(),
                 'the profile does not say which registers set priorities')
        with_two(self.with_assembly('.section .text.high,"ax"\n.globl high\nhigh: setb 0xb9\nret', '', 'unsafe { high() }',
                                    items + 'unsafe extern "C" { fn high(); }').build(), 'high sets priorities at 0x....')

    # Two tasks, `blink` and `send`, take turns with `run`, and timers 0 and 1 interrupt them all the time. Each handler
    # and each task stays a while at its deepest place, so that the interrupts come there too.
    TASKS = '''
        .section .mcs51.data1.bss,"aw",@nobits
        waiting: .space 2               ; the stack pointers of the two that wait, the next one first
        .section .text.swap,"ax"
        swap:
          mov a, waiting
          mov waiting, waiting + 1
          mov waiting + 1, sp
          mov sp, a
          ret
        .section .mcs51.calls,"",@progbits
          .short swap
          .asciz "switch 2"
          .short blink
          .asciz "task blink"
          .short send
          .asciz "task send"
        .section .text.wait,"ax"
        wait:                           ; about 500 cycles
          mov r7, #250
        1:
          djnz r7, 1b
          ret
        .section .text.blink,"ax"
        blink:
          push b
          lcall wait
          pop b
          lcall swap
          sjmp blink
        .section .text.send,"ax"
        send:
          lcall frame
          sjmp send
        frame:
          push b
          push b
          push b
          lcall wait
          lcall swap
          pop b
          pop b
          pop b
          ret
        .section .text.prepare,"ax"
        prepare:                        ; puts DPTR on the new stack from R0 on
          mov @r0, dpl
          inc r0
          mov @r0, dph
          ret
        .section .text.run,"ax"
        .globl run
        run:
          mov r0, #__mcs51_task_blink_stack_start
        1:
          mov @r0, #0xa5
          inc r0
          cjne r0, #__mcs51_task_send_stack_end, 1b
          mov r0, sp
        2:
          inc r0
          mov @r0, #0xa5
          cjne r0, #0xff, 2b
          mov r0, #__mcs51_task_blink_stack_start
          mov dptr, #blink
          lcall prepare
          mov waiting, r0
          mov r0, #__mcs51_task_send_stack_start
          mov dptr, #send
          lcall prepare
          mov waiting + 1, r0
          mov 0x89, #0x22               ; TMOD: both reload themselves
          mov 0x8c, #-37                ; TH0
          mov 0x8d, #-101               ; TH1
          mov b, #0
          PRIORITY
          mov 0xa8, #0x8a               ; IE: EA, ET1, ET0
          orl 0x88, #0x50               ; TCON: TR1, TR0
          mov r6, #200
        3:
          push 6
          push 6
          lcall wait
          lcall swap
          pop 6
          pop 6
          djnz r6, 3b
          mov 0xa8, #0
          ret
        .section .mcs51.vector.1,"axR"
          ljmp tick
        .section .text.tick,"ax"
        tick:
          push psw
          push 0xe0
          pop 0xe0
          pop psw
          reti
        .section .mcs51.vector.3,"axR"
          ljmp tock
        .section .text.tock,"ax"
        tock:
          push psw
          push 0xe0
          push b
          mov a, #20
        1:
          djnz 0xe0, 1b
          pop b
          pop 0xe0
          pop psw
          reti'''

    def with_tasks(self, profile='', assembly=TASKS, priority='orl 0xb8, #2    ; IP: PT0'):
        return self.with_assembly(assembly.replace('PRIORITY', priority), profile, 'out(0); unsafe { run() }',
                                  'unsafe extern "C" { fn run(); }')

    def stacks(self, folder):
        """What the report says of each stack: the bytes that it needs, and its first and last address."""
        found = re.findall(r'(?m)^stack: \d+ bytes, (0x..) to (0x..); the (.*) needs (\d+)$', (folder / 'app.size').read_text())
        return {what: (int(needs), int(first, 16), int(last, 16)) for first, last, what, needs in found}

    def used(self, folder):
        """The bytes of each stack that the program has written to."""
        ram = internal_ram(folder / 'app.hex')
        return {what: len(ram[first:last + 1].rstrip(b'\xa5')) for what, (_, first, last) in self.stacks(folder).items()}

    def test_the_stacks_of_tasks(self):
        """They follow the variables, by name, each as large as it must be. That of the program has the rest."""
        folder = self.with_tasks().build()
        stacks = self.stacks(folder)
        # The return address of the interrupts included: tock 5, tick 4 on top of it.
        self.assertEqual({what: needs for what, (needs, _, _) in stacks.items()},
                         {'program': 2 + 2 + 2 + 9, 'task blink': 1 + 2 + 9, 'task send': 2 + 3 + 2 + 9})
        self.assertEqual({what: (first, last) for what, (_, first, last) in stacks.items()},
                         {'task blink': (0x48, 0x53), 'task send': (0x54, 0x63), 'program': (0x64, 0xff)})
        self.assertEqual(self.used(folder), {what: needs for what, (needs, _, _) in stacks.items()})
        _, chains = self.report(folder)
        self.assertEqual(chains, {'program': {'run': 4, 'wait': 2}, 'task blink': {'blink': 1, 'wait': 2},
                                  'task send': {'frame': 5, 'wait': 2}, 'interrupt 1': {'tick': 4}, 'interrupt 3': {'tock': 5}})
        shown = subprocess.run([Project.toolchain / 'lib/rustlib/x86_64-unknown-linux-gnu/bin/mcs51-ld', '--stack',
                                folder / 'app.elf'], text=True, capture_output=True, check=True).stdout
        self.assertIn('the program needs 15 bytes of stack\nthe task blink needs 12 bytes of stack and has 12 bytes, 0x48 to 0x53\n',
                      shown)

    def test_the_stacks_of_tasks_without_priorities(self):
        """The handlers take turns too, although both want to run all the time."""
        folder = self.with_tasks(priority='').build()
        stacks = {what: needs for what, (needs, _, _) in self.stacks(folder).items()}
        self.assertEqual(stacks, {'program': 2 + 2 + 2 + 5, 'task blink': 1 + 2 + 5, 'task send': 2 + 3 + 2 + 5})
        self.assertEqual(self.used(folder), stacks)

    def test_the_place_of_a_stack_in_the_profile(self):
        folder = self.with_tasks('[tasks.send]\nrange = [0x08, 0x27]\n[stack]\nrange = [0xe0, 0xff]',
                                 self.TASKS.replace('#__mcs51_task_send_stack_end', '#__mcs51_task_blink_stack_end')).build()
        self.assertEqual({what: (first, last) for what, (_, first, last) in self.stacks(folder).items()},
                         {'task blink': (0x48, 0x53), 'task send': (0x08, 0x27), 'program': (0xe0, 0xff)})
        message = self.with_tasks('[tasks.send]\nrange = [0x08, 0x16]').rejected()
        self.assertIn('the task send needs 16 bytes of stack, but there are only 15 bytes, 0x08 to 0x16\n',
                      message)
        self.assertIn('  7  task send\n', message)
        self.assertNotIn('  task blink\n', message)

    def test_a_task_of_unknown_depth_needs_a_claim(self):
        assembly = self.TASKS.replace('lcall frame', 'lcall send')
        message = self.with_tasks('', assembly).rejected()
        self.assertIn('it is not known how much stack the task send needs: a function calls itself: send -> send\n', message)
        self.assertIn('[tasks.send] size', message)
        folder = self.with_tasks('[tasks.send]\nsize = 50', assembly).build()
        self.assertIn('stack: 50 bytes, 0x54 to 0x85; it is not known how much the task send needs: a function calls itself',
                      (folder / 'app.size').read_text())
        # The profile can ask for more than the program needs, but not for less.
        folder = self.with_tasks('[tasks.send]\nsize = 50').build()
        self.assertEqual(self.stacks(folder)['task send'], (16, 0x54, 0x85))
        self.assertIn('the task send needs 16 bytes of stack, but there are only 15 bytes',
                      self.with_tasks('[tasks.send]\nsize = 15').rejected())

    def test_stacks_that_do_not_fit(self):
        """There are 16 bytes from 0x48 on, or 32."""
        for last, message in [
                (0x57, 'the stacks of the tasks do not fit in the internal RAM that the variables leave, 16 bytes, 0x48 to 0x57. '
                       'Their bytes: blink 12, send 16\n'),
                (0x67, 'the program needs 15 bytes of stack, but there are only 4 bytes, 0x64 to 0x67, behind the stacks of the '
                       'tasks: blink 12, send 16\n')]:
            with self.subTest(hex(last)):
                self.assertIn(message, self.with_tasks(f'[iram]\nranges = [[0x08, {last}]]').rejected())

    def test_a_task_that_is_not_in_the_program(self):
        message = self.with_tasks('[tasks.blnk]\nsize = 20').rejected()
        self.assertIn('the profile has [tasks.blnk], but the program has only these tasks: blink, send', message)
        self.assertIn('the profile has [tasks.blink], but the program has no tasks', self.project('[tasks.blink]\nsize = 20').rejected())
        # The other way round: the program uses the stack of a task that it does not name.
        message = self.with_tasks('', self.TASKS.replace('"task send"', '"task sent"')).rejected()
        self.assertIn('undefined symbol: __mcs51_task_send_stack_start', message)
        self.assertNotIn('undefined symbol: __mcs51_task_blink_stack_start', message)

    def test_the_profile_of_a_dependency(self):
        """The usual case: the crate of the chip brings the profile."""
        chip = {'chip/Cargo.toml': '[package]\nname = "chip"\nversion = "0.1.0"\nedition = "2024"\n',
                'chip/src/lib.rs': '#![no_std]', 'chip/build.rs': PROFILE_HERE,
                'chip/mcs51.toml': '[code]\nranges = [[0x2000, 0x3fff]]'}
        p = Project(self, {'Cargo.toml': MANIFEST + '[dependencies]\nchip = { path = "chip" }\n',
                           'src/main.rs': program('out(1);') + 'use chip as _;', **chip})
        self.assertEqual(min(code(p.build() / 'app.hex')), 0x2000)
        p.write({'chip/mcs51.toml': '[code]\nranges = [[0x3000, 0x3fff]]'})
        self.assertEqual(min(code(p.build() / 'app.hex')), 0x3000)
        p.write({'build.rs': PROFILE_HERE, 'mcs51.toml': ''})
        r = cargo(p.path, 'build', '--release')
        self.assertNotEqual(r.returncode, 0)
        self.assertIn('two profiles', r.stderr)


class InternalRam(unittest.TestCase):
    """`ram = "idata"`: a chip without XDATA."""
    SMALL = 'ram = "idata"\n[iram]\nsize = 128\n'

    def project(self, profile, source):
        return Project(self, {'src/main.rs': source, 'build.rs': PROFILE_HERE, 'mcs51.toml': profile})

    def run_program(self, *args, profile=SMALL):
        """What a `program` passed to `out`, and the folder with the image."""
        folder = self.project(profile, program(*args)).build()
        return emulate(folder / 'app.hex', 'OUT', emulate(folder / 'app.hex', 'COUNT', 1)[0]), folder

    def test_statics_locals_and_references(self):
        found, folder = self.run_program('''
            let mut a = [1u8, 2, 3];
            add(&mut a, unsafe { (&raw const SET).read_volatile() });
            add(unsafe { &mut *(&raw mut CLEAR) }, a[2]);
            for x in a { out(x); }
            for x in unsafe { (&raw const CLEAR).read_volatile() } { out(x); }
            for x in TABLE { out(x); }''', '''
            static mut SET: u8 = 5;
            static mut CLEAR: [u8; 4] = [0; 4];
            static TABLE: [u8; 2] = [0x77, 0x88];
            #[inline(never)] fn add(to: &mut [u8], n: u8) { for x in to { *x += n; } }''')
        self.assertEqual(found, bytes([6, 7, 8, 8, 8, 8, 8, 0x77, 0x88]))
        size = (folder / 'app.size').read_text()
        self.assertRegex(size, r'IRAM +70 +- +128  R0 to R7 8, virtual registers 24, variables 38\n')
        self.assertRegex(size, r'XDATA +0 +- +0 ')
        self.assertIn('initial values 1\n', size)

    def test_variables_on_both_sides_of_the_registers(self):
        """Neither the values nor the zeros fit in one of the two places."""
        items = ''.join(f'''
            #[unsafe(no_mangle)] static mut D{i}: [u8; 10] = [{i + 1}; 10];
            #[unsafe(no_mangle)] static mut B{i}: [u8; 3] = [0; 3];''' for i in range(3))
        body = ''.join(f'''unsafe {{
            out((&raw const D{i}).read_volatile()[9]);
            out((&raw const B{i}).read_volatile()[2]);
            (&raw mut B{i}).cast::<u8>().add(2).write_volatile(1);
        }}''' for i in range(3))
        found, folder = self.run_program(body, items, profile='ram = "idata"\n[iram]\nranges = [[0x10, 0x27], [0x30, 0xff]]')
        self.assertEqual(found, bytes([1, 0, 2, 0, 3, 0]))
        at = [a for name, a in symbols(folder / 'app.hex').items() if re.fullmatch('[BD][0-2]', name)]
        self.assertTrue(min(at) == 0x10 and max(at) >= 0x48, at)

    def test_all_of_256_bytes(self):
        """The variables and the stack go on above 0x7f."""
        found, folder = self.run_program(
            'unsafe { (&raw mut A).cast::<u8>().add(99).write_volatile(7); out((&raw const A).read_volatile()[99]); }',
            '#[unsafe(no_mangle)] static mut A: [u8; 100] = [3; 100];', profile='ram = "idata"')
        self.assertEqual(found, b'\7')
        self.assertRegex((folder / 'app.size').read_text(), 'stack: [0-9]+ bytes, 0x[bcd][0-9a-f] to 0xff')

    def test_an_interrupt_handler(self):
        """It shares a static with `main` and calls a function with a local."""
        found, _ = self.run_program('''
            unsafe {
                bit_write(0x89, 1);                 // TMOD: timer 0 with 16 bits
                bit_write(0xa8, 0x82);              // IE: EA, ET0
                bit_write(0x88, 0x30);              // TCON: TF0, TR0
            }
            while unsafe { (&raw const TICKS).read_volatile() } < 3 {}
            unsafe { bit_write(0xa8, 0) };
            out(unsafe { (&raw const TICKS).read_volatile() });''', '''
            unsafe extern "C" {
                #[link_name = "__mcs51_sfr_write"]
                fn bit_write(const_address: u8, value: u8);
            }
            static mut TICKS: u8 = 1;
            extern "C" fn tick() {
                let mut step = [1u8];
                double(&mut step);
                unsafe {
                    let n = (&raw const TICKS).read_volatile();
                    (&raw mut TICKS).write_volatile(n + step[0]);
                    bit_write(0x88, 0x10);
                }
            }
            #[inline(never)] fn double(x: &mut [u8; 1]) { x[0] *= 2; }
            #[used] #[unsafe(link_section = ".mcs51.vector.1")] static VECTOR: extern "C" fn() = tick;''')
        self.assertEqual(found, b'\3')

    def test_what_does_not_fit_is_named(self):
        for size, message in [(60, 'in the internal RAM of the profile. The largest, in bytes: BUFFER 60, OUT 32, COUNT 1'), (129, 'an object in internal RAM can have')]:
            source = program('out(0); unsafe { (&raw mut BUFFER).cast::<u8>().write_volatile(1); }',
                             f'#[unsafe(no_mangle)] static mut BUFFER: [u8; {size}] = [0; {size}];')
            with self.subTest(size):
                self.assertIn(message, self.project(self.SMALL, source).rejected())
        self.assertIn('less than 90 bytes of internal RAM are left for the stack',
                      self.project(self.SMALL + '[stack]\nsize = 90', program('out(1);')).rejected())

    def test_no_place_in_xdata(self):
        """A chip that has some may still use it, by name."""
        source = HEAD + '''
            #[unsafe(no_mangle)] #[unsafe(link_section = ".mcs51.xdata.bss")] static mut FRAME: [u8; 4] = [0; 4];
            #[unsafe(no_mangle)] extern "C" fn main() -> ! { unsafe { (&raw mut FRAME).write_volatile([1; 4]) }; loop {} }'''
        self.assertIn('in the XDATA of the profile. The largest, in bytes: FRAME 4', self.project(self.SMALL, source).rejected())
        folder = self.project(self.SMALL + '[xdata]\nranges = [[0x100, 0x1ff]]', source).build()
        self.assertEqual(simulate(folder / 'app.hex', 0x100, 4), b'\1\1\1\1')

    def test_xdata_that_the_chip_does_not_have(self):
        p = self.project('ram = "idata"', program('out(0); unsafe { __mcs51_xdata_write(0x1234, 1) }',
                                                  'unsafe extern "C" { fn __mcs51_xdata_write(a: u16, v: u8); }'))
        r = subprocess.run([Project.toolchain / 'bin/mcs51-emu', p.build() / 'app.elf'], text=True, capture_output=True)
        self.assertEqual(r.returncode, 1)
        self.assertIn('there is no XDATA at 0x1234', r.stderr)


class VirtualRegisters(unittest.TestCase):
    """`[iram] registers`: place and number."""

    def project(self, profile, *args):
        return Project(self, {'src/main.rs': program(*args), 'build.rs': PROFILE_HERE, 'mcs51.toml': profile})

    def test_place_and_number(self):
        """Runtime library, floats, calls through a pointer and an interrupt handler, on a chip with 128 bytes. What the
        linker does not give to the program keeps its contents."""
        items = '''
            unsafe extern "C" { #[link_name = "__mcs51_sfr_write"] fn sfr(const_address: u8, value: u8); }
            #[unsafe(no_mangle)] static mut TICKS: u8 = 1;
            static mut N: u32 = 0x12345;
            static mut F: f32 = 2.5;
            #[inline(never)] fn mix(a: u16, b: u16, c: u16, d: u16) -> u16 { (a ^ b).wrapping_mul(c).wrapping_sub(d) }
            static MIX: [fn(u16, u16, u16, u16) -> u16; 1] = [mix];
            extern "C" fn tick() {
                unsafe {
                    let n = (&raw const TICKS).read_volatile();
                    (&raw mut TICKS).write_volatile(n.wrapping_mul(3) / 2 + 1);
                }
            }
            #[used] #[unsafe(link_section = ".mcs51.vector.1")] static VECTOR: extern "C" fn() = tick;'''
        body = '''
            unsafe { sfr(0x89, 2); sfr(0x8c, 0x80); sfr(0xa8, 0x82); sfr(0x88, 0x10); }   // timer 0 every 128 cycles
            let n = unsafe { (&raw const N).read_volatile() };
            for b in (n / 7).to_le_bytes() { out(b); }
            for b in n.wrapping_mul(n).to_le_bytes() { out(b); }
            let f = unsafe { (&raw const F).read_volatile() };
            out((f * 4.0) as u8);
            let k = n as usize & 0;
            for b in MIX[k](n as u16, 3, 5, 7).to_le_bytes() { out(b); }
            while unsafe { (&raw const TICKS).read_volatile() } < 9 {}
            unsafe { sfr(0xa8, 0) };'''
        n = 0x12345
        want = (n // 7).to_bytes(4, 'little') + (n * n & 0xffffffff).to_bytes(4, 'little') + bytes([10]) \
            + (((n & 0xffff ^ 3) * 5 - 7) & 0xffff).to_bytes(2, 'little')
        for first, count in (0x30, 24), (0x30, 8), (0x08, 24), (0x15, 16), (0x78, 8):
            for ram in 'xdata', 'idata':
                with self.subTest(first=hex(first), count=count, ram=ram):
                    p = self.project(f'ram = "{ram}"\n[iram]\nsize = 128\nregisters = {{ first = {first}, count = {count} }}\n'
                                     '[stack]\nsize = 16',
                                     body, items)
                    folder = p.build()
                    read = emulate if ram == 'idata' else simulate_symbol
                    self.assertEqual(read(folder / 'app.hex', 'OUT', len(want)), want)
                    self.assertIn(f'virtual registers {count},', (folder / 'app.size').read_text())

    def test_the_fewest_leave_the_most(self):
        """16 bytes more for a variable than with the default."""
        items = '#[unsafe(no_mangle)] static mut BUFFER: [u8; 66] = [0; 66];'
        body = 'unsafe { (&raw mut BUFFER).cast::<u8>().write_volatile(1) }; out(1);'
        profile = 'ram = "idata"\n[iram]\nsize = 128\nregisters = { first = 0x08, count = 8 }\n[stack]\nsize = 12'
        self.project(profile, body, items).build()
        self.assertIn('BUFFER 66', self.project(profile.replace('count = 8', 'count = 24'), body, items).rejected())

    def test_what_needs_more_is_an_error(self):
        body = 'let n = core::hint::black_box(3u128); for b in (n * n / 5).to_le_bytes() { out(b); }'
        profile = '[iram]\nregisters = { first = 0x30, count = 8 }'
        self.assertIn('128-bit integers need 16 virtual registers, not 8', self.project(profile, body).rejected())
        folder = self.project(profile.replace('8', '16'), body).build()
        self.assertEqual(results(folder / 'app.hex'), bytes([1] + [0] * 15))


class Commands(unittest.TestCase):
    def test_check_clippy_doc_and_fmt(self):
        p = Project(self, {'src/main.rs': HEAD.replace('loop {}', 'loop { core::hint::spin_loop() }') + '''
            #[unsafe(no_mangle)]
            extern "C" fn main() -> ! {
                loop {
                    core::hint::spin_loop()
                }
            }'''})
        for command in [('check',), ('clippy', '--', '-Dwarnings'), ('doc',), ('fmt',)]:
            with self.subTest(command):
                r = cargo(p.path, *command)
                self.assertEqual(r.returncode, 0, r.stderr)


class Reproducible(unittest.TestCase):
    other: pathlib.Path | None = None

    def test_two_toolchains_build_the_same_image(self):
        """The image has the path of a source file of `core`, which must not say where the toolchain is."""
        if not self.other:
            self.skipTest('needs two toolchains: run without -t')
        source = '''#![no_std]
            #![no_main]
            #[unsafe(no_mangle)] static mut OUT: [u8; 128] = [0; 128];
            #[unsafe(no_mangle)] static mut RADIX: u32 = 0;
            #[panic_handler]
            fn panic(info: &core::panic::PanicInfo) -> ! {
                let file = info.location().unwrap().file().as_bytes();
                for i in 0..file.len().min(128) {
                    unsafe { (&raw mut OUT).cast::<u8>().add(i).write_volatile(file[i]) };
                }
                loop {}
            }
            #[unsafe(no_mangle)] extern "C" fn main() -> ! {
                unsafe { (&raw mut RADIX).write_volatile(37) };
                let _ = char::from_digit(1, unsafe { (&raw const RADIX).read_volatile() });
                loop {}
            }'''
        images = []
        for toolchain in [Project.toolchain, self.other]:
            folder = Project(self, {'src/main.rs': source}).build(toolchain=toolchain)
            image = folder / 'app.hex'
            path = simulate(image, symbols(image)['OUT'], 128).rstrip(b'\0').decode()
            self.assertRegex(path, '^/rustc/[0-9a-f]{40}/library/core/src/char/convert.rs$')
            images.append([(folder / f'app.{kind}').read_bytes() for kind in ('hex', 'bin', 'size')])
        self.assertEqual(*images)


def main():
    if '-t' in sys.argv:
        i = sys.argv.index('-t')
        Project.toolchain = pathlib.Path(sys.argv[i + 1]).resolve()
        del sys.argv[i:i + 2]
    else:
        # Two places whose paths differ in length.
        places = [RUST / 'stage/test/one', RUST / 'stage/test/another/two']
        for place in places:
            subprocess.run([RUST / 'build.sh', place], check=True)
        Project.toolchain, Reproducible.other = places
    unittest.main()


if __name__ == '__main__':
    main()
