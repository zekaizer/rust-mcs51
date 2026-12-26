// RUN: => ef ba 3d 2a 6c 88 fa 9b a6 b1 81 7f b6 6f ef ba 3d 2a 6c 88 fa 9b a6 b1 81 7f b6 6f
// Program(1835, 7) of fuzz/gen_mixed.py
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
extern "C" fn rust_0(a0: bool, a1: i32, a2: i16, a3: Near) -> Near { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { near(1) } }
unsafe extern "C" { fn c_0(a0: bool, a1: i32, a2: i16, a3: Near) -> Near; fn call_0_from_c(); }
fn call_0() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_0(false, unknown(0x36f4e8f9u32 as i32), 0x4262u16 as i16, near(1)).record(); kept.record();
    call_0_from_c(); rust_0(false, unknown(0x36f4e8f9u32 as i32), 0x4262u16 as i16, near(1)).record();
} check() }

// call 1
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_1(a0: i16, a1: u64, a2: Far) -> Fixed { a0.record(); a1.record(); a2.record(); unsafe { fixed(0) } }
unsafe extern "C" { fn c_1(a0: i16, a1: u64, a2: Far) -> Fixed; fn call_1_from_c(); }
fn call_1() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_1(0x1e7cu16 as i16, unknown(0xc2acb6268c465348u64 as u64), far(0)).record(); kept.record();
    call_1_from_c(); rust_1(0x1e7cu16 as i16, unknown(0xc2acb6268c465348u64 as u64), far(0)).record();
} check() }

// call 2
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_2(a0: *const u8, a1: f32, a2: Function, a3: bool) -> u16 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { 0xd2a4u16 as u16 } }
unsafe extern "C" { fn c_2(a0: *const u8, a1: f32, a2: Function, a3: bool) -> u16; fn call_2_from_c(); }
fn call_2() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_2((&raw const RAM[1]), unknown(1048576.0f32), next, false).record(); kept.record();
    call_2_from_c(); rust_2((&raw const RAM[1]), unknown(1048576.0f32), next, false).record();
} check() }

// call 3
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_3(a0: u32, a1: f32, a2: *const u8) -> f32 { a0.record(); a1.record(); a2.record(); unsafe { 0.0f32 } }
unsafe extern "C" { fn c_3(a0: u32, a1: f32, a2: *const u8) -> f32; fn call_3_from_c(); fn pointer_3() -> extern "C" fn(u32, f32, *const u8) -> f32; fn call_pointer_3(f: extern "C" fn(u32, f32, *const u8) -> f32); }
fn call_3() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_3(unknown(0xf0276f7au32 as u32), unknown(1.5f32), c"xyz".as_ptr().cast()).record(); kept.record();
    call_3_from_c(); rust_3(unknown(0xf0276f7au32 as u32), unknown(1.5f32), c"xyz".as_ptr().cast()).record();
    pointer_3()(unknown(0xf0276f7au32 as u32), unknown(1.5f32), c"xyz".as_ptr().cast()).record(); call_pointer_3(rust_3);
} check() }

// call 4
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_4(a0: i32, a1: i8, a2: u8, a3: i64) -> i32 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { 0x41c66b4au32 as i32 } }
unsafe extern "C" { fn c_4(a0: i32, a1: i8, a2: u8, a3: i64) -> i32; fn call_4_from_c(); fn pointer_4() -> extern "C" fn(i32, i8, u8, i64) -> i32; fn call_pointer_4(f: extern "C" fn(i32, i8, u8, i64) -> i32); }
fn call_4() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_4(unknown(0xf7d42409u32 as i32), unknown(0x89u8 as i8), unknown(0x4eu8 as u8), unknown(0x70c1c5e8d5d64ae2u64 as i64)).record(); kept.record();
    call_4_from_c(); rust_4(unknown(0xf7d42409u32 as i32), unknown(0x89u8 as i8), unknown(0x4eu8 as u8), unknown(0x70c1c5e8d5d64ae2u64 as i64)).record();
    pointer_4()(unknown(0xf7d42409u32 as i32), unknown(0x89u8 as i8), unknown(0x4eu8 as u8), unknown(0x70c1c5e8d5d64ae2u64 as i64)).record(); call_pointer_4(rust_4);
} check() }

// call 5
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_5() -> Near {  unsafe { near(1) } }
unsafe extern "C" { fn c_5() -> Near; fn call_5_from_c(); fn pointer_5() -> extern "C" fn() -> Near; fn call_pointer_5(f: extern "C" fn() -> Near); }
fn call_5() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_5().record(); kept.record();
    call_5_from_c(); rust_5().record();
    pointer_5()().record(); call_pointer_5(rust_5);
} check() }

