#!/usr/bin/env python3
"""Tests of the toolchain as its user sees it: cargo builds small programs, ucsim runs their images.

usage: rust/test.py [-t FOLDER] [unittest arguments, such as -k PATTERN]
  -t FOLDER  test this toolchain. Without it, rust/build.sh makes two new ones first (what it needs, it says itself).
Needs s51, the simulator of ucsim, and llvm-mc and llc of llvm/build. `cargo` is started from the folder itself, so rustup stays as it is.
"""
import itertools
import os
import pathlib
import random
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest

RUST = pathlib.Path(__file__).resolve().parent
REPO = RUST.parent
TARGET = 'mcs51-unknown-none'
BIN = pathlib.Path(os.environ.get('MCS51_BIN', REPO / 'llvm/build/bin'))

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


# For `program`: the low bits of addresses that an alignment promises to be 0. The bytes in front of the variables would
# put some of them elsewhere, on the stack at every other depth.
ALIGNED = ("""
        low(&PAIR.0, 1); low(&LINE.0[0], 15); recurse(3);
        out(PAIR.0); out(LINE.0[2]); out(FRONT[0].load(Relaxed));""", """
        use core::sync::atomic::{AtomicU8, Ordering::Relaxed};
        #[repr(align(2))] struct Even(u8);
        #[repr(align(16))] struct Line([u8; 3]);
        static FRONT: [AtomicU8; 3] = [const { AtomicU8::new(4) }; 3];
        static PAIR: Even = Even(5);
        static LINE: Line = Line([9, 8, 7]);
        #[inline(never)] fn low(at: &u8, mask: u8) { out(core::ptr::from_ref(at).addr() as u8 & mask); }
        #[inline(never)] fn recurse(n: u8) {
            let (a, b) = (Even(n), [n; 2]);
            low(&a.0, 1);
            if n > 0 { recurse(n - 1); }
            FRONT[1].store(a.0 + b[1], Relaxed);
        }""")
ALIGNED_RESULT = bytes([0] * 6 + [5, 7, 4])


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
    count = simulate(image, at['_COUNT'], 1)[0]
    return simulate(image, at['_OUT'], count) if count else b''


def memory(image, space='iram'):
    """Internal RAM or `xdata` when the program stops. mcs51-emu takes the memory of the chip from the ELF file beside
    `image`: using any other is an error, and RAM starts with any contents."""
    r = subprocess.run([Project.toolchain / 'bin/mcs51-emu', '--dump', image.with_suffix('.elf')], text=True,
                       capture_output=True, timeout=60)
    if r.returncode:
        raise AssertionError(r.stderr)
    return bytes.fromhex(''.join(re.findall(rf'(?m)^{space} 0x\w+: (.*)$', r.stderr)))


def emulate(image, name, size, space='iram'):
    """`size` bytes from the variable `name` when the program stops."""
    at = symbols(image)[name]
    return memory(image, space)[at:at + size]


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
        self.assertRegex(r.stderr, r'the program stops at 0x[0-9a-f]{4} \(_main\+')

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

    def test_aligned_variables(self):
        profile = {'build.rs': PROFILE_HERE, 'mcs51.toml': '[stack]\nsize = 60\n'}
        self.assertEqual(self.run_program(*ALIGNED, **profile), ALIGNED_RESULT)

    def test_a_table_at_the_start_of_code(self):
        """The loop counts in a byte up to 256, so DPTR lies as far below the table, here below address 0. A + DPTR wraps
        around; ucsim reads 0 there."""
        text = b'the quick brown fox jumps over a'
        folder = Project(self, {'src/main.rs': program(
            'for i in 0..TABLE.len() { out(unsafe { (&raw const TABLE[i]).read_volatile() }); }',
            f'static TABLE: [u8; {len(text)}] = *b"{text.decode()}";')}).build()
        self.assertEqual(emulate(folder / 'app.hex', '_OUT', len(text), 'xdata'), text)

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
                    self.assertRegex(r.stderr, f'error: 0x....: there is no XDATA at 0x{address:04x}\nin _main\\+0x')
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
        shapes = {'u8': 'i8', 'i16': 'i16', 'u32': 'i32', 'u64': 'i64', 'f32': 'float', 'bool': 'i1', 'char': 'i32',
                  '*const u8': 'ptr', 'Option<&u8>': 'ptr', 'P': 'ptr', 'W': 'i16', 'E': 'i1',
                  'extern "C" fn(u8)': 'i16', 'Option<fn(S)>': 'i16', 'F': 'i16'}
        source = '''#![allow(improper_ctypes_definitions, dead_code)]
            #[derive(Clone, Copy)] #[repr(C)] pub struct S([u8; 9]);
            #[derive(Clone, Copy)] #[repr(transparent)] pub struct W(u16);
            #[derive(Clone, Copy)] #[repr(transparent)] pub struct P(*const u8);
            #[derive(Clone, Copy)] #[repr(transparent)] pub struct F(Option<unsafe extern "C" fn()>);
            #[derive(Clone, Copy)] #[repr(u8)] pub enum E { A, B }
            #[unsafe(no_mangle)] pub extern "C" fn empty(_: [u8; 0], x: u8) -> () { let _ = x; }
            #[unsafe(no_mangle)] pub extern "C-unwind" fn unwind(_: u8) {}
            #[unsafe(no_mangle)] pub extern "system" fn system(_: u8) {}
            #[unsafe(no_mangle)] pub fn call(f: extern "C" fn(&u8, F) -> u16, a: &u8, b: F) -> u16 { f(a, b) }
        ''' + ''.join(f'#[unsafe(no_mangle)] pub extern "C" fn f{i}(x: {t}, _: u8) -> {t} {{ x }}\n'
                      for i, t in enumerate(shapes))
        folder, r = self.rustc(source, '--emit=llvm-ir')
        self.assertEqual(r.returncode, 0, r.stderr)
        kind = r'(void|ptr|float|i\d+)(?= |$)'
        found = {}
        for line in (folder / 'lib.ll').read_text().splitlines():
            line = re.sub(r'range\([^)]*\) |captures\([^)]*\) ?', '', line)
            if m := re.match(r'(?:define|  %\S+ = (?:tail )?(call)) (.*?)([@%][\w.]+)\((.*)\)', line):
                arguments = [re.match(kind, a)[1] for a in m[4].split(', ')]
                convention = ['C'] if ' x86_stdcallcc ' in f' {m[2]}' else ['Rust']
                found['indirect' if m[1] else m[3][1:]] = convention + [re.search(kind, m[2])[1], *arguments]
        self.assertEqual({t: found[f'_f{i}'] for i, t in enumerate(shapes)},
                         {t: ['C', k, k, 'i8'] for t, k in shapes.items()})
        self.assertEqual({name: types for name, types in found.items() if not name.startswith('_f')},
                         {'_empty': ['C', 'void', 'i8'], '_unwind': ['C', 'void', 'i8'], '_system': ['C', 'void', 'i8'],
                          'call': ['Rust', 'i16', 'ptr', 'ptr', 'ptr'], 'indirect': ['C', 'i16', 'ptr', 'i16']})

    def test_what_c_from_sdcc_does_not_have(self):
        head = '#![allow(improper_ctypes, improper_ctypes_definitions)]\n#[repr(C)] pub struct S(u8);\n#[unsafe(no_mangle)] '
        by_value = 'by value, which the backend does not support: pass a pointer to it'
        for source, message in [
                ('pub extern "C" fn f(_: u8, _: S) {}', f'`f` cannot be `extern "C"`: argument 2 is `S` {by_value}'),
                ('pub extern "C" fn f() -> S { S(1) }', f'`f` cannot be `extern "C"`: the result is `S` {by_value}'),
                ('pub extern "system" fn f(_: &[u8]) {}',
                 '`f` cannot be `extern "system"`: argument 1 is `&[u8]` with more than an address'),
                ('pub extern "C" fn f(_: f64) {}', 'argument 1 is `f64`: `double` is `f32` for SDCC'),
                ('pub extern "C" fn f(_: u128) {}', 'argument 1 is `u128`: SDCC has no integer of 128 bits'),
                ('pub fn g() { unsafe extern "C" { fn f(_: S); } unsafe { f(S(1)) } }',
                 f'`g::f` cannot be `extern "C"`: argument 1 is `S` {by_value}'),
                ('pub fn g() { unsafe extern "C" { fn f(_: *const u8, ...); } unsafe { f(core::ptr::null(), 1) } }',
                 '`g::f` cannot be `extern "C"`: the backend does not support variable arguments of SDCC'),
                ('pub fn g(f: extern "C" fn(S)) { f(S(1)) }',
                 f'cannot call a pointer of the type `extern "C" fn(S)`: argument 1 is `S` {by_value}')]:
            with self.subTest(source):
                _, r = self.rustc(head + source)
                self.assertNotEqual(r.returncode, 0)
                self.assertIn(message, r.stderr)

    def test_symbols(self):
        """Functions with the ABI of C and all variables have the name that SDCC gives them."""
        folder, r = self.rustc('''use core::ffi::c_void;
            #[unsafe(no_mangle)] pub extern "C" fn defined() { unsafe { declared(); renamed(); exact(); rust() } }
            #[unsafe(export_name = "other")] pub extern "C" fn exported() {}
            #[unsafe(export_name = "\\x01same")] pub extern "C" fn exported_exactly() {}
            #[unsafe(no_mangle)] pub fn of_rust() -> u8 { unsafe { VARIABLE } }
            #[unsafe(no_mangle)] pub static TABLE: [u8; 2] = [1, 2];
            #[unsafe(no_mangle)] unsafe extern "C" fn memcpy(to: *mut c_void, _: *const c_void, _: usize) -> *mut c_void { to }
            unsafe extern "C" {
                fn declared();
                #[link_name = "name_in_c"] fn renamed();
                #[link_name = "\\x01__name"] fn exact();
                static VARIABLE: u8;
            }
            unsafe extern "Rust" { fn rust(); }''', '--emit=llvm-ir')
        self.assertEqual(r.returncode, 0, r.stderr)
        names = re.findall(r'(?m)^(?:(?:define|declare) [^@]*)?@"?([\w.]+)', (folder / 'lib.ll').read_text())
        self.assertEqual(sorted(names), sorted(['_defined', '_declared', '_name_in_c', '__name', 'rust', '_other', 'same',
                                                'of_rust', '_VARIABLE', '_TABLE', '_memcpy']))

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

    def test_an_iterator_is_as_small_as_an_index(self):
        source = '''use mcs51::*;
            const A: MEMORY<[u8; 45]> = unsafe { MEMORY::new(0x90) };
            #[allow(dead_code)] const B: Xdata<[u8; 45]> = unsafe { Xdata::new(0x700) };
            #[mcs51::entry]
            fn main() -> ! { LOOP loop {} }'''
        for memory in 'Xdata', 'Idata':
            for by_iterator, by_index in (
                ('for a in A { a.write(0); }', 'for i in 0..45 { A.at(i).write(0); }'),
                ('for (a, b) in A.iter().zip(B) { a.write(b.read()); }', 'for i in 0..45 { A.at(i).write(B.at(i).read()); }'),
            ):
                size = [len((self.project(source.replace('MEMORY', memory).replace('LOOP', loop)).build() / 'app.bin').read_bytes())
                        for loop in (by_iterator, by_index)]
                with self.subTest(memory=memory, loop=by_iterator):
                    self.assertLessEqual(size[0], size[1] + 2)

    def test_small_values_stay_out_of_xdata(self):
        """Values of up to four bytes are in registers on their way. Three bytes are a pointer of SDCC."""
        for size in (1, 2, 3, 4):
            with self.subTest(size=size):
                folder = self.project(f'''use mcs51::*;
                    mcs51::place! {{ static FROM: Idata<[u8; {size}]> = {list(range(5, 5 + size))}; }}
                    const TO: Xdata<[u8; {size}]> = unsafe {{ Xdata::new(0x700) }};
                    const BACK: Xdata<[u8; {size}]> = unsafe {{ Xdata::new(0x710) }};
                    #[mcs51::entry]
                    fn main() -> ! {{ TO.write(FROM.read()); BACK.write(TO.read()); loop {{}} }}''',
                                      '[xdata]\nranges = [[0, 0xff]]\n').build()
                self.assertEqual(simulate(folder / 'app.hex', 0x710, size), bytes(range(5, 5 + size)))
                self.assertIn('locals 0', (folder / 'app.size').read_text())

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
        # mov sp, #0x47; sjmp main; mov P1, #0x55; sjmp .
        self.assertEqual((folder / 'app.bin').read_bytes().hex(' '), '75 81 47 80 00 75 90 55 80 fe')


