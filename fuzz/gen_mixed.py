"""Random programs in Rust and in C that call each other: functions with random signatures, called directly in both
directions and through pointers, in the calling convention of SDCC.

Each side puts the arguments and the results that it gets into a checksum, and the generator knows what they are. The C
part needs a macro RAM: the memory of a plain reference in Rust, `__xdata` or `__idata`.
"""
import random, re, struct

KINDS = {'u8': 'unsigned char', 'i8': 'signed char', 'u16': 'unsigned int', 'i16': 'int', 'u32': 'unsigned long', 'i32': 'long',
         'u64': 'unsigned long long', 'i64': 'long long', 'f32': 'float', 'bool': '_Bool', '*const u8': 'const char *',
         'Function': 'function', 'Far': '__xdata char *', 'Near': '__idata char *', 'Fixed': '__code const char *'}
# The bytes of those that are not a number, in a variable of C.
SIZES = {None: 0, 'bool': 1, '*const u8': 3, 'Function': 2, 'Far': 2, 'Near': 1, 'Fixed': 2}
# Of variables that fit below 0x80 in internal RAM, where the small model has the parameters and the locals.
ROOM = 80
# How C and Rust record a value that is not a number: what the pointer leads to.
FOLLOWED = {'*const u8': "record({0} ? *{0} : '0');", 'Function': 'record({0}(9));', 'Far': 'record_far({0});',
            'Near': 'record_near({0});', 'Fixed': 'record_fixed({0});'}

RUST = '''
type Function = extern "C" fn(u8) -> u8;
#[repr(transparent)] #[derive(Clone, Copy)] struct Far(u16);
#[repr(transparent)] #[derive(Clone, Copy)] struct Near(u8);
#[repr(transparent)] #[derive(Clone, Copy)] struct Fixed(u16);
extern "C" fn next(x: u8) -> u8 { x + 1 }
static mut RAM: [u8; 2] = *b"ab";
static mut KEPT: u32 = 0x89abcdef;
unsafe extern "C" {
    fn record(byte: u8);
    fn record_far(p: Far);
    fn record_near(p: Near);
    fn record_fixed(p: Fixed);
    fn far(i: u8) -> Far;
    fn near(i: u8) -> Near;
    fn fixed(i: u8) -> Fixed;
    fn take_sum() -> u16;
}
trait Record { fn record(self); }
impl Record for () { fn record(self) {} }
impl Record for bool { fn record(self) { u8::from(self).record() } }
impl Record for Function { fn record(self) { self(9).record() } }
impl Record for Far { fn record(self) { unsafe { record_far(self) } } }
impl Record for Near { fn record(self) { unsafe { record_near(self) } } }
impl Record for Fixed { fn record(self) { unsafe { record_fixed(self) } } }
impl Record for *const u8 {
    fn record(self) { if self.is_null() { b'0' } else { unsafe { self.read_volatile() } }.record() }
}
macro_rules! numbers { ($($t:ty)*) => { $(impl Record for $t {
    fn record(self) { for byte in self.to_le_bytes() { unsafe { record(byte) } } }
})* } }
numbers!(u8 i8 u16 i16 u32 i32 u64 i64 f32);
/// The compiler does not know the value.
#[inline(always)] fn unknown<T: Copy>(x: T) -> T { unsafe { (&raw const x).read_volatile() } }
/// Writes the checksum of what was recorded since the last time.
fn check() { for byte in unsafe { take_sum() }.to_le_bytes() { put(byte) } }
'''

