// RUN: => af 25 cb 67 f2 f8 95 21 d7 12 02 38 72 42 af 25 cb 67 f2 f8 95 21 d7 12 02 38 72 42
// Program(108, 7) of fuzz/gen_mixed.py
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
extern "C" fn rust_0(a0: *const u8, a1: i32, a2: Fixed) -> Near { a0.record(); a1.record(); a2.record(); unsafe { near(0) } }
unsafe extern "C" { fn c_0(a0: *const u8, a1: i32, a2: Fixed) -> Near; fn call_0_from_c(); fn pointer_0() -> extern "C" fn(*const u8, i32, Fixed) -> Near; fn call_pointer_0(f: extern "C" fn(*const u8, i32, Fixed) -> Near); }
fn call_0() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_0((&raw const RAM).cast(), 0x33b6f994u32 as i32, fixed(1)).record(); kept.record();
    call_0_from_c(); rust_0((&raw const RAM).cast(), 0x33b6f994u32 as i32, fixed(1)).record();
    pointer_0()((&raw const RAM).cast(), 0x33b6f994u32 as i32, fixed(1)).record(); call_pointer_0(rust_0);
} check() }

// call 1
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_1(a0: bool, a1: Far) -> u8 { a0.record(); a1.record(); unsafe { unknown(0x8u8 as u8) } }
unsafe extern "C" { fn c_1(a0: bool, a1: Far) -> u8; fn call_1_from_c(); fn pointer_1() -> extern "C" fn(bool, Far) -> u8; fn call_pointer_1(f: extern "C" fn(bool, Far) -> u8); }
fn call_1() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_1(false, far(0)).record(); kept.record();
    call_1_from_c(); rust_1(false, far(0)).record();
    pointer_1()(false, far(0)).record(); call_pointer_1(rust_1);
} check() }

// call 2
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_2(a0: i16) -> u32 { a0.record(); unsafe { unknown(0xf8763132u32 as u32) } }
unsafe extern "C" { fn c_2(a0: i16) -> u32; fn call_2_from_c(); fn pointer_2() -> extern "C" fn(i16) -> u32; fn call_pointer_2(f: extern "C" fn(i16) -> u32); }
fn call_2() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_2(unknown(0x7d6cu16 as i16)).record(); kept.record();
    call_2_from_c(); rust_2(unknown(0x7d6cu16 as i16)).record();
    pointer_2()(unknown(0x7d6cu16 as i16)).record(); call_pointer_2(rust_2);
} check() }

// call 3
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_3(a0: i8, a1: u64, a2: Fixed, a3: i16) -> Near { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { near(1) } }
unsafe extern "C" { fn c_3(a0: i8, a1: u64, a2: Fixed, a3: i16) -> Near; fn call_3_from_c(); fn pointer_3() -> extern "C" fn(i8, u64, Fixed, i16) -> Near; fn call_pointer_3(f: extern "C" fn(i8, u64, Fixed, i16) -> Near); }
fn call_3() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_3(unknown(0xa1u8 as i8), 0xc8fe11e5cadbe1dau64 as u64, fixed(0), unknown(0x9900u16 as i16)).record(); kept.record();
    call_3_from_c(); rust_3(unknown(0xa1u8 as i8), 0xc8fe11e5cadbe1dau64 as u64, fixed(0), unknown(0x9900u16 as i16)).record();
    pointer_3()(unknown(0xa1u8 as i8), 0xc8fe11e5cadbe1dau64 as u64, fixed(0), unknown(0x9900u16 as i16)).record(); call_pointer_3(rust_3);
} check() }

// call 4
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_4(a0: u8) -> u8 { a0.record(); unsafe { unknown(0x57u8 as u8) } }
unsafe extern "C" { fn c_4(a0: u8) -> u8; fn call_4_from_c(); fn pointer_4() -> extern "C" fn(u8) -> u8; fn call_pointer_4(f: extern "C" fn(u8) -> u8); }
fn call_4() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_4(0x2eu8 as u8).record(); kept.record();
    call_4_from_c(); rust_4(0x2eu8 as u8).record();
    pointer_4()(0x2eu8 as u8).record(); call_pointer_4(rust_4);
} check() }

// call 5
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_5(a0: u16, a1: Function) -> Function { a0.record(); a1.record(); unsafe { next } }
unsafe extern "C" { fn c_5(a0: u16, a1: Function) -> Function; fn call_5_from_c(); fn pointer_5() -> extern "C" fn(u16, Function) -> Function; fn call_pointer_5(f: extern "C" fn(u16, Function) -> Function); }
fn call_5() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_5(unknown(0x66e5u16 as u16), next).record(); kept.record();
    call_5_from_c(); rust_5(unknown(0x66e5u16 as u16), next).record();
    pointer_5()(unknown(0x66e5u16 as u16), next).record(); call_pointer_5(rust_5);
} check() }

// call 6
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_6(a0: i8, a1: i64, a2: u8) -> *const u8 { a0.record(); a1.record(); a2.record(); unsafe { (&raw const RAM[1]) } }
unsafe extern "C" { fn c_6(a0: i8, a1: i64, a2: u8) -> *const u8; fn call_6_from_c(); fn pointer_6() -> extern "C" fn(i8, i64, u8) -> *const u8; fn call_pointer_6(f: extern "C" fn(i8, i64, u8) -> *const u8); }
fn call_6() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_6(unknown(0x2fu8 as i8), 0xf0e89bae8f4bd076u64 as i64, unknown(0x95u8 as u8)).record(); kept.record();
    call_6_from_c(); rust_6(unknown(0x2fu8 as i8), 0xf0e89bae8f4bd076u64 as i64, unknown(0x95u8 as u8)).record();
    pointer_6()(unknown(0x2fu8 as i8), 0xf0e89bae8f4bd076u64 as i64, unknown(0x95u8 as u8)).record(); call_pointer_6(rust_6);
} check() }