class Registers(unittest.TestCase):
    """`mcs51::ffi::Registers`: calls of functions that take their arguments in registers of their own choice."""

    BYTES = ['a', 'b', *(f'r{n}' for n in range(8))]
    SEEN = dict(zip([*(f'r{n}' for n in range(8)), 'b', 'high', 'low', 'a'], range(12)))    # see call.s
    PROFILE = '[stack]\nsize = 80\n[interrupts]\ncount = 7\n[xdata]\nranges = [[0x0000, 0x7aff]]\n'

    def project(self, source):
        """With the function at 0x0033 that `mcs51/sim-tests/support/call.s` describes."""
        p = Crate.project(self, source, self.PROFILE)
        subprocess.run([BIN / 'llvm-mc', '-triple=mcs51', '-filetype=obj', '-o', p.path / 'call.o',
                        REPO / 'mcs51/sim-tests/support/call.s'], check=True)
        p.write({'build.rs': PROFILE_HERE.replace('}\n', f'    println!("cargo::rustc-link-arg={p.path}/call.o");\n}}\n')})
        return p

    def test_only_the_registers_in_use_take_instructions(self):
        folder = self.project("""use mcs51::{ffi::Registers, reg51::P1};
            #[mcs51::entry]
            fn main() -> ! {
                let returned = unsafe { Registers::new().r7(2).r6(1).call::<0xf000>() };
                P1.write(unsafe { Registers::new().r1(3).r7(returned.u8()).call::<0xf000>() }.u8());
                loop {}
            }""").build()
        # mov r6, #1; mov r7, #2; lcall 0xf000; mov r1, #3; lcall 0xf000; mov a, r7; mov P1, a; sjmp .
        self.assertIn('7e 01 7f 02 12 f0 00 79 03 12 f0 00 ef f5 90 80 fe', (folder / 'app.bin').read_bytes().hex(' '))

    def function(self, name, rng):
        """Calls with random registers between computations that keep up to 11 bytes. True if every register was right."""
        values = [f'v{i}' for i in range(rng.randint(2, 11))]
        value = lambda: rng.choice([*values, f'{rng.randrange(256)}u8'])
        body = [f'let mut {v} = p[{rng.randrange(12)}]{rng.choice([" ^ s", ".wrapping_add(s)", ""])};' for v in values]
        for _ in range(rng.randint(1, 3)):
            changing = rng.choice(['', '', ' ^ i', '.wrapping_add(i)'])
            density = rng.choice([0.4, 0.8])
            wanted = {r: f'({value()}{changing})' for r in self.BYTES if rng.random() < density}
            body += [f'for i in 0..{rng.randint(2, 4)}u8 {{' if changing else '{', 'let r = Registers::new()'
                     + ''.join(f'.{r}({v})' for r, v in wanted.items() if r != 'r1') + ';']
            if 'r1' in wanted:
                # Sometimes only the running program knows whether R1 is set.
                condition = rng.choice(['', '', f'if {value()} & 1 != 0 '])
                body.append(f'let (r, r1) = {condition}{{ (r.r1({wanted["r1"]}), true) }}'
                            + (' else { (r, false) };' if condition else ';'))
            if rng.random() < density:
                wanted |= {'high': f'({value()}{changing})', 'low': f'({value()}{changing})'}
                body.append(f'let r = r.dptr(u16::from_be_bytes([{wanted["high"]}, {wanted["low"]}]));')
            body.append('let r = unsafe { r.call::<0x0033>() };')
            body += [f'good &= {"!r1 || " if r == "r1" else ""}SEEN.at({self.SEEN[r]}).read() == {v};' for r, v in wanted.items()]
            body += [f'good &= r.{r}() == !{v};' for r, v in wanted.items()
                     if r in self.BYTES and r != 'r1' and rng.random() < 0.5]
            body += ['good &= r.dptr() == 0x55aa;'] * rng.randint(0, 1) + [f'{rng.choice(values)} = mix({value()}, {value()});', '}']
        return f'#[inline(never)] fn {name}(p: &[u8; 12], s: u8) -> bool {{ let mut good = true;\n' + '\n'.join(body) \
            + f'\nblack_box({" ^ ".join(values)}); good }}\n'

    def test_random_registers(self):
        p = self.project('')
        variants = itertools.product(('xdata', 'idata'), (24, 8), ('"z"', '3'))
        for seed, (ram, count, level) in enumerate(variants):
            rng = random.Random(seed)
            source = """#![no_std]
                #![no_main]
                #![allow(unused, clippy::all)]
                use core::hint::black_box;
                use mcs51::{Xdata, ffi::Registers};
                const SEEN: Xdata<[u8; 12]> = unsafe { Xdata::new(0x7b00) };
                const RIGHT: Xdata<[u8; 24]> = unsafe { Xdata::new(0x7c00) };
                #[inline(never)] fn mix(a: u8, b: u8) -> u8 { a.wrapping_mul(3) ^ b }
                """ + ''.join(self.function(f'f{i}', rng) for i in range(24)) + f"""
                #[mcs51::entry] fn main() -> ! {{
                    let p = black_box({[rng.randrange(256) for _ in range(12)]});
                    {''.join(f'RIGHT.at({i}).write(f{i}(&p, black_box({rng.randrange(256)})) as u8);' for i in range(24))}
                    loop {{}}
                }}"""
            p.write({'src/main.rs': source, 'mcs51.toml': f'ram = "{ram}"\n[iram]\nregisters = {{ first = 0x30, count = {count} }}\n'
                     + self.PROFILE})
            folder = p.build('--release', '--config', f'profile.release.opt-level={level}')
            with self.subTest(ram=ram, count=count, level=level):
                self.assertEqual(simulate(folder / 'app.hex', 0x7c00, 24), b'\1' * 24)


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

    def test_they_take_turns(self):
        folder = self.build('ram = "idata"\n')
        self.assertEqual(emulate(folder / 'app.hex', '_OUT', 8), self.TURNS)
        self.assertRegex((folder / 'app.size').read_text(), r'the task blink needs \d+')

    def test_locals_of_a_function_that_two_of_them_call(self):
        folder = self.build('')
        self.assertEqual(simulate_symbol(folder / 'app.hex', '_OUT', 8), self.TURNS)

    def test_the_stack_that_the_profile_names(self):
        folder = self.build('ram = "idata"\n[tasks.blink]\nrange = [0xc0, 0xff]\n')
        self.assertEqual(emulate(folder / 'app.hex', '_OUT', 8), self.TURNS)
        self.assertRegex((folder / 'app.size').read_text(), r'stack: 64 bytes, 0xc0 to 0xff; the task blink needs \d+')

    def test_locals_that_assembly_gets_beside_a_task(self):
        """The assembly behind `black_box` takes a pointer. That of a switch only names bytes in internal RAM."""
        folder = Crate.project(self, '''
            use core::hint::black_box;
            use mcs51::task::Task;
            #[unsafe(no_mangle)] static mut OUT: [u8; 2] = [0; 2];
            fn out(at: u8, value: u8) { unsafe { (&raw mut OUT).cast::<u8>().add(at.into()).write_volatile(value) } }
            #[mcs51::task]
            fn blink(main: Task<blink>) -> ! {
                let mut own = [1u8, 2, 3];
                black_box(&mut own)[1] = 4;
                loop {
                    unsafe { main.switch() }
                    out(1, black_box(&own).iter().sum());
                }
            }
            #[mcs51::entry]
            fn main(blink: Task<blink>) -> ! {
                let mut own = [5u8; 3];
                black_box(&mut own)[2] = 6;
                unsafe { blink.switch(); blink.switch() }
                out(0, black_box(&own).iter().sum());
                loop {}
            }''').build()
        self.assertEqual(simulate_symbol(folder / 'app.hex', '_OUT', 2), bytes([5 + 5 + 6, 1 + 4 + 3]))

    def test_a_handler_must_not_switch(self):
        source = self.SOURCE.replace('#[mcs51::entry]', '''
            #[inline(never)]
            fn poll() { unsafe { core::mem::zeroed::<Task<blink>>().switch() } }
            #[mcs51::interrupt(TIMER0)]
            fn tick() { if COUNT.read() == 1 { poll() } }
            #[mcs51::entry]''')
        for profile in ['', '[interrupts]\nprotected = ["app::poll", "app::tick", "__mcs51_task_swap"]\n']:
            message = Crate.project(self, source, profile).rejected()
            self.assertRegex(message, r'interrupt 1 switches to another task: .*\bpoll -> __mcs51_task_swap\n')

    def test_a_handler_with_a_pointer_that_fits_a_switch(self):
        """`count` never gets the closures that switch. The linker sees only that they have the same type."""
        source = self.SOURCE.replace('unsafe { other.switch() }', """
            if n & 1 == 0 { wait(&mut || unsafe { other.switch() }) }
            else { wait(&mut || { COUNT.write(n + 1); unsafe { other.switch() } }) }""").replace('#[mcs51::entry]', """
            #[inline(never)]
            fn wait(f: &mut dyn FnMut()) { COUNT.write(COUNT.read()); f() }
            #[inline(never)]
            fn count(f: &mut dyn FnMut()) { COUNT.write(COUNT.read()); f(); f() }
            #[mcs51::interrupt(TIMER0)]
            fn tick() {
                let n = COUNT.read();
                if n == 77 { count(&mut || COUNT.write(n)) } else { count(&mut || mcs51::reg51::P1.write(n)) }
            }
            #[mcs51::entry]""")
        message = Crate.project(self, source, '').rejected()
        self.assertRegex(message, r'interrupt 1 switches to another task: \S+ -> \S*count -> \S*turns::\{closure#\d\} -> \S+\n'
                                  r' *\S*count calls \S*turns::\{closure#\d\} through a pointer, as far as the linker can '
                                  r'tell: the program has the address of that function, and its parameters and result fit\n')

    def test_a_handler_that_the_linker_cannot_follow(self):
        """The profile says how much stack there is, so the program links. The handler could switch unseen."""
        source = self.SOURCE.replace('#[mcs51::entry]', """
            #[inline(never)]
            fn down(n: u8) { if n != 0 { down(n - 1); COUNT.write(COUNT.read() + 1) } }
            #[mcs51::interrupt(TIMER0)]
            fn tick() { down(COUNT.read() & 3) }
            #[mcs51::entry]""")
        profile = 'ram = "idata"\n[stack]\nsize = 40\n[tasks.blink]\nsize = 40\n'
        r = cargo(Crate.project(self, source, profile).path, 'build', '--release')
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertRegex(r.stderr, r'warning: linker stderr: nothing checks if interrupt 1 switches to another task, as '
                                   r'the linker cannot follow it: a function calls itself: \S*down -> \S*down\n')

    # Main and three tasks. `turn` waits, two calls deep in `pause`, and `brief` does not wait. The handler comes again
    # after every instruction, and calls `mix` as the others do. All of these have locals.
    THREE = '''
        use mcs51::{Idata, reg51::*, task::Task};
        #[unsafe(no_mangle)] static mut OUT: [u8; 6] = [0; 6];
        fn out(at: u8, value: u8) { unsafe { (&raw mut OUT).cast::<u8>().add(at.into()).write_volatile(value) } }
        mcs51::place! { static BAD: Idata<u8>; static TICKS: Idata<u8>; static ZERO: Idata<u8>; }

        /// The sum of `t`, whose elements the compiler cannot keep in registers.
        #[inline(always)]
        fn sum<const N: usize>(t: &[u8; N]) -> u8 {
            (0..N as u8).fold(0, |sum, i| sum + t[usize::from(i ^ ZERO.read()) % N])
        }
        #[inline(never)]
        fn mix(seed: u8) -> u8 {
            let mut t = [0; 4];
            for i in 0..4 { t[usize::from(i ^ ZERO.read()) % 4] = seed + i; }
            sum(&t)
        }
        #[inline(never)]
        fn brief(seed: u8) -> u8 {
            let mut t = [0; 8];
            for i in 0..8 { t[usize::from(i ^ ZERO.read()) % 8] = seed + i; }
            sum(&t)
        }
        #[inline(never)]
        fn pause(n: u8, wait: &mut dyn FnMut()) {
            let mut t = [0; 2];
            for i in 0..2 { t[usize::from(i ^ ZERO.read()) % 2] = n + i; }
            wait();
            if sum(&t) != 2 * n + 1 { BAD.write(1); }
        }
        #[inline(never)]
        fn turn(n: u8, wait: &mut dyn FnMut()) -> u8 {
            let mut t = [0; 2];
            for i in 0..2 {
                t[usize::from(i ^ ZERO.read()) % 2] = mix(n + i);
                pause(n, wait);
            }
            sum(&t) + brief(n)
        }

        #[mcs51::task]
        fn a(main: Task<a>) -> ! { out(1, turn(2, &mut || unsafe { main.switch() })); loop { unsafe { main.switch() } } }
        #[mcs51::task]
        fn b(main: Task<b>) -> ! { out(2, turn(3, &mut || unsafe { main.switch() })); loop { unsafe { main.switch() } } }
        #[mcs51::task]
        fn c(main: Task<c>) -> ! { out(3, turn(4, &mut || unsafe { main.switch() })); loop { unsafe { main.switch() } } }

        #[mcs51::interrupt(TIMER0)]
        fn tick() {
            if mix(5) != 26 { BAD.write(2); }
            TICKS.write(TICKS.read() | 1);
            TF0.set();
        }

        /// For the comparison with what the linker computes: fills the part of a stack that nothing uses yet.
        #[inline(always)]
        fn fill(mut at: u8, end: u8) {
            while at != end {
                unsafe { Idata::<u8>::new(at) }.write(0xa5);
                at = at.wrapping_add(1);
            }
        }
        macro_rules! fill { ($($start:ident $end:ident)*) => {
            unsafe extern "Rust" { $(fn $start(); fn $end();)* }
            // The first two bytes hold the address where the task begins.
            $(fill($start as *const () as u8 + 2, $end as *const () as u8);)*
        } }

        #[mcs51::entry]
        fn main(a: Task<a>, b: Task<b>, c: Task<c>) -> ! {
            fill!(__mcs51_task_a_stack_start __mcs51_task_a_stack_end
                  __mcs51_task_b_stack_start __mcs51_task_b_stack_end
                  __mcs51_task_c_stack_start __mcs51_task_c_stack_end);
            fill(SP.read() + 1, 0);
            ET0.set();
            TF0.set();
            unsafe { mcs51::interrupt::enable() };
            let mut others = || unsafe { a.switch(); b.switch(); c.switch() };
            let own = turn(1, &mut others);
            others();
            ET0.clear();
            out(0, own);
            out(4, BAD.read());
            out(5, TICKS.read());
            loop {}
        }'''

    def test_three_of_them_and_a_handler_after_every_instruction(self):
        # mix(n) + mix(n + 1) + brief(n), where mix(n) = 4 * n + 6 and brief(n) = 8 * n + 28
        sums = bytes(16 * n + 44 for n in (1, 2, 3, 4))
        for ram, space in ('xdata', 'xdata'), ('idata', 'iram'):
            with self.subTest(ram):
                profile = f'ram = "{ram}"\n[iram]\nregisters = {{ first = 0x08, count = 8 }}\n'
                folder = Crate.project(self, self.THREE, profile).build()
                self.assertEqual(emulate(folder / 'app.hex', '_OUT', 6, space), sums + b'\0\1')
                needs = {what: needs for what, (needs, _, _) in Linking.stacks(folder).items()}
                self.assertEqual(set(needs), {'program', 'task a', 'task b', 'task c'})
                self.assertEqual(Linking.used(folder), needs)
                # With RAM in internal RAM all locals are on the stack, and there is nothing to tell.
                expected = {'mix': ('4', "interrupt 1 and main both reach it"),
                            'pause': ('2', "task 'a' and main can both wait in it"),
                            'turn': ('2', "task 'a' and main can both wait in it")} if ram == 'xdata' else {}
                self.assertEqual(self.locals_on_the_stack(folder), expected)

    def locals_on_the_stack(self, folder):
        """The bytes and the reason that the report gives for each function."""
        found = re.findall(r'(?m)^locals on the stack: +(\d+)  app::(\w+), as (.*)$', (folder / 'app.size').read_text())
        return {name: (size, why) for size, name, why in found}

    def test_locals_of_a_function_that_calls_itself(self):
        folder = Crate.project(self, '''
            use mcs51::reg51::P1;
            #[inline(never)]
            fn down(n: u8) -> u8 {
                let mut own = [n; 3];
                own[usize::from(P1.read() % 3)] = 1;
                if n == 0 { 0 } else { down(n - 1) + own[usize::from(P1.read() % 3)] }
            }
            #[mcs51::entry]
            fn main() -> ! { P1.write(down(3)); loop {} }''', '[stack]\nsize = 64\n').build()
        self.assertEqual(self.locals_on_the_stack(folder), {'down': ('3', 'it can call itself')})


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
        at = [a for name, a in symbols(folder / 'app.hex').items() if re.fullmatch('_([BD][0-3]|OUT|COUNT)', name)]
        self.assertTrue(any(a < 0x80 for a in at) and any(a >= 0x200 for a in at))
        self.assertFalse([hex(a) for a in at if a == 0 or 0x80 - 30 < a < 0x200 or a > 0x300 - 30])

    def test_initial_values_on_both_sides_of_a_hole(self):
        items = ''.join(f'#[unsafe(no_mangle)] static mut D{i}: [u8; 40] = [{i + 1}; 40];' for i in range(3))
        body = ''.join(f'out(unsafe {{ (&raw const D{i}).cast::<u8>().add(39).read_volatile() }});' for i in range(3))
        folder = self.project('[xdata]\nranges = [[0x0000, 0x005f], [0x0200, 0x02ff]]', body, items).build()
        self.assertEqual(results(folder / 'app.hex'), b'\1\2\3')
        self.assertEqual(sorted(symbols(folder / 'app.hex')[f'_D{i}'] for i in range(3)), [0x01, 0x29, 0x200])

    def with_assembly(self, assembly, *args):
        return self.with_object([BIN / 'llvm-mc', '-triple=mcs51'], assembly, *args)

    def with_object(self, tool, source, *args):
        p = self.project(*args)
        subprocess.run([*tool, '-filetype=obj', '-o', 'part.o'], cwd=p.path, input=source, text=True, check=True)
        link = f'    println!("cargo::rustc-link-arg={p.path}/part.o");\n'
        p.write({'build.rs': PROFILE_HERE.replace('}\n', link + '}\n')})
        return p

    def test_a_vector_is_at_its_place_and_code_after_it(self):
        assembly = '.section .mcs51.vector.1,"ax"\nljmp tick\n.text\ntick: reti\n'
        used = code(self.with_assembly(assembly, '').build() / 'app.hex')
        self.assertEqual([a for a in used if a < 0x0e], [0, 1, 2, 0x0b, 0x0c, 0x0d])
        self.assertEqual((used[0], used[0x0b], used[used[0x0c] << 8 | used[0x0d]]), (0x02, 0x02, 0x32))
        self.assertIn('[interrupts] count = 1', self.with_assembly(assembly, '[interrupts]\ncount = 1').rejected())

    def test_code_compiled_for_other_settings_is_an_error(self):
        """Such code would look for its arguments in other registers, or for bytes in another memory."""
        source = '''target triple = "mcs51"
            define i16 @triple(i16 %a, i16 %b) {
              %x = mul i16 %a, 3
              %y = add i16 %x, %b
              ret i16 %y
            }
            define i8 @second(ptr %p) {
              %q = getelementptr i8, ptr %p, i16 1
              %b = load i8, ptr %q
              ret i8 %b
            }'''
        body = '''
            let bytes = core::hint::black_box([7u8, 8, 9]);
            for b in unsafe { triple(100, 7) }.to_le_bytes() { out(b); }
            out(unsafe { second(bytes.as_ptr()) });'''
        items = 'unsafe extern "Rust" { fn triple(a: u16, b: u16) -> u16; fn second(p: *const u8) -> u8; }'

        def linked(ram, first, count):
            llc = [BIN / 'llc', f'-mcs51-ram={ram}', f'-mcs51-first-register={first}', f'-mcs51-registers={count}']
            return self.with_object(llc, source, '[iram]\nregisters = { first = 0x40, count = 16 }', body, items)

        self.assertEqual(results(linked('xdata', 0x40, 16).build() / 'app.hex'), bytes([307 & 255, 307 >> 8, 8]))
        for settings, message in [
                (('xdata', 0x30, 16), 'virtual registers at 0x30, but the program has virtual registers at 0x40'),
                (('xdata', 0x40, 8), '8 virtual registers, but the program has 16 virtual registers'),
                (('idata', 0x40, 16), 'plain pointers into internal RAM, but the program has plain pointers into XDATA')]:
            with self.subTest(settings):
                self.assertIn('part.o: ' + message, linked(*settings).rejected())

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
              mov dptr, #_OUT
              movx @dptr, a
              ret'''
        body, items = 'out(9); out(8); unsafe { sum() }', 'unsafe extern "Rust" { fn sum(); }'
        for profile, places in [('', 'variables 120\nstack: 104 bytes, 0x98 to 0xff'),
                                ('[iram]\nranges = [[0x20, 0xef]]\n[stack]\nrange = [0xc0, 0xef]',
                                 'variables 120\nstack: 48 bytes, 0xc0 to 0xef')]:
            p = self.with_assembly(assembly, profile, body, items)
            folder = p.build()
            self.assertIn(places, (folder / 'app.size').read_text())
            image = folder / 'app.hex'
            self.assertEqual(simulate(image, symbols(image)['_OUT'], 2), b'\0\x08')
        self.assertIn('internal RAM needs to be cleared',
                      self.with_assembly(assembly, '[startup]\nclear = false', body, items).rejected())

    def test_memories_without_a_place_are_an_error(self):
        for section in ['.mcs51.pdata.bss,"awR",@nobits\n.space 1', '.mcs51.bit.init,"awR",@progbits\n.byte 1']:
            with self.subTest(section):
                p = self.with_assembly(f'.section {section}\n', '')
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
        self.assertEqual((folder / 'app.bin').read_bytes()[:2], b'\x80\x00')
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
                ('[xdata]\nranges = [[0, 0x0f]]', 'in the XDATA of the profile. The largest, in bytes: _OUT 32, _COUNT 1\n'),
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

    def test_the_stack_of_a_function_outside_of_the_image(self):
        # push acc; push acc; push acc; mov dptr, #0x9000; mov a, sp; movx @dptr, a; pop acc; pop acc; pop acc; ret
        rom = bytes.fromhex('c0e0 c0e0 c0e0 909000 e581 f0 d0e0 d0e0 d0e0 22')
        items = '''
            fn rom() { unsafe { core::mem::transmute::<usize, extern "C" fn()>(0x8000)() } }
            #[inline(never)] fn outer() { rom(); out(1); }
            #[inline(never)] fn last() { out(2); rom(); }'''
        body = 'last(); outer(); out(3);'
        memories = '[code]\nranges = [[0, 0x7fff]]\n[xdata]\nranges = [[0, 0x7fff]]\n'
        message = self.project(memories, body, items).rejected()
        self.assertIn('the program goes to 0x8000, where the image has nothing', message)
        self.assertIn('[stack.outside] in mcs51.toml', message)
        message = self.project(memories + '[stack.outside]\n0x8000 = 3\n0x0003 = 3', body, items).rejected()
        self.assertIn('[stack.outside] 0x0003 is within the program, in .mcs51.start', message)

        folder = self.project(memories + '[stack.outside]\n0x8000 = 3', body, items).build()
        needs, chains = self.report(folder)
        self.assertEqual(chains['program']['0x8000 outside of the image'], 2 + 3)
        image = folder / 'app.hex'
        record = bytes([len(rom), 0x80, 0x00, 0x00]) + rom
        checksum = bytes([-sum(record) & 0xff])
        image.write_text(f':{(record + checksum).hex()}\n' + image.read_text())
        self.assertEqual(results(image), b'\2\1\3')
        first = int(re.search(r'(?m)^stack: \d+ bytes, (0x..) to', (folder / 'app.size').read_text())[1], 16)
        self.assertEqual(simulate(image, 0x9000, 1)[0] - first + 1, needs)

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
                                    items + 'unsafe extern "Rust" { fn high(); }').build(), 'high sets priorities at 0x....')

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
                                  'unsafe extern "Rust" { fn run(); }')

    @staticmethod
    def stacks(folder):
        """What the report says of each stack: the bytes that it needs, and its first and last address."""
        found = re.findall(r'(?m)^stack: \d+ bytes, (0x..) to (0x..); the (.*) needs (\d+)$', (folder / 'app.size').read_text())
        return {what: (int(needs), int(first, 16), int(last, 16)) for first, last, what, needs in found}

    @staticmethod
    def used(folder):
        """The bytes of each stack that the program has written to."""
        ram = memory(folder / 'app.hex')
        return {what: len(ram[first:last + 1].rstrip(b'\xa5')) for what, (_, first, last) in Linking.stacks(folder).items()}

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

    def test_bit_variables_beside_tasks(self):
        """Only the first link shows both, and each of them changes the linker script."""
        bits = '\n.section .mcs51.bit.bss,"awR",@nobits\n.space 9\n'
        folder = self.with_tasks(assembly=self.TASKS + bits).build()
        self.assertIn('banks, bits, fixed 2\n', (folder / 'app.size').read_text())
        self.assertEqual(self.used(folder), {what: needs for what, (needs, _, _) in self.stacks(folder).items()})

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