// call 6
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_6(a0: i8, a1: Near, a2: Far, a3: u32) -> i64 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { 0x8b61227a127d2271u64 as i64 } }
unsafe extern "C" { fn c_6(a0: i8, a1: Near, a2: Far, a3: u32) -> i64; fn call_6_from_c(); }
fn call_6() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_6(0x7eu8 as i8, near(0), far(1), unknown(0xf8be87cfu32 as u32)).record(); kept.record();
    call_6_from_c(); rust_6(0x7eu8 as i8, near(0), far(1), unknown(0xf8be87cfu32 as u32)).record();
} check() }

// calls
#[unsafe(no_mangle)] extern "C" fn run_tests() {
    call_0(); // ef ba
    call_1(); // 3d 2a
    call_2(); // 6c 88
    call_3(); // fa 9b
    call_4(); // a6 b1
    call_5(); // 81 7f
    call_6(); // b6 6f
}

/* SDCC --model-small --stack-auto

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
extern __idata char * rust_0(_Bool a0, long a1, int a2, __idata char * a3);
void call_0_from_c(void) { __idata char * r = rust_0(0, (long)0x5238ad25ull, (int)0xc6eaull, (in_near + 0)); record_near(r); }
__idata char * c_0(_Bool a0, long a1, int a2, __idata char * a3) { put(&a0, sizeof a0); put(&a1, sizeof a1); put(&a2, sizeof a2); record_near(a3); return (in_near + 1); }

// call 1
extern __code const char * rust_1(int a0, unsigned long long a1, __xdata char * a2);
void call_1_from_c(void) { __code const char * r = rust_1((int)0x8685ull, (unsigned long long)0x1ad012d48490edffull, (in_far + 0)); record_fixed(r); }
__code const char * c_1(int a0, unsigned long long a1, __xdata char * a2) { put(&a0, sizeof a0); put(&a1, sizeof a1); record_far(a2); return (in_fixed + 0); }

// call 2
extern unsigned int rust_2(const char * a0, float a1, function a2, _Bool a3);
void call_2_from_c(void) { unsigned int r = rust_2(0, 0.0f, before, 0); put(&r, sizeof r); }
unsigned int c_2(const char * a0, float a1, function a2, _Bool a3) { record(a0 ? *a0 : '0'); put(&a1, sizeof a1); record(a2(9)); put(&a3, sizeof a3); return (unsigned int)0x6b34ull; }

// call 3
extern float rust_3(unsigned long a0, float a1, const char * a2) __reentrant;
void call_3_from_c(void) { float r = rust_3((unsigned long)0x3b9e6ab6ull, 1.5f, ram); put(&r, sizeof r); }
float c_3(unsigned long a0, float a1, const char * a2) __reentrant { put(&a0, sizeof a0); put(&a1, sizeof a1); record(a2 ? *a2 : '0'); return 1.5f; }
typedef float (*type_3)(unsigned long a0, float a1, const char * a2) __reentrant;
type_3 pointer_3(void) { return c_3; }
void call_pointer_3(type_3 f) { float r = f((unsigned long)0x3b9e6ab6ull, 1.5f, ram); put(&r, sizeof r); }

// call 4
extern long rust_4(long a0, signed char a1, unsigned char a2, long long a3) __reentrant;
void call_4_from_c(void) { long r = rust_4((long)0xdb1a43cbull, (signed char)0xe5ull, (unsigned char)0x91ull, (long long)0x30b8d02f2d415fbbull); put(&r, sizeof r); }
long c_4(long a0, signed char a1, unsigned char a2, long long a3) __reentrant { put(&a0, sizeof a0); put(&a1, sizeof a1); put(&a2, sizeof a2); put(&a3, sizeof a3); return (long)0x8ba80a98ull; }
typedef long (*type_4)(long a0, signed char a1, unsigned char a2, long long a3) __reentrant;
type_4 pointer_4(void) { return c_4; }
void call_pointer_4(type_4 f) { long r = f((long)0xdb1a43cbull, (signed char)0xe5ull, (unsigned char)0x91ull, (long long)0x30b8d02f2d415fbbull); put(&r, sizeof r); }

// call 5
extern __idata char * rust_5(void) __reentrant;
void call_5_from_c(void) { __idata char * r = rust_5(); record_near(r); }
__idata char * c_5(void) __reentrant {  return (in_near + 0); }
typedef __idata char * (*type_5)(void) __reentrant;
type_5 pointer_5(void) { return c_5; }
void call_pointer_5(type_5 f) { __idata char * r = f(); record_near(r); }

// call 6
extern long long rust_6(signed char a0, __idata char * a1, __xdata char * a2, unsigned long a3);
void call_6_from_c(void) { long long r = rust_6((signed char)0x79ull, (in_near + 1), (in_far + 0), (unsigned long)0x904b22a6ull); put(&r, sizeof r); }
long long c_6(signed char a0, __idata char * a1, __xdata char * a2, unsigned long a3) { put(&a0, sizeof a0); record_near(a1); record_far(a2); put(&a3, sizeof a3); return (long long)0x6d6405e9ec6d80eull; }
*/