// calls
#[unsafe(no_mangle)] extern "C" fn run_tests() {
    call_0(); // af 25
    call_1(); // cb 67
    call_2(); // f2 f8
    call_3(); // 95 21
    call_4(); // d7 12
    call_5(); // 02 38
    call_6(); // 72 42
}

/* SDCC --model-small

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
extern __idata char * rust_0(const char * a0, long a1, __code const char * a2) __reentrant;
void call_0_from_c(void) { __idata char * r = rust_0(0, (long)0x1ca93864ull, (in_fixed + 0)); record_near(r); }
__idata char * c_0(const char * a0, long a1, __code const char * a2) __reentrant { record(a0 ? *a0 : '0'); put(&a1, sizeof a1); record_fixed(a2); return (in_near + 1); }
typedef __idata char * (*type_0)(const char * a0, long a1, __code const char * a2) __reentrant;
type_0 pointer_0(void) { return c_0; }
void call_pointer_0(type_0 f) { __idata char * r = f(0, (long)0x1ca93864ull, (in_fixed + 0)); record_near(r); }

// call 1
extern unsigned char rust_1(_Bool a0, __xdata char * a1) __reentrant;
void call_1_from_c(void) { unsigned char r = rust_1(0, (in_far + 1)); put(&r, sizeof r); }
unsigned char c_1(_Bool a0, __xdata char * a1) __reentrant { put(&a0, sizeof a0); record_far(a1); return (unsigned char)0xb9ull; }
typedef unsigned char (*type_1)(_Bool a0, __xdata char * a1) __reentrant;
type_1 pointer_1(void) { return c_1; }
void call_pointer_1(type_1 f) { unsigned char r = f(0, (in_far + 1)); put(&r, sizeof r); }

// call 2
extern unsigned long rust_2(int a0);
void call_2_from_c(void) { unsigned long r = rust_2((int)0x5f4ull); put(&r, sizeof r); }
unsigned long c_2(int a0) { put(&a0, sizeof a0); return (unsigned long)0xeaea8419ull; }
typedef unsigned long (*type_2)(int a0);
type_2 pointer_2(void) { return c_2; }
void call_pointer_2(type_2 f) { unsigned long r = f((int)0x5f4ull); put(&r, sizeof r); }

// call 3
extern __idata char * rust_3(signed char a0, unsigned long long a1, __code const char * a2, int a3) __reentrant;
void call_3_from_c(void) { __idata char * r = rust_3((signed char)0x2dull, (unsigned long long)0x3aefbde806eeed6cull, (in_fixed + 1), (int)0xda2bull); record_near(r); }
__idata char * c_3(signed char a0, unsigned long long a1, __code const char * a2, int a3) __reentrant { put(&a0, sizeof a0); put(&a1, sizeof a1); record_fixed(a2); put(&a3, sizeof a3); return (in_near + 0); }
typedef __idata char * (*type_3)(signed char a0, unsigned long long a1, __code const char * a2, int a3) __reentrant;
type_3 pointer_3(void) { return c_3; }
void call_pointer_3(type_3 f) { __idata char * r = f((signed char)0x2dull, (unsigned long long)0x3aefbde806eeed6cull, (in_fixed + 1), (int)0xda2bull); record_near(r); }

// call 4
extern unsigned char rust_4(unsigned char a0);
void call_4_from_c(void) { unsigned char r = rust_4((unsigned char)0x22ull); put(&r, sizeof r); }
unsigned char c_4(unsigned char a0) { put(&a0, sizeof a0); return (unsigned char)0x12ull; }
typedef unsigned char (*type_4)(unsigned char a0);
type_4 pointer_4(void) { return c_4; }
void call_pointer_4(type_4 f) { unsigned char r = f((unsigned char)0x22ull); put(&r, sizeof r); }

// call 5
extern function rust_5(unsigned int a0, function a1) __reentrant;
void call_5_from_c(void) { function r = rust_5((unsigned int)0x469dull, before); record(r(9)); }
function c_5(unsigned int a0, function a1) __reentrant { put(&a0, sizeof a0); record(a1(9)); return before; }
typedef function (*type_5)(unsigned int a0, function a1) __reentrant;
type_5 pointer_5(void) { return c_5; }
void call_pointer_5(type_5 f) { function r = f((unsigned int)0x469dull, before); record(r(9)); }

// call 6
extern const char * rust_6(signed char a0, long long a1, unsigned char a2) __reentrant;
void call_6_from_c(void) { const char * r = rust_6((signed char)0x3cull, (long long)0xcf618a1b07bb7f84ull, (unsigned char)0xebull); record(r ? *r : '0'); }
const char * c_6(signed char a0, long long a1, unsigned char a2) __reentrant { put(&a0, sizeof a0); put(&a1, sizeof a1); put(&a2, sizeof a2); return 0; }
typedef const char * (*type_6)(signed char a0, long long a1, unsigned char a2) __reentrant;
type_6 pointer_6(void) { return c_6; }
void call_pointer_6(type_6 f) { const char * r = f((signed char)0x3cull, (long long)0xcf618a1b07bb7f84ull, (unsigned char)0xebull); record(r ? *r : '0'); }
*/