SDCC_LIBRARIES = pathlib.Path('/usr/share/sdcc/lib')


@unittest.skipUnless(shutil.which('sdcc') and SDCC_LIBRARIES.is_dir(), 'needs sdcc')
class Sdcc(unittest.TestCase):
    """Objects and libraries of SDCC in the link, see docs/sdcc.md."""

    def project(self, sources, files=()):
        """Compiles `sources`, by name."""
        p = Project(self, {'mcs51.toml': '', **sources, **dict(files)})
        for name in sources:
            self.compile(p, name)
        return p

    def compile(self, project, name, *options):
        tool = ['sdas8051', '-plosgff'] if name.endswith('.asm') else ['sdcc', '-mmcs51', '-c', *options]
        subprocess.run([*tool, name], cwd=project.path, check=True, capture_output=True)

    def link(self, project, *args):
        """Links as a project in C does, without cargo."""
        linker, = Project.toolchain.glob('lib/rustlib/*/bin/mcs51-ld')
        return subprocess.run([linker, '-o', 'app.elf', '-L', '.', *args], cwd=project.path, text=True, capture_output=True)

    def linked(self, project, *args):
        r = self.link(project, *args)
        self.assertEqual((r.returncode, r.stderr), (0, ''))
        return project.path / 'app.hex'

    PART = """
        __data unsigned char direct = 5;
        __idata unsigned char indirect = 6;
        __xdata unsigned int external = 0x0708;
        __xdata __at(0x0800) unsigned char fixed[2] = {9, 10};
        __bit flag = 1, cleared;
        static __code const unsigned char table[] = {11, 12, 13};
        __xdata unsigned char seen[10];
        unsigned long factor = 100000;
        extern void from_rust(void);
        static void other_bank(void) __using(1) { seen[7] += table[2]; }
        void part(void) {
            unsigned char i = seen[0];
            seen[1] = direct; seen[2] = indirect; seen[3] = external; seen[4] = fixed[1];
            seen[5] = table[i]; seen[6] = flag + cleared * 2;
            other_bank();
            factor *= external;
            seen[8] = factor >> 24;
            from_rust();
        }"""
    ITEMS = """
        unsafe extern "C" {
            fn part();
            #[link_name = "seen"] static mut SEEN: [u8; 10];
        }
        #[unsafe(no_mangle)] extern "C" fn from_rust() { unsafe { SEEN[9] = 42 } }
        """
    BODY = 'unsafe { SEEN[0] = 1; part(); for i in 1..10 { out((&raw const SEEN[i]).read_volatile()); } }'
    SEEN = bytes([5, 6, 8, 10, 12, 1, 13, 0x0a, 42])

    def test_an_object_in_a_rust_program(self):
        script = PROFILE_HERE.replace('}\n', """
            println!("cargo::rustc-link-arg={}/part.rel", env!("CARGO_MANIFEST_DIR"));
            println!("cargo::rustc-link-search=%s/small");
            println!("cargo::rustc-link-lib=long");
        }\n""" % SDCC_LIBRARIES)
        hole = '[xdata]\nranges = [[0, 0x7ff], [0x802, 0xfff]]'
        p = self.project({'part.c': self.PART},
                         {'src/main.rs': program(self.BODY, self.ITEMS), 'build.rs': script, 'mcs51.toml': hole})
        folder = p.build()
        self.assertEqual(results(folder / 'app.hex'), self.SEEN)
        # Bank 1 and one byte with bits.
        self.assertIn('banks, bits, fixed 9', (folder / 'app.size').read_text())

    def test_a_library_in_a_crate(self):
        """rustc puts the objects of a static library into that of the crate. SDCC calls its own `name.lib`."""
        script = 'fn main() { let here = env!("CARGO_MANIFEST_DIR"); println!("cargo::rustc-link-search={here}/..");\n' \
                 'println!("cargo::rustc-link-search=%s/small"); println!("cargo::rustc-link-lib=long");\n' \
                 'println!("cargo::rustc-link-lib=%s"); }'
        crate = {'c/Cargo.toml': '[package]\nname = "c"\nversion = "0.1.0"\nedition = "2024"\n',
                 'c/src/lib.rs': '#![no_std]' + self.ITEMS.replace('fn part', 'pub fn part').replace('static', 'pub static'),
                 'Cargo.toml': MANIFEST + '[dependencies]\nc = { path = "c" }\n',
                 'src/main.rs': program(self.BODY, 'use c::*;')}
        p = self.project({'part.c': self.PART}, crate)
        for library, kind in [('libpart.a', 'static=part'), ('part.lib', 'static:+verbatim=part.lib'), ('other.lib', 'other')]:
            with self.subTest(kind):
                subprocess.run(['sdar', '-rc', library, 'part.rel'], cwd=p.path, check=True)
                p.write({'c/build.rs': script % (SDCC_LIBRARIES, kind)})
                self.assertEqual(results(p.build() / 'app.hex'), self.SEEN)

    def test_a_program_in_c(self):
        """`main` and the handlers of interrupts are in C, and a static library in Rust. Timer 0 runs until it has
        overflown three times."""
        main = """
            #include <8052.h>
            extern void from_rust(void);
            __xdata unsigned char seen[10];
            __data volatile unsigned char ticks;
            static void tick(void) { ticks++; }
            void timer(void) __interrupt(1) __using(2) { ticks++; }
            void serial(void) __interrupt(4) { tick(); }
            void main(void) {
                TMOD = 2; TH0 = 0x80; TR0 = 1; ET0 = 1; EA = 1;
                while (ticks < 3);
                ET0 = 0; ticks = 10; TI = 1; ES = 1;
                while (ticks == 10);
                seen[0] = 1;
                from_rust();
                while (1);
            }"""
        library = HEAD.replace('#![no_main]\n', '') + self.ITEMS.replace('fn part();', '')
        p = self.project({'main.c': main}, {
            'Cargo.toml': MANIFEST + '[lib]\ncrate-type = ["staticlib"]\npath = "lib.rs"\n', 'lib.rs': library})
        rust = p.build() / 'libapp.a'
        image = self.linked(p, 'main.rel', rust, '-L', SDCC_LIBRARIES / 'small', '-l', 'mcs51')
        self.assertEqual(simulate_symbol(image, '_seen', 10)[::9], bytes([1, 42]))
        used = code(image)
        self.assertEqual([a for a in range(0x2b) if a in used and a < 0x26], [0, 1, 2, 0xb, 0xc, 0xd, 0x23, 0x24, 0x25])

    def test_a_handler_in_c_for_a_program_in_rust(self):
        """Only the object with `main` has vectors, so assembly adds the one for the handler."""
        part = """
            #include <8052.h>
            __data volatile unsigned char ticks;
            __xdata unsigned char seen;
            void timer(void) __interrupt(1) { ticks++; }
            void part(void) { TMOD = 2; TH0 = 0x80; TR0 = 1; ET0 = 1; EA = 1; while (ticks < 3); EA = 0; seen = 7; }"""
        vector = '.globl _timer\n.area .mcs51.vector.1 (CODE)\nljmp _timer\n'
        script = PROFILE_HERE.replace('}\n', """
            for file in ["part.rel", "vector.rel"] {
                println!("cargo::rustc-link-arg={}/{file}", env!("CARGO_MANIFEST_DIR"));
            }
        }\n""")
        items = 'unsafe extern "C" { fn part(); #[link_name = "seen"] static SEEN: u8; }'
        p = self.project({'part.c': part, 'vector.asm': vector}, {
            'src/main.rs': program('unsafe { part(); out((&raw const SEEN).read_volatile()); }', items), 'build.rs': script})
        self.assertEqual(results(p.build() / 'app.hex'), b'\7')

    LIBRARIES = 'mcs51', 'sdcc', 'int', 'long', 'longlong', 'float'

    def with_c(self, part, body, items='', model='small', ram='xdata', libraries=LIBRARIES, dependencies=''):
        """A program in Rust with an object and with libraries of SDCC."""
        script = """fn main() {
            println!("cargo::rustc-link-search={}", env!("CARGO_MANIFEST_DIR"));
            println!("cargo::rustc-link-arg={}/part.rel", env!("CARGO_MANIFEST_DIR"));
            println!("cargo::rustc-link-search=%s");
        """ % (SDCC_LIBRARIES / model) + ''.join(f'println!("cargo::rustc-link-lib={name}");' for name in libraries) + '}'
        main = '#[unsafe(no_mangle)] extern "C" fn main() -> ! { unsafe {' + body + '\n} loop {} }'
        p = Project(self, {'part.c': part, 'src/main.rs': HEAD + items + main, 'build.rs': script,
                           'Cargo.toml': MANIFEST + dependencies,
                           'mcs51.toml': f'ram = "{ram}"\n[iram]\nregisters = {{ first = 0x08, count = 8 }}\n'
                                         '[xdata]\nranges = [[0, 0xfff]]\n'})
        self.compile(p, 'part.c', f'--model-{model}')
        return p.build() / 'app.hex'

    def variable(self, image, name, size):
        """A variable in XDATA when the program stops."""
        at = symbols(image)[name]
        return memory(image, 'xdata')[at:at + size]

    def test_a_pointer_from_c_leads_to_the_ram_of_the_program(self):
        part = """
            extern unsigned char read(const unsigned char *p);
            __xdata unsigned char seen[4];
            __%s unsigned char variable = 5;
            void part(void) {
                seen[0] = read(&variable); seen[1] = read(0); seen[2] = read("in CODE"); seen[3] = 7;
            }"""
        items = """unsafe extern "C" { fn part(); }
            #[unsafe(no_mangle)] extern "C" fn read(p: Option<&u8>) -> u8 { p.map_or(6, |p| *p) }"""
        for ram, other in ('xdata', 'idata'), ('idata', 'xdata'):
            with self.subTest(ram):
                self.assertEqual(self.variable(self.with_c(part % ram, 'part();', items, ram=ram), '_seen', 4), b'\5\6\0\0')
                self.assertEqual(self.variable(self.with_c(part % other, 'part();', items, ram=ram), '_seen', 4), bytes(4))

    CRATE = f'[dependencies]\nmcs51 = {{ path = "{REPO}/mcs51", default-features = false }}\n'

    def test_pointers_that_name_their_memory(self):
        """`mcs51::ffi`, as parameters, as results and in a structure, with either meaning of a reference."""
        part = """
            __xdata unsigned char seen[42]; __xdata unsigned char end;
            #define SEE(value) (seen[end++] = (value))
            void see(unsigned char value) { SEE(value); }
            __xdata unsigned char far = 21; __idata unsigned char near = 22; __code const unsigned char fixed[] = {23, 24};
            struct s {
                __xdata unsigned char *x; __idata unsigned char *i; __code const unsigned char *c; __pdata unsigned char *p;
                unsigned char *all[3]; unsigned char *none; unsigned char last;
            };
            void take(unsigned char first, __xdata unsigned char *x, __idata unsigned char *i, __code const unsigned char *c,
                      __pdata unsigned char *p, unsigned char last) {
                SEE(first); SEE((*x)++); SEE((*i)++); SEE(*c); SEE((*p)++); SEE(last);
            }
            void fill(struct s *s, unsigned char size) {
                SEE(size == sizeof *s);
                SEE(*s->x); SEE(*s->i); SEE(*s->c); SEE(*s->p);
                SEE(*s->all[0]); SEE(*s->all[1]); SEE(*s->all[2]); SEE(!s->none); SEE(s->last);
                s->x = &far; s->i = &near; s->c = fixed; s->all[0] = &RAM; s->all[1] = fixed + 1; s->all[2] = 0;
            }
            __xdata unsigned char *far_of(__xdata unsigned char *x) { SEE(!x); return x ? x : &far; }
            __idata unsigned char *near_of(__idata unsigned char *i) { SEE(!i); return i ? i : &near; }
            __code const unsigned char *fixed_of(__code const unsigned char *c) { SEE(!c); return c ? c : fixed; }"""
        items = """use mcs51::{ffi::*, reg51::P2};
            #[repr(C)] struct S {
                x: XdataPtr<u8>, i: IdataPtr<u8>, c: CodePtr<u8>, p: PdataPtr<u8>, all: [GenericPtr<u8>; 3], none: GenericPtr<u8>, last: u8,
            }
            unsafe extern "C" {
                fn take(first: u8, x: XdataPtr<u8>, i: IdataPtr<u8>, c: CodePtr<u8>, p: PdataPtr<u8>, last: u8);
                fn fill(s: *mut S, size: u8);
                fn far_of(x: XdataPtr<u8>) -> XdataPtr<u8>;
                fn near_of(i: IdataPtr<u8>) -> IdataPtr<u8>;
                fn fixed_of(c: CodePtr<u8>) -> CodePtr<u8>;
                fn see(value: u8);
            }
            mcs51::place! { static FAR: Xdata<[u8; 2]> = [1, 2]; static NEAR: Idata<u8> = 3; static FIXED: Code<[u8; 2]> = [4, 5]; }
            static mut VARIABLE: u8 = 6;
            static CONSTANT: [u8; 2] = [7, 8];"""
        body = """
            let variable = &raw mut VARIABLE;
            P2.write((FAR.at(1).address() >> 8) as u8);
            let page = FAR.at(1).into();
            take(31, FAR.at(0).into(), NEAR.into(), FIXED.at(1).into(), page, 32);
            take(33, %s, %s, (&raw const CONSTANT[1]).into(), page, 34);
            see(variable.read()); see(FAR.at(0).read()); see(FAR.at(1).read()); see(NEAR.read());
            let mut s = S { x: FAR.at(0).into(), i: NEAR.into(), c: CONSTANT.as_ptr().into(), p: page, last: 35, none: GenericPtr::null(),
                all: [variable.into(), CONSTANT.as_ptr().into(), FIXED.at(0).into()] };
            fill(&mut s, size_of::<S>() as u8);
            see(s.x.handle().unwrap().read()); see(s.i.handle().unwrap().read()); see(s.c.handle().unwrap().read());
            see(s.p.handle(P2.read()).read());
            see(*s.all[0].as_ptr().unwrap()); see(s.all[0].code().is_none() as u8);
            see(s.all[1].code().unwrap().read()); see(s.all[1].as_ptr().is_none() as u8);
            see(s.all[2].as_ptr().unwrap().is_null() as u8);
            see(far_of(XdataPtr::null()).handle().unwrap().read()); see(near_of(NEAR.into()).handle().unwrap().read());
            see(fixed_of(FIXED.at(0).into()).handle().unwrap().read());
            see(XdataPtr::<u8>::null().handle().is_none() as u8);"""
        for ram, names, plain in [('xdata', ('variable.into()', 'NEAR.into()'), (6, 4, 7)),
                                  ('idata', ('FAR.at(0).into()', 'variable.into()'), (2, 6, 7))]:
            with self.subTest(ram):
                image = self.with_c(part.replace('RAM', 'far' if ram == 'xdata' else 'near'), body % names, items, ram=ram,
                                    dependencies=self.CRATE)
                x, i, variable = plain
                far, near = (2, 5) if ram == 'xdata' else (3, 4)
                seen = [31, 1, 3, 5, 2, 32, 33, x, i, 8, 3, 34, variable, far, 4, near,
                        1, far, near, 7, 4, variable, 7, 4, 1, 35,
                        21, 22, 23, 4, 21 if ram == 'xdata' else 22, 1, 24, 1, 1, 1, 21, 0, near, 0, 4, 1]
                self.assertEqual(list(self.variable(image, '_seen', len(seen))), seen)

    def test_pointers_that_name_their_memory_come_from_references(self):
        """Two generic pointers are equal in Rust if they are in C."""
        part = """
            __xdata unsigned char seen[90]; __xdata unsigned char end;
            void see(unsigned char value) { seen[end++] = value; }
            struct pair { const unsigned char *a, *b; };
            void compare(const struct pair *p, unsigned char equal) { see(*p->a); see((p->a == p->b) == equal); }
            void write(__%s unsigned char *to, __code const unsigned char *from) { *to += *from; }"""
        items = """use mcs51::{Code, Idata, Xdata, ffi::*};
            #[derive(Debug, PartialEq, Eq)] #[repr(C)] struct Pair { a: GenericPtr<u8>, b: GenericPtr<u8> }
            unsafe extern "C" { fn compare(p: &Pair, equal: bool); fn see(value: u8); fn write(to: %s<u8>, from: CodePtr<u8>); }
            static CONSTANT: u8 = 5;"""
        body = """
            let mut variable = 6;
            write((&mut variable).into(), (&CONSTANT).into());
            see(variable);
            let (zero, one) = (core::hint::black_box(0u8), core::hint::black_box(1u8));
            let same = |at: u8| -> [GenericPtr<u8>; 3] {
                [Xdata::new(at as u16).into(), Idata::new(at).into(), Code::new(at as u16).into()]
            };
            let [[a, b, c], [d, e, f]] = [same(zero), same(one)];
            let all = [(&variable).into(), (&mut variable).into(), (&CONSTANT).into(), a, b, c, d, e, f, GenericPtr::null()];
            for a in all { see(all.iter().filter(|b| a == **b).count() as u8); }
            for a in &all[..3] { for b in all { compare(&Pair { a: *a, b }, *a == b); } }
            let mut unequal = 0;
            for a in all { for b in all { if (Pair { a, b }) != (Pair { a: b, b: a }) { unequal += 1; } } }
            see(unequal); see(99);"""
        for ram, name in ('xdata', 'XdataPtr'), ('idata', 'IdataPtr'):
            with self.subTest(ram):
                image = self.with_c(part % ram, body, items % name, ram=ram, dependencies=self.CRATE)
                seen = [11, 2, 2, 1, 4, 4, 4, 1, 1, 1, 4, *20 * [11, 1], *10 * [5, 1], 100 - 2 * 2 - 4 * 4 - 4, 99]
                self.assertEqual(list(self.variable(image, '_seen', len(seen))), seen)

    def test_a_pointer_to_the_wrong_memory_does_not_link(self):
        items = """use mcs51::ffi::*;
            unsafe extern "C" { fn part(p: %s<u8>); }
            static CONSTANT: [u8; 2] = [7, 8];
            static mut VARIABLE: u8 = 6;"""
        for ram, name, pointer, message in [
                ('xdata', 'XdataPtr', 'CONSTANT.as_ptr()', "C needs a pointer to XDATA, but this one leads to CODE: .*CONSTANT"),
                ('xdata', 'IdataPtr', '(&raw const VARIABLE)', "to internal RAM, but this one leads to XDATA: .*VARIABLE"),
                ('idata', 'XdataPtr', '(&raw const VARIABLE)', "to XDATA, but this one leads to internal RAM: .*VARIABLE"),
                ('idata', 'CodePtr', '(&raw const VARIABLE)', "to CODE, but this one leads to internal RAM: .*VARIABLE")]:
            memory = {'XdataPtr': '__xdata', 'IdataPtr': '__idata', 'CodePtr': '__code'}[name]
            with self.subTest(name, ram=ram), self.assertRaisesRegex(AssertionError, message):
                self.with_c(f'void part({memory} const unsigned char *p) {{ p; }}', f'part({pointer}.into());', items % name, ram=ram,
                            dependencies=self.CRATE)

    def test_a_variable_of_c(self):
        part = """
            %s unsigned char there;
            __xdata unsigned char seen[3]; __xdata unsigned char end;
            void see(unsigned char value) { seen[end++] = value; }
            void part(void) { see(there); there = 6; }"""
        items = 'unsafe extern "C" { static mut there: u8; fn part(); fn see(value: u8); }'
        for ram, variable in [('xdata', '__xdata'), ('idata', '__data'), ('idata', '__idata'), ('idata', '__idata __at (0x90)'),
                              # That fills the RAM below 0x80.
                              ('idata', '__idata unsigned char fill[110]; __idata')]:
            with self.subTest(variable, ram=ram):
                image = self.with_c(part % variable, 'there = 5; part(); see(there); see(7);', items, ram=ram)
                self.assertEqual(self.variable(image, '_seen', 3), b'\5\6\7')

    def test_a_variable_of_c_in_another_memory_does_not_link(self):
        items = 'unsafe extern "C" { static there: u8; fn part(value: u8); }'
        for ram, variable, memories in [
                ('xdata', '__data unsigned char there;', "is in internal RAM, but its declaration means XDATA"),
                ('xdata', '__idata unsigned char there;', "is in internal RAM, but its declaration means XDATA"),
                ('xdata', '__bit there;', "is in BIT, but its declaration means XDATA"),
                ('xdata', '__code const unsigned char there = 5;', "is in CODE, but its declaration means XDATA"),
                ('idata', '__xdata unsigned char there;', "is in XDATA, but its declaration means internal RAM"),
                ('idata', '__xdata unsigned char there = 5;', "is in XDATA, but its declaration means internal RAM"),
                ('idata', '__bit there;', "is in BIT, but its declaration means internal RAM"),
                ('idata', 'const unsigned char there = 5;', "is in CODE, but its declaration means internal RAM")]:
            with self.subTest(variable, ram=ram), self.assertRaisesRegex(AssertionError, "static '_there' " + memories):
                self.with_c(f'{variable} void part(unsigned char value) {{ value; }}', 'part(there);', items, ram=ram)

    def test_functions_of_rust_with_the_same_body(self):
        """The compiler keeps one body. C calls each function with arguments in the variables of its own name."""
        function = """
            #[unsafe(%s)] extern "C" fn rust_%d(a: u8, b: u16, c: u8) -> u16 {
                let mut x = b; for _ in 0..c { x = x.rotate_left(3) ^ a as u16; } x
            }"""
        part = '__xdata unsigned int seen[9]; __xdata unsigned char end; void see(unsigned int value) { seen[end++] = value; }'

        def result(a, b, c):
            for _ in range(c):
                b = (b << 3 | b >> 13) & 0xffff ^ a
            return b

        for model in 'small', 'large':
            for count in 2, 3:
                for calls_in_rust in (), (1,), (0, 1):
                    with self.subTest(model=model, count=count, calls_in_rust=calls_in_rust):
                        names = ['no_mangle' if n % 2 == 0 else f'export_name = "mix_{n}"' for n in range(count)]
                        in_c = ['mix_%d' % n if n % 2 else 'rust_%d' % n for n in range(count)]
                        calls = ''.join(f' see({name}({n + 1}, 0x1234, {n + 2}));' for n, name in enumerate(in_c))
                        c = part + ''.join(f' extern unsigned int {name}(unsigned char a, unsigned int b, unsigned char c);'
                                           for name in in_c) + f' void part(void) {{{calls} }}'
                        items = ''.join(function % (name, n) for n, name in enumerate(names))
                        items += 'unsafe extern "C" { fn part(); fn see(value: u16); }'
                        body = ''.join(f'see(rust_{n}(core::hint::black_box({n + 5}), 0x4321, 3));' for n in calls_in_rust)
                        image = self.with_c(c, f'part(); {body} see(7);', items, model)
                        expected = [result(n + 1, 0x1234, n + 2) for n in range(count)]
                        expected += [result(n + 5, 0x4321, 3) for n in calls_in_rust] + [7]
                        self.assertEqual(struct.unpack(f'<{len(expected)}H', self.variable(image, '_seen', 2 * len(expected))),
                                         tuple(expected))

    def test_an_address_and_a_pointer_with_the_same_body(self):
        """The compiler keeps one body for these pairs too, but only a pointer has a byte for the memory in C."""
        items = """unsafe extern "C" { fn part(); fn see(value: usize); }
            static mut KEPT: usize = 0;
            static mut VARIABLE: u8 = 0;
            #[unsafe(no_mangle)] extern "C" fn keep_address(x: usize) { unsafe { see(1); (&raw mut KEPT).write_volatile(x) } }
            #[unsafe(no_mangle)] extern "C" fn keep_pointer(x: *mut u8) {
                unsafe { see(1); (&raw mut KEPT).cast::<*mut u8>().write_volatile(x) }
            }
            #[unsafe(no_mangle)] extern "C" fn kept_address() -> usize { unsafe { see(2); (&raw const KEPT).read_volatile() } }
            #[unsafe(no_mangle)] extern "C" fn kept_pointer() -> *mut u8 {
                unsafe { see(2); (&raw const KEPT).cast::<*mut u8>().read_volatile() }
            }"""
        # B has the byte that names the memory. C leaves the one of the other memory there.
        part = """
            __xdata unsigned int seen[20]; __xdata unsigned char end; __sfr __at (0xf0) B;
            void see(unsigned int value) { seen[end++] = value; B = OTHER; }
            extern void keep_address(unsigned int x); extern unsigned int kept_address(void);
            extern void keep_pointer(unsigned char *x); extern unsigned char *kept_pointer(void);
            __%s unsigned char there;
            void part(void) {
                keep_address((unsigned int)&there); *kept_pointer() = 5; see(there);
                keep_pointer(&there + 1); see(kept_address() - (unsigned int)&there);
            }"""
        body = """part(); let there = &raw mut VARIABLE;
            keep_address(there as usize); *kept_pointer() = 6; see(there.read_volatile() as usize);
            keep_pointer(there.wrapping_add(3)); see(kept_address() - there as usize);"""
        for ram, other in ('xdata', '0x40'), ('idata', '0x00'):
            with self.subTest(ram):
                image = self.with_c(f'#define OTHER {other}\n' + part % ram, body, items, ram=ram)
                seen = 1, 2, 5, 1, 2, 1, 1, 2, 6, 1, 2, 3
                self.assertEqual(struct.unpack('<12H', self.variable(image, '_seen', 24)), seen)

    def test_enums(self):
        """`#[repr(C)]` has the size and the sign that SDCC chooses."""
        ranges = [(5, 5), (0, 255), (0, 256), (200, 32767), (-1, -1), (-128, 127), (-129, 0), (-1, 128), (-32768, 32767)]
        part, items, body, seen = '__xdata long seen[60]; __xdata unsigned char end;', '', '', []
        for n, values in enumerate(ranges):
            names = [f'V{n}_{i}' for i in range(len(set(values)))]
            both = '{ ' + ', '.join(f'{name} = {value}' for name, value in zip(names, values)) + ' }'
            part += f"""
                enum e{n} {both};
                void see{n}(enum e{n} e, const enum e{n} *p, unsigned char size) {{
                    seen[end++] = e; seen[end++] = *p; seen[end++] = size == sizeof e;
                }}"""
            items += f"""
                #[derive(Clone, Copy)] #[repr(C)] enum E{n} {both}
                unsafe extern "C" {{ fn see{n}(e: E{n}, p: &E{n}, size: u8); }}"""
            for name, value in zip(names, values):
                body += f'see{n}(E{n}::{name}, &E{n}::{name}, size_of::<E{n}>() as u8);'
                seen += [value, value, 1]
        image = self.with_c(part, body, items)
        self.assertEqual(struct.unpack(f'<{len(seen)}l', self.variable(image, '_seen', 4 * len(seen))), tuple(seen))

    def test_parameters_that_rust_cannot_pass(self):
        for c, message in [('__bit a, unsigned char b', r'the first argument of _f is a structure or a __bit in C: _f_PARM_1 '),
                           ('struct { char c; } a, unsigned char b', 'the first argument of _f is a structure or a __bit '),
                           ('unsigned char a, __bit b', r'argument 2 of _f is in the section \.mcs51\.bit\.')]:
            with self.subTest(c), self.assertRaisesRegex(AssertionError, message):
                self.with_c(f'void f({c}) {{ a; b; }}', 'f(1, 2);', 'unsafe extern "C" { fn f(a: u8, b: u8); }')

    def test_the_c_library_and_the_runtime_library(self):
        """Both have a `strlen`. `extern "C"` means the one of C, `extern "Rust"` and `core` the one of the runtime library."""
        part = '__xdata unsigned char seen[3];'
        items = """use core::ffi::{CStr, c_char};
            mod c { unsafe extern "C" { pub fn strlen(s: *const core::ffi::c_char) -> usize; } }
            #[allow(invalid_runtime_symbol_definitions)]
            mod runtime { unsafe extern "Rust" { pub fn strlen(s: *const core::ffi::c_char) -> usize; } }
            unsafe extern "C" { static mut seen: [u8; 3]; }
            static mut TEXT: [c_char; 5] = [97, 98, 99, 100, 0];
            fn text(from: usize) -> *const c_char { unsafe { (&raw const TEXT).cast::<c_char>().add(from) } }"""
        body = """seen[0] = c::strlen(text(0)) as u8; seen[1] = runtime::strlen(text(1)) as u8;
            seen[2] = CStr::from_ptr(text(2)).to_bytes().len() as u8;"""
        image = self.with_c(part, body, items)
        self.assertEqual(self.variable(image, '_seen', 3), bytes([4, 3, 2]))
        self.assertLessEqual({'_strlen', 'strlen.program'}, symbols(image).keys())
        with self.assertRaisesRegex(AssertionError, 'undefined symbol: _strlen'):
            self.with_c(part, body, items, libraries=())

    COMPARED = {
        'main.c': """
            #include <8052.h>
            __xdata __at(0x1000) unsigned char fixed_x[16];
            __xdata __at(0x1100) unsigned char set_x[3] = {1, 2, 3};
            __code __at(0x0800) const unsigned char fixed_c[3] = {7, 8, 9};
            __data __at(0x35) unsigned char fixed_d;
            __idata __at(0x90) unsigned char fixed_i[4];
            __bit __at(0x10) fixed_b;
            __bit flag, other;
            __sbit __at(0x90) pin;
            __data unsigned char direct = 9;
            __idata unsigned int indirect = 0x1234;
            __xdata unsigned int external = 0x5678;
            __xdata unsigned char *__code pointers[2] = { fixed_x, set_x + 1 };
            extern void part(void);
            void (*__code functions[2])(void) = { part, part };
            unsigned char bits(__bit b) __reentrant { other = b; return b ? direct : 3; }
            void timer(void) __interrupt(1) __using(2) { flag = 1; fixed_d++; }
            void serial(void) __interrupt(4) { part(); }
            void main(void) {
                P1 = fixed_c[P0 & 1];
                if (bits(flag)) fixed_x[1] = set_x[2];
                fixed_i[1] = indirect + external; pin = fixed_b; *pointers[P0] = 1;
                while (1);
            }""",
        'part.c': """
            unsigned long product;
            static __xdata unsigned char many[40];
            static const char text[] = "text";
            unsigned char choose(unsigned char a) {
                switch (a) {
                case 0: return 7;
                case 1: product++;
                case 2: return 9;
                case 3: return 1;
                case 4: return 2;
                }
                return many[a];
            }
            void part(void) { const char *p = text; product *= choose(many[1]); while (*p) many[2] += *p++; }""",
        'forms.asm': """
                .module forms
                .globl  _part
                .area   BIT_BANK (REL,OVR,DATA)
            bits:
                .ds     1
                first = bits[0]
                fourth = bits[3]
                .area   DSEG (DATA)
            _near:: .ds 3
                .area   IABS (ABS,DATA)
                .org    0x24
            _fixed:: .ds 1
                .area   XABS (ABS,XDATA)
                .org    0x1200
            _far::  .ds 2
                .area   CSEG (CODE)
            _forms::
                setb    first
                mov     c,fourth
                mov     a,bits
                push    bits
                mov     a,_fixed
                mov     dptr,#(_far + 1)
                mov     a,#_far
                mov     a,#(_far >> 8)
                mov     a,_near + 1
                ajmp    _forms
                acall   next
                mov     r0,#_part
                mov     a,#(_part >> 8)
                mov     dptr,#_table
                sjmp    next
            next:
                ret
                .area   CABS (ABS,CODE)
                .org    0x0900
            _table:: .db 1,2,3
                ljmp    _forms
                ljmp    _table
                .area   USER (REL,CON,XDATA)
            _user:: .ds 4
            """}

    def test_the_image_is_that_of_sdld(self):
        """The same objects at the same places give the same bytes."""
        for model in ['small', 'large']:
            with self.subTest(model):
                self.compare(self.project(self.COMPARED), model)

    def compare(self, p, model):
        for name in ('main.c', 'part.c'):
            self.compile(p, name, f'--model-{model}')
        objects = ['main.rel', 'part.rel', 'forms.rel']
        subprocess.run(['sdcc', '-mmcs51', f'--model-{model}', *objects, '-o', 'sdld.ihx'], cwd=p.path, check=True)
        p.write({'mcs51.toml': '[code]\nranges = [[0, 0x7ff], [0x803, 0x8ff], [0x909, 0x7fff]]\n'
                               '[xdata]\nranges = [[0, 0xfff]]\n'
                               '[iram]\nregisters = { first = 0x60, count = 8 }\n'})
        self.linked(p, *objects, '-L', SDCC_LIBRARIES / model, '-l', 'mcs51', '-l', 'long')

        at = {name: int(address, 16) for address, name in
              re.findall(r'(?m)^(?:[A-Z]:)? +([0-9A-F]{8})  (\S+)', (p.path / 'sdld.map').read_text())}
        code_area = {'CSEG': '.text', 'CONST': '.mcs51.code.rodata', 'GSINIT': '.mcs51.start.init'}
        places = [(at[f's_{area}'], f'{prefix}.*.{area}') for area, prefix in code_area.items()]
        places += [(at['sdcc_atomic_exchange_rollback_st'], '.text.*.HOME'), (at['_direct'], '.mcs51.data1.bss.*.DSEG'),
                   (at['s_ISEG'], '.mcs51.data2.bss.*.ISEG'), (at['s_XSEG'], '.mcs51.xdata.bss.*.XSEG'),
                   (at['s_USER'], '.mcs51.xdata.bss.*.USER'), (at['s_BSEG'], '.mcs51.bit.bss.*'),
                   (0x0b, '.mcs51.vector.1'), (0x23, '.mcs51.vector.4')]
        # sdld puts these of all objects at the same place.
        places += [(at['s_OSEG'], f'.mcs51.data1.bss.{module}.OSEG.*') for module in ('part', '_mullong')]
        fixed = re.findall(r'(?m)^  \.text\.at\S+ (\w+) : { KEEP\(\*\((.*)\)\)', (p.path / 'app.ld').read_text())
        places += [(int(at, 16), section) for at, section in fixed]
        script = ''.join(f'__mcs51_data_{name} = 0;' for name in ('start', 'end', 'load')) + '\nSECTIONS {\n'
        script += ''.join(f'.o{i} {at:#x} : AT({at:#x}) {{ *({section}) }}\n' for i, (at, section) in enumerate(places))
        script += f'.data {at["s_XISEG"]:#x} : AT({at["s_XINIT"]:#x}) {{ *(.mcs51.xdata.init.*) }}\n'
        script += f'__mcs51_bit_bank = {at["s_BIT_BANK"]:#x}; __mcs51_bit_bank_bits = {(at["s_BIT_BANK"] - 0x20) * 8:#x};\n}}'
        p.write({'same.ld': script})
        converted = sorted((p.path / 'app.sdcc').iterdir(), key=lambda f: int(f.name.split('-')[0]))
        linker = Project.toolchain / 'lib/rustlib' / TARGET / 'llvm/bin/ld.lld'
        r = subprocess.run([linker, '-m', 'elf32-mcs51', '-T', 'same.ld', '--no-check-sections', '-e', '0',
                            '-o', 'same.elf', *converted], cwd=p.path, text=True, capture_output=True)
        self.assertEqual((r.returncode, r.stderr), (0, ''))
        elf, ours = (p.path / 'same.elf').read_bytes(), {}
        headers, count = struct.unpack_from('<I12xH', elf, 28)
        for i in range(count):
            kind, offset, _, address, size = struct.unpack_from('<5I', elf, headers + 32 * i)
            ours |= dict(enumerate(elf[offset:offset + size], address)) if kind == 1 else {}
        theirs = code(p.path / 'sdld.ihx')
        different = {a for a in ours.keys() | theirs.keys() if ours.get(a, 0) != theirs.get(a, 0)}
        startup = {0, 1, 2, 3, 0x13, 0x1b, *range(at['s_GSINIT0'], at['s_GSINIT']), *range(at['s_GSFINAL'], at['s_CSEG']),
                   *range(at['___sdcc_external_startup'], at['s_CONST'])}
        self.assertEqual(sorted(map(hex, different - startup)), [])
        self.assertGreater(len(theirs.keys() - startup), 500)

    DEEP = {
        'pointers': """
            typedef unsigned char (*Plain)(unsigned char);
            typedef void (*Reentrant)(unsigned char, unsigned char) __reentrant;
            __xdata unsigned char seen[8];
            unsigned char at;
            static void put(unsigned char x) { seen[at++ & 7] = x; }
            static unsigned char plain(unsigned char x) { put(x); return x; }
            static void framed(unsigned char x, unsigned char y) __reentrant {
                unsigned char frame[9];
                frame[x & 7] = y;
                put(frame[x & 7]);
            }
            static __code const Plain table[2] = { plain, plain };
            Plain variable = plain;
            static void apply(Reentrant f, unsigned char x) { f(x, x + 1); }
            void main(void) { table[at & 1](1); variable(2); apply(framed, 3); while (1); }""",
        'switches': """
            __xdata unsigned char seen[8];
            static void put(unsigned char x) { seen[x & 7] = x; }
            static void one_table(unsigned char x) {
                switch (x) { case 0: put(9); break; case 1: put(3); case 2: put(4); break; case 3: put(5); break; case 4: put(6); }
            }
            static void two_tables(unsigned char x) {
                switch (x) { %s }
            }
            void main(void) { unsigned char x; for (x = 0; x < 20; x++) { one_table(x); two_tables(x); } while (1); }
            """ % ' '.join(f'case {i}: put({i * 7 % 19}); break;' for i in range(20)),
        # One handler interrupts the other one, both of them at the deepest place.
        'handlers': """
            #include <8052.h>
            __xdata unsigned char seen;
            volatile unsigned char count;
            static void leaf(void) __reentrant { count++; }
            static void called(void) __reentrant { unsigned char i; for (i = 0; i < 50; i++) leaf(); }
            void (*pointer)(void) __reentrant = called;
            void slow(void) __interrupt(1) { pointer(); }
            void fast(void) __interrupt(3) __using(1) { count++; }
            static void wait(void) { unsigned char i, j; for (i = 0; i < 40; i++) for (j = 0; j < 200; j++); }
            void main(void) {
                TMOD = 0x22; TH0 = 0x80; TH1 = 0xe5; TR0 = TR1 = 1; PT1 = 1; IE = 0x8a;
                wait();
                EA = 0; seen = count;
                while (1);
            }"""}

    def test_the_stack_is_as_deep_as_computed(self):
        for model in ['small', 'large']:
            for name, source in self.DEEP.items():
                with self.subTest(f'{name}, {model}'):
                    p = self.project({'main.c': source})
                    self.compile(p, 'main.c', f'--model-{model}')
                    self.assert_depth(self.linked(p, 'main.rel', '-L', SDCC_LIBRARIES / model, '-l', 'mcs51', '-l', 'sdcc'))

    def assert_depth(self, image):
        """The program uses as much of the stack as the linker has computed."""
        stack = re.search(r'(?m)^stack: \d+ bytes, (0x..) to 0xff; the program needs (\d+)$',
                          image.with_suffix('.size').read_text())
        r = subprocess.run([Project.toolchain / 'bin/mcs51-emu', '--dump', image.with_suffix('.elf')], text=True,
                           capture_output=True, check=True)
        highest = re.search(r'highest sp=(0x..)', r.stderr)[1]
        self.assertEqual(int(highest, 16) + 1 - int(stack[1], 16), int(stack[2]))

    def test_the_stack_of_calls_through_pointers_in_both_directions(self):
        part = """
            typedef unsigned char (*function)(unsigned char, unsigned char) __reentrant;
            __xdata unsigned char seen;
            static unsigned char same(unsigned char x) { return x; }
            unsigned char in_c(unsigned char a, unsigned char b) __reentrant {
                unsigned char frame[%d];
                frame[a & 1] = same(b);
                return frame[a & 1];
            }
            function get(void) { return in_c; }
            void apply(function f) { seen = f(5, 3); }"""
        items = """
            type Function = extern "C" fn(u8, u8) -> u8;
            unsafe extern "C" { static mut seen: u8; fn get() -> Function; fn apply(f: Function); }
            #[inline(never)] fn deeper(x: u8) -> u8 { x ^ unsafe { (&raw const seen).read_volatile() } }
            #[inline(never)] fn deep(x: u8) -> u8 { deeper(x) ^ deeper(x + 1) }
            extern "C" fn in_rust(a: u8, b: u8) -> u8 { deep(a) ^ deep(b) }"""
        for model in 'small', 'large':
            for deepest, frame in ('Rust', 2), ('C', 40):
                with self.subTest(f'{deepest}, {model}'):
                    body = '(&raw mut seen).write_volatile(get()(5, 3)); apply(in_rust); apply(get());'
                    self.assert_depth(self.with_c(part % frame, body, items, model))

    # A timer calls the same function as `main`.
    SHARED = """
        #include <8052.h>
        __xdata unsigned int seen;
        __xdata unsigned int other;
        %s
        void timer(void) __interrupt(1) { other = add(1, other); }
        void main(void) {
            unsigned int sum = 0, i;
            TMOD = 2; TR0 = 1; ET0 = 1; EA = 1;
            for (i = 0; i < 100; i++) { %s }
            EA = 0; seen = sum;
            while (1);
        }"""
    ADD = 'unsigned int add(unsigned char a, unsigned int b) %s { return a + b; }'
    HINT = 'Compile such a function as __reentrant, or call it only in critical sections and add it to [interrupts] ' \
           'protected in mcs51.toml\n'

    def test_a_c_function_that_two_contexts_call(self):
        fixed, call = self.ADD % '', 'sum = add(3, sum);'
        for model in ['small', 'large']:
            for name, items, body, profile, message in [
                    ('fixed places', fixed, call, '',
                     'error: two contexts can run _add at the same time, but its parameters or locals have a fixed place\n'
                     '  program: _main -> _add\n  interrupt 1: _timer -> _add\n' + self.HINT),
                    ('reentrant', self.ADD % '__reentrant', call, '', ''),
                    ('protected', fixed, 'EA = 0; sum = add(3, sum); EA = 1;', '[interrupts]\nprotected = ["_add"]', ''),
                    ('a static variable', 'unsigned int add(unsigned char a, unsigned int b) __reentrant\n'
                     '{ static unsigned char calls; calls++; return a + b; }', call, '', '')]:
                with self.subTest(f'{name}, {model}'):
                    p = self.project({'main.c': self.SHARED % (items, body)}, {'mcs51.toml': profile})
                    self.compile(p, 'main.c', f'--model-{model}')
                    r = self.link(p, 'main.rel', '-L', SDCC_LIBRARIES / model, '-l', 'mcs51', '-l', 'sdcc')
                    self.assertEqual(r.stderr, message)
                    if not message:
                        self.assertEqual(simulate_symbol(p.path / 'app.hex', '_seen', 2), bytes([300 & 255, 300 >> 8]))

    def test_a_c_function_that_others_end_with(self):
        """SDCC makes a jump of the last call in a function."""
        source = """
            #include <8052.h>
            __xdata unsigned char seen, other;
            unsigned char zero(void) { return 0; }
            unsigned char add(unsigned char a, unsigned char b) { return a + b + zero(); }
            unsigned char in_main(unsigned char x) { return add(x, 3); }
            unsigned char in_timer(unsigned char x) { return add(x, 100); }
            void timer(void) __interrupt(1) { other = in_timer(other); }
            void main(void) { TMOD = 2; TR0 = 1; ET0 = 1; EA = 1; seen = in_main(seen); while (1); }"""
        p = self.project({'main.c': source})
        self.assertEqual((p.path / 'main.asm').read_text().count('ljmp\t_add\n'), 2)
        r = self.link(p, 'main.rel', '-L', SDCC_LIBRARIES / 'small', '-l', 'mcs51')
        self.assertEqual(r.stderr, 'error: two contexts can run _add at the same time, but its parameters or locals have a '
                                   'fixed place\n  program: _main -> _in_main -> _add\n'
                                   '  interrupt 1: _timer -> _in_timer -> _add\n' + self.HINT)

    def test_rust_contexts_in_a_function_of_c(self):
        """The same for a C function that two contexts in Rust call."""
        part = """
            __xdata unsigned char seen;
            void part(void) { unsigned char i, sum[4]; for (i = 0; i < 4; i++) sum[i] = i; seen = sum[seen & 3]; }"""
        script = PROFILE_HERE.replace('}\n', """
            println!("cargo::rustc-link-arg={}/part.rel", env!("CARGO_MANIFEST_DIR"));
        }\n""")
        items = """
            unsafe extern "C" { fn part(); }
            #[mcs51::interrupt(TIMER0)] fn tick() { unsafe { part() } }"""
        p = self.project({'part.c': part}, {'src/main.rs': program('unsafe { part() } out(0);', items), 'build.rs': script,
                                            'Cargo.toml': MANIFEST + f'[dependencies]\nmcs51 = {{ path = "{REPO}/mcs51", default-features = false }}\n'})
        message = p.rejected()
        self.assertIn('two contexts can run _part at the same time', message)
        self.assertRegex(message, r'\n *program: .*main.* -> _part\n *interrupt 1: \w+ -> _part\n')

    def called(self, caller, callee, options=((), ()), model='small', libraries='', call='add(3, 4)'):
        """`main.c` calls `add` of `part.c`, which each of them declares in its own way."""
        p = self.project({}, {'main.c': """__xdata unsigned char seen[2]; __sfr __at (0xf7) PSBANK;
            extern unsigned char add(%s;
            volatile int three = 3, product;
            void main(void) { seen[0] = %s; product = three * three; seen[1] = product; while (1); }""" % (caller, call),
                              'part.c': 'unsigned char add(%s { return a + b; }' % callee})
        for name, extra in zip(['main.c', 'part.c'], options):
            self.compile(p, name, f'--model-{model}', *extra)
        folder = SDCC_LIBRARIES / (libraries or model)
        r = self.link(p, 'main.rel', 'part.rel', '-L', folder, '-l', 'int', '-l', 'sdcc', '-l', 'mcs51')
        return p, r

    HOW = ('\nThe declaration of a function in C has to say __reentrant where the definition does, and only there. '
           '--stack-auto says it for all functions, and --int-long-reent for those of arithmetic. Both need the libraries of '
           'SDCC in its folders *-stack-auto\n')

    def test_arguments_on_the_stack_for_a_c_function_that_has_them_in_variables(self):
        fixed, reentrant = 'unsigned char a, unsigned char b)', 'unsigned char a, unsigned char b) __reentrant'
        auto, arithmetic = ['--stack-auto'], ['--int-long-reent']
        for model in 'small', 'large':
            for name, caller, callee, options, libraries in [
                    ('variables', fixed, fixed, ([], []), ''),
                    ('stack', reentrant, reentrant, ([], []), ''),
                    ('variables, __banked', fixed + ' __banked', fixed + ' __banked', ([], []), ''),
                    ('stack, __banked', reentrant + ' __banked', reentrant + ' __banked', ([], []), ''),
                    ('--stack-auto', fixed, fixed, (auto, auto), '-stack-auto'),
                    ('--stack-auto and __reentrant', fixed, reentrant, (auto, []), '-stack-auto')]:
                with self.subTest(name, model=model):
                    p, r = self.called(caller, callee, options, model, model + libraries)
                    self.assertEqual((r.returncode, r.stderr), (0, ''))
                    self.assertEqual(simulate_symbol(p.path / 'app.hex', '_seen', 2), bytes([7, 9]))

            arithmetic_of = rf'  main\.rel calls __mulint in .*/{model}/libint\.lib\(_mulint\.rel\)\n'
            add = r'  main\.rel calls _add in part\.rel\n'
            for name, caller, callee, options, calls in [
                    ('__reentrant', reentrant, fixed, ([], []), add),
                    ('__reentrant and __banked', reentrant + ' __banked', fixed + ' __banked', ([], []), add),
                    ('variable arguments', 'unsigned char a, ...)', fixed, ([], []), add),
                    ('--stack-auto', fixed, fixed, (auto, []), arithmetic_of + add),
                    ('--int-long-reent', fixed, fixed, (arithmetic, []), arithmetic_of)]:
                with self.subTest(name, model=model):
                    p, r = self.called(caller, callee, options, model)
                    self.assertRegex(r.stderr, r'^error: C passes arguments on the stack to functions that take them from '
                                               r'variables:\n' + calls + re.escape(self.HOW[1:]) + '$')
                    self.assertFalse((p.path / 'app.hex').exists())

    # Main and a timer call `mix` through C. Main counts its wrong sums.
    MIXED = """
        use mcs51::reg51::*;
        unsafe extern "C" { fn in_main(x: u8) -> u8; fn in_timer(x: u8) -> u8; }
        #[unsafe(no_mangle)] extern "C" fn mix(a: u8, b: u8) -> u8 { a.wrapping_add(b) }
        #[unsafe(no_mangle)] static mut OUT: [u8; 2] = [0; 2];
        #[mcs51::interrupt(TIMER0)]
        fn tick() { TH0.write(0xfe); unsafe { in_timer(9) }; }
        #[mcs51::entry]
        fn main() -> ! {
            TMOD.write(1); TH0.write(0xfe); TR0.set(); ET0.set();
            unsafe { EA.set() }
            let mut wrong = 0u8;
            for _ in 0..20 { for i in 0..200u8 {
                if unsafe { in_main(i) } != i.wrapping_add(3) { wrong = wrong.saturating_add(1) }
            } }
            unsafe { EA.clear(); (&raw mut OUT).write_volatile([wrong, 1]) }
            loop {}
        }"""

    def mixed(self, model, how='', in_main='return mix(x, 3);', in_timer='mix', profile='', source=MIXED):
        p = Crate.project(self, source, profile)
        (p.path / 'part.c').write_text(f"""
            #include <8052.h>
            extern unsigned char mix(unsigned char a, unsigned char b) {how}, mix_too(unsigned char a, unsigned char b);
            unsigned char in_main(unsigned char x) {{ {in_main} }}
            unsigned char in_timer(unsigned char x) {{ return {in_timer}(x, 100); }}""")
        (p.path / 'build.rs').write_text(PROFILE_HERE.replace('}\n', """
            println!("cargo::rustc-link-arg={}/part.rel", env!("CARGO_MANIFEST_DIR"));
        }\n"""))
        self.compile(p, 'part.c', f'--model-{model}')
        return p

    def test_a_function_of_rust_that_two_contexts_call_from_c(self):
        """C passes the second argument in a variable."""
        in_rust = self.MIXED.replace('unsafe { in_main(i) }', 'mix(i, 3)').replace('fn in_main(x: u8) -> u8;', '')
        for model in 'small', 'large':
            with self.subTest(model):
                self.assertRegex(self.mixed(model).rejected(),
                                 r'error: two contexts can run _mix at the same time, but C passes its arguments at a fixed '
                                 r'place\n *program: .*main.* -> _in_main -> _mix\n *interrupt 1: .* -> _in_timer -> _mix\n'
                                 r' *Declare such a function as __reentrant in C, or call it only in critical sections and '
                                 r'add it to \[interrupts\] protected in mcs51\.toml\n')
            critical = 'unsigned char sum; EA = 0; sum = mix(x, 3); EA = 1; return sum;'
            for name, options in [
                    ('reentrant', {'how': '__reentrant'}),
                    ('protected', {'in_main': critical, 'profile': '[interrupts]\nprotected = ["_mix"]\n'}),
                    ('main calls it in Rust', {'source': in_rust})]:
                with self.subTest(name, model=model):
                    self.assertEqual(self.variable(self.mixed(model, **options).build() / 'app.hex', '_OUT', 2), b'\0\1')

    def test_functions_of_rust_with_the_same_body_that_two_contexts_call_from_c(self):
        """Each has variables of its own for its arguments."""
        too = '#[unsafe(no_mangle)] extern "C" fn mix_too(a: u8, b: u8) -> u8 { a.wrapping_add(b) }'
        for model in 'small', 'large':
            with self.subTest(model):
                p = self.mixed(model, in_timer='mix_too', source=self.MIXED + too)
                self.assertEqual(self.variable(p.build() / 'app.hex', '_OUT', 2), b'\0\1')
            for name in 'mix', 'mix_too':
                with self.subTest(name, model=model):
                    p = self.mixed(model, in_main=f'return {name}(x, 3);', in_timer=name, source=self.MIXED + too)
                    self.assertIn(f'two contexts can run _{name} at the same time', p.rejected())

    def test_arguments_in_variables_for_a_c_function_that_has_them_on_the_stack(self):
        fixed, reentrant = 'unsigned char a, unsigned char b)', 'unsigned char a, unsigned char b) __reentrant'
        for name, callee, options in ('__reentrant', reentrant, []), ('--stack-auto', fixed, ['--stack-auto']):
            with self.subTest(name):
                _, r = self.called(fixed, callee, ([], options))
                self.assertIn('ld.lld: error: undefined symbol: _add_PARM_2\n', r.stderr)
                self.assertTrue(r.stderr.endswith(
                    '\nerror: C passes arguments in variables to functions that do not have these, because they take them from '
                    'the stack or have fewer parameters: _add' + self.HOW), r.stderr)

    def test_a_call_in_c_without_the_arguments(self):
        """The program links, as the function may not need them."""
        fixed, bit = 'unsigned char a, unsigned char b)', 'unsigned char a, __bit b)'
        for name, caller, callee, call in [('no prototype', ')', fixed, 'add()'), ('a bit', bit + '__reentrant', bit, 'add(3, 1)')]:
            with self.subTest(name):
                p, r = self.called(caller, callee, call=call)
                self.assertEqual((r.returncode, r.stderr), (
                    0, 'warning: C calls functions without the arguments that they take from variables:\n'
                       '  main.rel calls _add in part.rel\nTheir declaration needs all parameters of the definition, and '
                       '__reentrant only if the definition has it\n'))
                self.assertTrue((p.path / 'app.hex').exists())

    def test_a_pointer_in_c_to_a_function_with_arguments_in_variables(self):
        pointer = 'unsigned char (*%s)(unsigned char, unsigned char) __reentrant'
        for how in '', '__reentrant':
            add = f'unsigned char add(unsigned char a, unsigned char b) {how}'
            body = '{ return a + b; }'
            for name, head, part, call, place in [
                    ('a variable', f'extern {add}; {pointer % "p"};', add + body, 'p = add; seen = p(3, 4);', 'part.rel'),
                    ('a table', f'extern {add}; {pointer % "__code p[2]"} = {{add, add}};', add + body, 'seen = p[1](3, 4);',
                     'part.rel'),
                    ('the same file', f'{add} {body} {pointer % "p"};', '', 'p = add; seen = p(3, 4);', 'main.rel'),
                    ('a direct call as well', f'extern {add}; {pointer % "p"};', add + body, 'p = add; seen = p(3, add(4, 0));',
                     'part.rel')]:
                with self.subTest(name, how=how):
                    main = f'__xdata unsigned char seen; {head} void main(void) {{ {call} while (1); }}'
                    p = self.project({'main.c': main, 'part.c': part + 'void part(void) {}'})
                    r = self.link(p, 'main.rel', 'part.rel', '-L', SDCC_LIBRARIES / 'small', '-l', 'sdcc')
                    self.assertEqual(r.returncode, 0, r.stderr)
                    if how:
                        self.assertEqual((r.stderr, simulate_symbol(p.path / 'app.hex', '_seen', 1)), ('', b'\7'))
                    else:
                        self.assertEqual(r.stderr, 'warning: C takes the address of functions that take their arguments from '
                                                   'variables, but a call through a pointer passes them on the stack:\n'
                                                   f'  main.rel uses _add in {place}\nDeclare them as __reentrant\n')

    def test_c_objects_that_call_a_function_of_rust_in_different_ways(self):
        source = self.MIXED.replace('unsafe extern "C" {', 'unsafe extern "C" { fn other(x: u8) -> u8;')
        source = source.replace('!= i.wrapping_add(3)', '!= i.wrapping_add(3) || unsafe { other(i) } != i.wrapping_add(7)')
        profile = '[interrupts]\nprotected = ["_mix"]\n'
        for how, other in [('', ''), ('__reentrant', '__reentrant'), ('', '__reentrant')]:
            with self.subTest(how=how, other=other):
                in_main = 'unsigned char sum; EA = 0; sum = mix(x, 3); EA = 1; return sum;'
                p = self.mixed('small', how, in_main, profile=profile, source=source)
                p.write({'other.c': f"""
                    #include <8052.h>
                    extern unsigned char mix(unsigned char a, unsigned char b) {other};
                    unsigned char other(unsigned char x) {{ unsigned char sum; EA = 0; sum = mix(x, 7); EA = 1; return sum; }}
                    """, 'build.rs': (p.path / 'build.rs').read_text().replace('}\n', """
                    println!("cargo::rustc-link-arg={}/other.rel", env!("CARGO_MANIFEST_DIR"));
                }\n""")})
                self.compile(p, 'other.c')
                if how == other:
                    self.assertEqual(self.variable(p.build() / 'app.hex', '_OUT', 2), b'\0\1')
                else:
                    self.assertRegex(p.rejected(), r'error: C passes arguments on the stack to functions that take them from '
                                                   r'variables:\n *.*other\.rel calls _mix, but .*part\.rel uses variables\n')

    # Main and the task `blink` call `part`, which gives 4 * seen + 6. `pause` switches from one to the other.
    TASKS = """
        use mcs51::task::Task;
        unsafe extern "C" {
            fn part();
            #[link_name = "seen"] static mut SEEN: u8;
        }
        #[unsafe(no_mangle)] static mut OUT: [u8; 2] = [0; 2];
        #[unsafe(no_mangle)]
        extern "C" fn pause() { unsafe { core::mem::zeroed::<Task<blink>>().switch() } }
        fn sum(seed: u8) -> u8 { unsafe { SEEN = seed; part(); (&raw const SEEN).read_volatile() } }
        #[mcs51::task]
        fn blink(main: Task<blink>) -> ! {
            unsafe { (&raw mut OUT).cast::<u8>().add(1).write_volatile(sum(20)) }
            loop { unsafe { main.switch() } }
        }
        #[mcs51::entry]
        fn main(blink: Task<blink>) -> ! {
            unsafe {
                (&raw mut OUT).cast::<u8>().write_volatile(sum(1));
                blink.switch();
            }
            loop {}
        }"""
    WITH_AN_ARRAY = """{
            unsigned char i, t[4];
            for (i = 0; i < 4; i++) t[i] = seen + i;
            WAIT
            for (seen = i = 0; i < 4; i++) seen += t[i];
        }"""

    def tasks(self, body, profile='', source=TASKS, options=(), model='small'):
        p = Crate.project(self, source, profile)
        (p.path / 'part.c').write_text(f'extern void pause(void); __xdata unsigned char seen; void part(void) {body}')
        (p.path / 'build.rs').write_text(PROFILE_HERE.replace('}\n', """
            println!("cargo::rustc-link-arg={}/part.rel", env!("CARGO_MANIFEST_DIR"));
            println!("cargo::rustc-link-search=%s");
            println!("cargo::rustc-link-lib=sdcc");
        }\n""" % (SDCC_LIBRARIES / model)))
        self.compile(p, 'part.c', *options)
        return p

    def check_tasks(self, project):
        self.assertEqual(simulate_symbol(project.build() / 'app.hex', '_OUT', 2), bytes([4 * 1 + 6, 4 * 20 + 6]))

    def test_a_c_function_that_two_tasks_call(self):
        self.check_tasks(self.tasks(self.WITH_AN_ARRAY.replace('WAIT', '')))
        for profile in ['', '[interrupts]\nprotected = ["_part"]\n']:
            with self.subTest('both wait in it', profile=profile):
                message = self.tasks(self.WITH_AN_ARRAY.replace('WAIT', 'pause();'), profile).rejected()
                self.assertIn('two contexts can run _part at the same time', message)
                self.assertRegex(message, r'\n *program: .*main.* -> _part\n *task blink: .*blink.* -> _part\n'
                                          r' *No task may switch to another one in such a function\n')

    def test_a_c_function_with_a_frame_in_which_tasks_wait(self):
        """Its locals are on the stack, but it finds them through `_bp`."""
        waits = self.WITH_AN_ARRAY.replace('WAIT', 'pause();')
        for name, body, options in [('reentrant', '__reentrant ' + waits, ()), ('stack', waits, ['--stack-auto'])]:
            for profile in ['', '[stack]\nsize = 60\n[tasks.blink]\nsize = 60\n']:
                with self.subTest(name, profile=profile):
                    message = self.tasks(body, profile, options=options).rejected()
                    self.assertRegex(message, r'error: these switch to another task in a function of C that needs _bp, its '
                                              r'frame pointer, afterwards\. A switch does not keep it\n'
                                              r' *program: .*main.* -> _part -> _pause -> __mcs51_task_swap\n'
                                              r' *task blink: .*blink.* -> _part -> _pause -> __mcs51_task_swap\n'
                                              r' *Switch to another task outside of such a function\n')
                    self.assertNotIn('it is not known how much stack', message)
        with self.subTest('only main'):
            self.check_tasks(self.tasks('__reentrant ' + waits, source=self.TASKS.replace('sum(20)', '4 * 20 + 6')))
        with self.subTest('no frame'):
            p = self.tasks('__reentrant { unsigned char n = seen; pause(); seen = 4 * n + 6; }')
            self.assertNotIn('_bp', (p.path / 'part.asm').read_text())
            self.check_tasks(p)

    def test_a_function_of_rust_in_which_tasks_wait(self):
        """It has read what C passes it before the other task can go on."""
        waits = '{ extern unsigned char mix(unsigned char a, unsigned char b); seen = mix(seen, seen); }'
        source = self.TASKS + """
            #[unsafe(no_mangle)]
            extern "C" fn mix(a: u8, b: u8) -> u8 { pause(); 3 * a + b + 6 }"""
        for model in 'small', 'large':
            with self.subTest(model):
                self.check_tasks(self.tasks(waits, source=source, options=[f'--model-{model}'], model=model))

    def test_a_handler_in_c_that_calls_rust(self):
        """It does not save the registers of Rust."""
        main = """
            #include <8052.h>
            extern void from_rust(void);
            __xdata unsigned char seen[10];
            static void called(void) { from_rust(); }
            void timer(void) __interrupt(1) { called(); }
            void main(void) { while (1); }"""
        library = HEAD.replace('#![no_main]\n', '') + self.ITEMS.replace('fn part();', '')
        p = self.project({'main.c': main}, {
            'Cargo.toml': MANIFEST + '[lib]\ncrate-type = ["staticlib"]\npath = "lib.rs"\n', 'lib.rs': library})
        r = self.link(p, 'main.rel', p.build() / 'libapp.a', '-L', SDCC_LIBRARIES / 'small', '-l', 'mcs51')
        self.assertRegex(r.stderr, r'^error: the handler of interrupt 1 is in C and gets to Rust, whose registers it does '
                                   r'not save: _timer -> a static function in main.rel \(0x\w+\) -> _from_rust\n')
        self.assertFalse((p.path / 'app.elf').exists())

    # Functions of three objects, each with parameters and locals in OSEG.
    LEAVES = {f'{name}.c': """
            unsigned char NAME(unsigned char a, unsigned char b) NOOVERLAY {
                unsigned char t[SIZE], i;
                for (i = 0; i < SIZE; i++) t[i] = a + i;
                BODY
                for (i = 0; i < SIZE; i++) b += t[i];
                return b;
            }""".replace('NAME', name).replace('SIZE', str(size)) for name, size in [('one', 5), ('two', 9), ('three', 20)]}
    USE_LEAVES = """
        #include <8052.h>
        unsigned char one(unsigned char a, unsigned char b), two(unsigned char a, unsigned char b),
                      three(unsigned char a, unsigned char b);
        __data unsigned char other[OTHER], ticks;
        __xdata unsigned char seen[3];
        void timer(void) __interrupt(1) { HANDLER }
        void main(void) {
            unsigned char i;
            TMOD = 2; TR0 = 1; ET0 = 1; EA = 1;
            for (i = 0; i < 50; i++) { LOCK; seen[0] = one(1, 2); seen[1] = two(i, 0); EA = 1; }
            EA = 0;
            seen[2] = three(seen[1], 3);
            while (1);
        }"""
    # 2 + 5 * 1 + 10, 9 * 49 + 36, 3 + 20 * (477 % 256) + 190
    LEAVES_GIVE = bytes([17, 477 % 256, (3 + 20 * (477 % 256) + 190) % 256])

    def leaves(self, is_tight=False, handler='other[0]++;', body='', profile='', lock=''):
        """A program with the functions, compiled. `body` goes into `one`. `lock` comes before `main` calls `one` and `two`.
        With `is_tight` there are 40 and 56 bytes for direct addresses, and other variables take 14 and 54."""
        sources = {name: text.replace('BODY', body if name == 'one.c' else '').replace('NOOVERLAY', '')
                   for name, text in self.LEAVES.items()}
        sources['main.c'] = self.USE_LEAVES.replace('OTHER', str(53 if is_tight else 1)).replace('HANDLER', handler).replace('LOCK', lock)
        sources['more.c'] = f'__data unsigned char more[{14 if is_tight else 1}];'
        return self.project(sources, {'mcs51.toml': profile})

    def link_leaves(self, project):
        return self.link(project, 'main.rel', 'more.rel', 'one.rel', 'two.rel', 'three.rel', '-L', SDCC_LIBRARIES / 'small', '-l', 'mcs51')

    def check_leaves(self, project, warning=''):
        """Runs the program and returns its report about OSEG."""
        r = self.link_leaves(project)
        self.assertEqual((r.returncode, r.stderr), (0, warning))
        self.assertEqual(simulate_symbol(project.path / 'app.hex', '_seen', 3), self.LEAVES_GIVE)
        return re.search(r'(?m)^OSEG: .*(\n  .*)*', (project.path / 'app.size').read_text())[0]

    def test_objects_share_the_place_of_their_locals(self):
        # Each function has the parameter `b` and an array.
        self.assertEqual(self.check_leaves(self.leaves()), 'OSEG: 21 bytes, which 3 objects share. Apart they would take 37')
        self.check_leaves(self.leaves(is_tight=True))

    CURE = 'Compile one of these functions as __reentrant or with #pragma nooverlay, or call it only in critical sections ' \
           'and add it to [interrupts] protected in mcs51.toml'

    def test_objects_do_not_share_if_a_handler_can_come_between(self):
        why = 'two contexts can run _one and _three at the same time\n  program: _main -> _one\n  interrupt 1: _timer -> _three'
        # The program calls `three` too, while interrupts are off.
        handler = 'if (!(++ticks & 15)) other[0] = three(1, 2);'
        protected = '[interrupts]\nprotected = ["_three"]\n'
        report = self.check_leaves(self.leaves(handler=handler, profile=protected))
        self.assertEqual(report, 'OSEG: 37 bytes for 3 objects. They could share 21, but ' + why)

        p = self.leaves(handler=handler, profile=protected, is_tight=True)
        r = self.link_leaves(p)
        self.assertIn('do not fit', r.stderr)
        self.assertIn('\nOSEG takes 37 bytes instead of 21, because ' + why + '\n' + self.CURE, r.stderr)
        self.assertFalse((p.path / 'app.elf').exists())

        protected = '[interrupts]\nprotected = ["_one", "_two", "_three"]\n'
        report = self.check_leaves(self.leaves(handler=handler, profile=protected, is_tight=True, lock='EA = 0'))
        self.assertIn('which 3 objects share', report)

    def test_objects_do_not_share_if_a_function_there_calls_another(self):
        """SDCC does not look into assembly, and sdld puts the variables of both at one place."""
        report = self.check_leaves(self.leaves(body='__asm\n mov _two_PARM_2,#1\n mov dpl,#7\n lcall _two\n __endasm;'))
        self.assertRegex(report, r'^OSEG: 37 bytes for 3 objects. They could share 21, but '
                                 r'_two writes to variables of two.rel, over those of one.rel that _one still needs$')

    def test_objects_do_not_share_if_the_calls_are_not_known(self):
        body = 'if (a == 200) one(1, 2);'
        warning = 'warning: nothing checks if the program calls functions of C that another context runs too, as the ' \
                  'linker cannot follow it: a function calls itself: _one -> _one\n'
        report = self.check_leaves(self.leaves(body=body, profile='[stack]\nsize = 32\n'), warning)
        self.assertRegex(report, r'^OSEG: \d+ bytes for 2 objects. They could share 21, but it is not known what the program calls$')

    def test_what_cannot_be_linked_is_an_error(self):
        main = 'extern void part(void); void main(void) { part(); while (1); }\n'
        for part, profile, message in [
                ('__pdata unsigned char x; void part(void) { x++; }', '',
                 r'part\.rel:\d+: the area PSEG \(1 bytes\) is not supported'),
                ('__xdata __at(1) char x = 1; __xdata char y; void part(void) { y = x; }', '',
                 r'part\.rel has a variable at 0x0001 to 0x0001 in XDATA.* Leave a hole for it in the ranges of \[xdata\]'),
                ('__code __at(0x20) const char x = 1; void part(void) { P1 = x; }', '[code]\nranges = [[0, 0x1fff]]',
                 r'CODE at a fixed address\. Leave a hole for it in the ranges of \[code\]'),
                ('void part(void) __using(1) {}', '[iram]\nranges = [[0x10, 0xff]]', r'part\.rel uses register bank 1'),
                ('__bit x; void part(void) { x = 1; }', '[startup]\nclear = false', 'a bit variable needs to be cleared'),
                ('__data char x = 1; void part(void) { x++; }', '[startup]\ncopy = false', 'has an initial value')]:
            with self.subTest(message):
                p = self.project({'main.c': main, 'part.c': '#include <8052.h>\n' + part}, {'mcs51.toml': profile})
                self.assertRegex(self.link(p, 'main.rel', 'part.rel').stderr, message)
                self.assertFalse((p.path / 'app.elf').exists())

        p = self.project({'main.c': main, 'part.c': 'void part(void) {}'})
        self.compile(p, 'part.c', '--model-large')
        self.assertRegex(self.link(p, 'main.rel', 'part.rel').stderr, 'part.o: the memory model large of SDCC, '
                         'but .*main.o has the memory model small of SDCC')
        lines = (p.path / 'part.rel').read_text().splitlines()
        p.write({'part.rel': '\n'.join(lines[:-1])})
        self.assertIn(f'error: part.rel:{len(lines) - 1}: the file is not complete', self.link(p, 'main.rel', 'part.rel').stderr)