C = '''
typedef unsigned char (*function)(unsigned char);
unsigned char before(unsigned char x) { return x - 1; }
RAM char ram[2] = {'A', 'B'};
__xdata char in_far[2] = {'c', 'd'};
__idata char in_near[2] = {'e', 'f'};
__code const char in_fixed[2] = {'g', 'h'};
__xdata char *far(unsigned char i) { return in_far + i; }
__idata char *near(unsigned char i) { return in_near + i; }
__code const char *fixed(unsigned char i) { return in_fixed + i; }
__xdata unsigned int sum;
unsigned int take_sum(void) { unsigned int s = sum; sum = 0; return s; }
void record(unsigned char byte) { sum = (sum << 3 | sum >> 13) + byte; }
void record_far(__xdata char *p) { record(*p); }
void record_near(__idata char *p) { record(*p); }
void record_fixed(__code const char *p) { record(*p); }
static void put(const void *p, unsigned char n) { const unsigned char *b = p; while (n--) record(*b++); }
'''


def checksum(data):
    total = 0
    for byte in data:
        total = ((total << 3 | total >> 13) + byte) & 0xffff
    return total.to_bytes(2, 'little')


def size(kind):
    return SIZES[kind] if kind in SIZES else int(kind[1:]) // 8


class Program:
    """`rust` has the functions `call_0` and so on, `c` the other side of them. `expected` is what each one gives to `put`."""

    def __init__(self, seed, count=None):
        self.random = random.Random(seed)
        self.model = self.random.choice(['small', 'large']) + self.random.choice(['', '-stack-auto'])
        self.rust, self.c, self.expected = RUST, C, []
        room = ROOM
        for number in range(count or self.random.randrange(4, 25)):
            result, *kinds = self.random.choices([None, *KINDS], k=1) + self.random.choices([*KINDS], k=self.random.randrange(5))
            is_reentrant = self.random.random() < 0.5
            if self.model == 'small':
                # The results in the functions that call from C. The parameters of the function in C, and those of the one
                # in Rust, where the first is in no variable.
                sizes = [size(kind) for kind in kinds]
                room -= 2 * size(result) + (0 if is_reentrant else sum(sizes) + sum(sizes[1:]))
                if room < 0:
                    break
            self.add(number, result, kinds, is_reentrant)

    @property
    def options(self):
        """Of sdcc."""
        model, _, stack_auto = self.model.partition('-')
        return f'--model-{model}' + (' --stack-auto' if stack_auto else '')

    def value(self, kind, language):
        """An expression of the language, and what the other one records for its value."""
        is_rust = language == 'rust'
        if kind is None:
            return '', b''
        if kind == 'Function':
            return ('next', b'\x0a') if is_rust else ('before', b'\x08')
        if kind == '*const u8':
            return self.random.choice([
                ('core::ptr::null()', b'0'), ('(&raw const RAM).cast()', b'a'), ('(&raw const RAM[1])', b'b'),
                ('c"xyz".as_ptr().cast()', b'x')] if is_rust else [('0', b'0'), ('ram', b'A'), ('ram + 1', b'B')])
        if kind in ('Far', 'Near', 'Fixed'):
            name, i = kind.lower(), self.random.randrange(2)
            byte = {'far': b'cd', 'near': b'ef', 'fixed': b'gh'}[name][i:i + 1]
            return f'{name}({i})' if is_rust else f'(in_{name} + {i})', byte
        if kind == 'bool':
            value = self.random.random() < 0.5
            value, data = str(value).lower() if is_rust else str(int(value)), bytes([value])
        elif kind == 'f32':
            value = self.random.choice([0.0, 1.5, -2.25, 1048576.0])
            value, data = f'{value}f32' if is_rust else f'{value}f', struct.pack('<f', value)
        else:
            data = self.random.randbytes(int(kind[1:]) // 8)
            value = hex(int.from_bytes(data, 'little'))
            value = f'{value}u{kind[1:]} as {kind}' if is_rust else f'({KINDS[kind]}){value}ull'
        return f'unknown({value})' if is_rust and self.random.random() < 0.5 else value, data

    def add(self, number, result, kinds, is_reentrant):
        parameters = [(kind, f'a{i}') for i, kind in enumerate(kinds)]
        in_rust = '(' + ', '.join(f'{name}: {kind}' for kind, name in parameters) + ')'
        in_c = '(' + (', '.join(f'{KINDS[kind]} {name}' for kind, name in parameters) or 'void') + ')'
        in_rust += f' -> {result}' if result else ''
        in_c += ' __reentrant' if is_reentrant else ''
        in_c_returns = KINDS.get(result, 'void')

        def record(kind, name):
            return FOLLOWED[kind].format(name) if kind in FOLLOWED else f'put(&{name}, sizeof {name});'

        def values(language):
            each = [self.value(kind, language) for kind in kinds]
            return ', '.join(value for value, _ in each), b''.join(recorded for _, recorded in each)

        def call_from_c(function):
            call = f'{function}({c_arguments});'
            return f'{in_c_returns} r = {call} {record(result, "r")}' if result else call

        rust_arguments, from_rust = values('rust')
        c_arguments, from_c = values('c')
        rust_result, by_rust = self.value(result, 'rust')
        c_result, by_c = self.value(result, 'c')
        # A value that lives across a call shows what the other side may change.
        lines = [f'let kept = (&raw const KEPT).read_volatile(); c_{number}({rust_arguments}).record(); kept.record();',
                 f'call_{number}_from_c(); rust_{number}({rust_arguments}).record();']
        recorded = from_rust + by_c + b'\xef\xcd\xab\x89' + from_c + by_rust + from_rust + by_rust
        declared = [f'fn c_{number}{in_rust};', f'fn call_{number}_from_c();']
        self.c += f'''
// call {number}
extern {in_c_returns} rust_{number}{in_c};
void call_{number}_from_c(void) {{ {call_from_c(f'rust_{number}')} }}
{in_c_returns} c_{number}{in_c} {{ {' '.join(record(*parameter) for parameter in parameters)} return {c_result}; }}
'''
        # SDCC takes one argument at most for a pointer to another function.
        if is_reentrant or len(kinds) < 2:
            pointer = f'extern "C" fn({", ".join(kinds)})' + (f' -> {result}' if result else '')
            declared += [f'fn pointer_{number}() -> {pointer};', f'fn call_pointer_{number}(f: {pointer});']
            self.c += f'''typedef {in_c_returns} (*type_{number}){in_c};
type_{number} pointer_{number}(void) {{ return c_{number}; }}
void call_pointer_{number}(type_{number} f) {{ {call_from_c('f')} }}
'''
            lines.append(f'pointer_{number}()({rust_arguments}).record(); call_pointer_{number}(rust_{number});')
            recorded += from_rust + by_c + from_c + by_rust
        self.rust += f'''
// call {number}
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_{number}{in_rust} {{ {' '.join(f'{name}.record();' for _, name in parameters)} unsafe {{ {rust_result} }} }}
unsafe extern "C" {{ {' '.join(declared)} }}
fn call_{number}() {{ unsafe {{
    {(chr(10) + '    ').join(lines)}
}} check() }}
'''
        self.expected.append(checksum(recorded))

    def source(self):
        """A program for the corpus, see run.py. A line with a call says what that one writes."""
        calls = ''.join(f'    call_{n}(); // {data.hex(" ")}\n' for n, data in enumerate(self.expected))
        return (f'#![no_std]\n#![no_main]\n#![allow(dead_code, static_mut_refs)]\nuse io::put;\n{self.rust}\n'
                f'// calls\n#[unsafe(no_mangle)] extern "C" fn run_tests() {{\n{calls}}}\n\n/* SDCC {self.options}\n{self.c}*/\n')


def expected(text):
    """What the program of a source writes: it is called twice."""
    return 2 * bytes.fromhex(''.join(re.findall(r'(?m)^    call_\d+\(\); // (.*)$', text)))


def without(text, numbers):
    """The source without these calls and their functions."""
    for number in numbers:
        text = re.sub(rf'(?ms)^// call {number}\n.*?(?=^// call|^\*/)', '', text)
        text = re.sub(rf'(?m)^    call_{number}\(\);.*\n', '', text)
    return text


def calls(text):
    return [int(n) for n in re.findall(r'(?m)^    call_(\d+)\(\);', text)]
