// RUN: => 22 34 4f 8d 24 ce fe c3 49 76 81 a9 c2 e2 22 34 4f 8d 24 ce fe c3 49 76 81 a9 c2 e2
// Program(2576, 7) of fuzz/gen_mixed.py
#![no_std]
#![no_main]
#![allow(dead_code, static_mut_refs)]
use io::put;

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

// call 0
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_0(a0: *const u8, a1: u64, a2: u8, a3: Function) -> u8 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { 0xf5u8 as u8 } }
unsafe extern "C" { fn c_0(a0: *const u8, a1: u64, a2: u8, a3: Function) -> u8; fn call_0_from_c(); }
fn call_0() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_0((&raw const RAM[1]), unknown(0x4246c8d5e3a597beu64 as u64), 0x7au8 as u8, next).record(); kept.record();
    call_0_from_c(); rust_0((&raw const RAM[1]), unknown(0x4246c8d5e3a597beu64 as u64), 0x7au8 as u8, next).record();
} check() }

// call 1
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_1(a0: i64, a1: i32, a2: u64, a3: u32) -> Function { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { next } }
unsafe extern "C" { fn c_1(a0: i64, a1: i32, a2: u64, a3: u32) -> Function; fn call_1_from_c(); }
fn call_1() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_1(unknown(0xeea260a011116c23u64 as i64), 0x45a4f02du32 as i32, 0xa280c0402198e917u64 as u64, 0x8199c958u32 as u32).record(); kept.record();
    call_1_from_c(); rust_1(unknown(0xeea260a011116c23u64 as i64), 0x45a4f02du32 as i32, 0xa280c0402198e917u64 as u64, 0x8199c958u32 as u32).record();
} check() }

// call 2
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_2(a0: i8, a1: *const u8, a2: i16) -> i32 { a0.record(); a1.record(); a2.record(); unsafe { unknown(0xa6902853u32 as i32) } }
unsafe extern "C" { fn c_2(a0: i8, a1: *const u8, a2: i16) -> i32; fn call_2_from_c(); }
fn call_2() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_2(unknown(0x1bu8 as i8), (&raw const RAM[1]), 0xcbbu16 as i16).record(); kept.record();
    call_2_from_c(); rust_2(unknown(0x1bu8 as i8), (&raw const RAM[1]), 0xcbbu16 as i16).record();
} check() }

// call 3
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_3(a0: f32, a1: f32) { a0.record(); a1.record(); unsafe {  } }
unsafe extern "C" { fn c_3(a0: f32, a1: f32); fn call_3_from_c(); fn pointer_3() -> extern "C" fn(f32, f32); fn call_pointer_3(f: extern "C" fn(f32, f32)); }
fn call_3() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_3(1048576.0f32, 1.5f32).record(); kept.record();
    call_3_from_c(); rust_3(1048576.0f32, 1.5f32).record();
    pointer_3()(1048576.0f32, 1.5f32).record(); call_pointer_3(rust_3);
} check() }

// call 4
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_4(a0: bool, a1: i64) -> f32 { a0.record(); a1.record(); unsafe { unknown(-2.25f32) } }
unsafe extern "C" { fn c_4(a0: bool, a1: i64) -> f32; fn call_4_from_c(); fn pointer_4() -> extern "C" fn(bool, i64) -> f32; fn call_pointer_4(f: extern "C" fn(bool, i64) -> f32); }
fn call_4() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_4(false, 0xd1a5d1fce8b4297du64 as i64).record(); kept.record();
    call_4_from_c(); rust_4(false, 0xd1a5d1fce8b4297du64 as i64).record();
    pointer_4()(false, 0xd1a5d1fce8b4297du64 as i64).record(); call_pointer_4(rust_4);
} check() }

// call 5
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_5(a0: Far, a1: Far, a2: i16, a3: Fixed) -> u32 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { 0x120d35c0u32 as u32 } }
unsafe extern "C" { fn c_5(a0: Far, a1: Far, a2: i16, a3: Fixed) -> u32; fn call_5_from_c(); fn pointer_5() -> extern "C" fn(Far, Far, i16, Fixed) -> u32; fn call_pointer_5(f: extern "C" fn(Far, Far, i16, Fixed) -> u32); }
fn call_5() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_5(far(1), far(1), 0x11c8u16 as i16, fixed(1)).record(); kept.record();
    call_5_from_c(); rust_5(far(1), far(1), 0x11c8u16 as i16, fixed(1)).record();
    pointer_5()(far(1), far(1), 0x11c8u16 as i16, fixed(1)).record(); call_pointer_5(rust_5);
} check() }