class InternalRam(unittest.TestCase):
    """`ram = "idata"`: a chip without XDATA."""
    SMALL = 'ram = "idata"\n[iram]\nsize = 128\n'

    def project(self, profile, source):
        return Project(self, {'src/main.rs': source, 'build.rs': PROFILE_HERE, 'mcs51.toml': profile})

    def run_program(self, *args, profile=SMALL):
        """What a `program` passed to `out`, and the folder with the image."""
        folder = self.project(profile, program(*args)).build()
        return emulate(folder / 'app.hex', '_OUT', emulate(folder / 'app.hex', '_COUNT', 1)[0]), folder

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

    def test_aligned_variables(self):
        self.assertEqual(self.run_program(*ALIGNED, profile='ram = "idata"\n[stack]\nsize = 60\n')[0], ALIGNED_RESULT)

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
        at = [a for name, a in symbols(folder / 'app.hex').items() if re.fullmatch('_[BD][0-2]', name)]
        self.assertTrue(min(at) == 0x10 and max(at) >= 0x48, at)

    def test_all_of_256_bytes(self):
        """The variables and the stack go on above 0x7f."""
        found, folder = self.run_program(
            'unsafe { (&raw mut A).cast::<u8>().add(99).write_volatile(7); out((&raw const A).read_volatile()[99]); }',
            '#[unsafe(no_mangle)] static mut A: [u8; 100] = [3; 100];', profile='ram = "idata"')
        self.assertEqual(found, b'\7')
        self.assertRegex((folder / 'app.size').read_text(), 'stack: [0-9]+ bytes, 0x[bcd][0-9a-f] to 0xff')

    def test_functions_of_the_c_library(self):
        """They follow a reference of the program and one into program memory. LLVM turns the loop into `strlen`."""
        found, _ = self.run_program('''
            let text = core::hint::black_box(*b"abc\\0");
            let mut to = [0u8; 8];
            unsafe {
                strcpy(to.as_mut_ptr(), text.as_ptr());
                strcat(to.as_mut_ptr(), b"de\\0".as_ptr());
                out(length(to.as_ptr()));
            }
            for x in to { out(x); }''', '''
            #[allow(invalid_runtime_symbol_definitions)]
            unsafe extern "Rust" {
                fn strcpy(to: *mut u8, from: *const u8) -> *mut u8;
                fn strcat(to: *mut u8, from: *const u8) -> *mut u8;
            }
            #[inline(never)] unsafe fn length(text: *const u8) -> u8 {
                let mut end = text;
                unsafe {
                    while *end != 0 { end = end.add(1); }
                    end.offset_from(text) as u8
                }
            }''')
        self.assertEqual(found, b'\5abcde\0\0\0')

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
            unsafe extern "Rust" {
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
        for size, message in [(60, 'in the internal RAM of the profile. The largest, in bytes: _BUFFER 60, _OUT 32, _COUNT 1'), (129, 'an object in internal RAM can have')]:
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
        self.assertIn('in the XDATA of the profile. The largest, in bytes: _FRAME 4', self.project(self.SMALL, source).rejected())
        folder = self.project(self.SMALL + '[xdata]\nranges = [[0x100, 0x1ff]]', source).build()
        self.assertEqual(simulate(folder / 'app.hex', 0x100, 4), b'\1\1\1\1')

    def test_xdata_that_the_chip_does_not_have(self):
        p = self.project('ram = "idata"', program('out(0); unsafe { __mcs51_xdata_write(0x1234, 1) }',
                                                  'unsafe extern "Rust" { fn __mcs51_xdata_write(a: u16, v: u8); }'))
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
            unsafe extern "Rust" { #[link_name = "__mcs51_sfr_write"] fn sfr(const_address: u8, value: u8); }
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
                    self.assertEqual(read(folder / 'app.hex', '_OUT', len(want)), want)
                    self.assertIn(f'virtual registers {count},', (folder / 'app.size').read_text())

    def test_the_fewest_leave_the_most(self):
        """16 bytes more for a variable than with the default."""
        items = '#[unsafe(no_mangle)] static mut BUFFER: [u8; 66] = [0; 66];'
        body = 'unsafe { (&raw mut BUFFER).cast::<u8>().write_volatile(1) }; out(1);'
        profile = 'ram = "idata"\n[iram]\nsize = 128\nregisters = { first = 0x08, count = 8 }\n[stack]\nsize = 12'
        self.project(profile, body, items).build()
        self.assertIn('_BUFFER 66', self.project(profile.replace('count = 8', 'count = 24'), body, items).rejected())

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


class Versions(unittest.TestCase):
    """docs/versions.md"""
    PACKAGES = ['mcs51', 'mcs51/macros', 'mcs51-ld', 'mcs51-emu']

    @staticmethod
    def version(package):
        return re.search('^version = "(.*)"$', (REPO / package / 'Cargo.toml').read_text(), re.M)[1]

    def test_one_number_for_all_packages(self):
        versions = {package: self.version(package) for package in self.PACKAGES}
        self.assertEqual(len(set(versions.values())), 1, versions)
        changes = (REPO / 'CHANGELOG.md').read_text() if (REPO / 'CHANGELOG.md').exists() else ''
        self.assertEqual(re.findall('^## ([0-9.]+)', changes, re.M)[:1], [self.version('mcs51')])

    def test_the_programs_say_it(self):
        tools = pathlib.Path(Project.toolchain)
        for program in [tools / 'bin/mcs51-emu', *tools.glob('lib/rustlib/*/bin/mcs51-ld')]:
            with self.subTest(program.name):
                r = subprocess.run([program, '--version'], text=True, capture_output=True)
                self.assertEqual((r.returncode, r.stdout), (0, f'{program.name} {self.version(program.name)}\n'), r.stderr)

    def test_the_toolchain_names_its_parts(self):
        file = pathlib.Path(Project.toolchain, 'lib/rustlib', TARGET, 'version')
        self.assertTrue(file.exists(), file)
        rustc = subprocess.run([f'{Project.toolchain}/bin/rustc', '-V'], text=True, capture_output=True).stdout
        llvm = re.search('^LLVM_TAG=(.*)$', (REPO / 'llvm/pin.sh').read_text(), re.M)[1]
        patches = len(list((REPO / 'llvm/patches').glob('*.patch')))
        ours, theirs, backend = file.read_text().splitlines()
        self.assertRegex(ours, rf'^rust-mcs51 {re.escape(self.version("mcs51-ld"))} \([0-9a-f]+(-dirty)?\)$')
        self.assertEqual(theirs, rustc.strip())
        self.assertEqual(backend, f'llvm {llvm} with {patches} patches')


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
            path = emulate(image, '_OUT', 128, 'xdata').rstrip(b'\0').decode()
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