// call 6
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_6(a0: i16) -> i64 { a0.record(); unsafe { unknown(0xa2d8dc63eccd4e26u64 as i64) } }
unsafe extern "C" { fn c_6(a0: i16) -> i64; fn call_6_from_c(); fn pointer_6() -> extern "C" fn(i16) -> i64; fn call_pointer_6(f: extern "C" fn(i16) -> i64); }
fn call_6() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_6(0xc647u16 as i16).record(); kept.record();
    call_6_from_c(); rust_6(0xc647u16 as i16).record();
    pointer_6()(0xc647u16 as i16).record(); call_pointer_6(rust_6);
} check() }

// calls
#[unsafe(no_mangle)] extern "C" fn run_tests() {
    call_0(); // 22 34
    call_1(); // 4f 8d
    call_2(); // 24 ce
    call_3(); // fe c3
    call_4(); // 49 76
    call_5(); // 81 a9
    call_6(); // c2 e2
}

/* SDCC --model-large --stack-auto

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

// call 0
extern unsigned char rust_0(const char * a0, unsigned long long a1, unsigned char a2, function a3);
void call_0_from_c(void) { unsigned char r = rust_0(ram + 1, (unsigned long long)0xce7eb621a71ad1d3ull, (unsigned char)0x28ull, before); put(&r, sizeof r); }
unsigned char c_0(const char * a0, unsigned long long a1, unsigned char a2, function a3) { record(a0 ? *a0 : '0'); put(&a1, sizeof a1); put(&a2, sizeof a2); record(a3(9)); return (unsigned char)0x50ull; }

// call 1
extern function rust_1(long long a0, long a1, unsigned long long a2, unsigned long a3);
void call_1_from_c(void) { function r = rust_1((long long)0xed927edeb2120f96ull, (long)0xef44fd34ull, (unsigned long long)0xd59f74e1ab7e5683ull, (unsigned long)0x32f537e4ull); record(r(9)); }
function c_1(long long a0, long a1, unsigned long long a2, unsigned long a3) { put(&a0, sizeof a0); put(&a1, sizeof a1); put(&a2, sizeof a2); put(&a3, sizeof a3); return before; }

// call 2
extern long rust_2(signed char a0, const char * a1, int a2);
void call_2_from_c(void) { long r = rust_2((signed char)0x46ull, ram, (int)0x1266ull); put(&r, sizeof r); }
long c_2(signed char a0, const char * a1, int a2) { put(&a0, sizeof a0); record(a1 ? *a1 : '0'); put(&a2, sizeof a2); return (long)0x6ab520c4ull; }

// call 3
extern void rust_3(float a0, float a1) __reentrant;
void call_3_from_c(void) { rust_3(-2.25f, 1.5f); }
void c_3(float a0, float a1) __reentrant { put(&a0, sizeof a0); put(&a1, sizeof a1); return ; }
typedef void (*type_3)(float a0, float a1) __reentrant;
type_3 pointer_3(void) { return c_3; }
void call_pointer_3(type_3 f) { f(-2.25f, 1.5f); }

// call 4
extern float rust_4(_Bool a0, long long a1) __reentrant;
void call_4_from_c(void) { float r = rust_4(1, (long long)0xe5cb9b6ddc0ae088ull); put(&r, sizeof r); }
float c_4(_Bool a0, long long a1) __reentrant { put(&a0, sizeof a0); put(&a1, sizeof a1); return 1048576.0f; }
typedef float (*type_4)(_Bool a0, long long a1) __reentrant;
type_4 pointer_4(void) { return c_4; }
void call_pointer_4(type_4 f) { float r = f(1, (long long)0xe5cb9b6ddc0ae088ull); put(&r, sizeof r); }

// call 5
extern unsigned long rust_5(__xdata char * a0, __xdata char * a1, int a2, __code const char * a3) __reentrant;
void call_5_from_c(void) { unsigned long r = rust_5((in_far + 1), (in_far + 0), (int)0xe630ull, (in_fixed + 1)); put(&r, sizeof r); }
unsigned long c_5(__xdata char * a0, __xdata char * a1, int a2, __code const char * a3) __reentrant { record_far(a0); record_far(a1); put(&a2, sizeof a2); record_fixed(a3); return (unsigned long)0x6009ce94ull; }
typedef unsigned long (*type_5)(__xdata char * a0, __xdata char * a1, int a2, __code const char * a3) __reentrant;
type_5 pointer_5(void) { return c_5; }
void call_pointer_5(type_5 f) { unsigned long r = f((in_far + 1), (in_far + 0), (int)0xe630ull, (in_fixed + 1)); put(&r, sizeof r); }

// call 6
extern long long rust_6(int a0);
void call_6_from_c(void) { long long r = rust_6((int)0x808dull); put(&r, sizeof r); }
long long c_6(int a0) { put(&a0, sizeof a0); return (long long)0x6b71db17b105d531ull; }
typedef long long (*type_6)(int a0);
type_6 pointer_6(void) { return c_6; }
void call_pointer_6(type_6 f) { long long r = f((int)0x808dull); put(&r, sizeof r); }
*/
