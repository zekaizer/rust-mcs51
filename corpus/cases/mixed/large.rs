// RUN: => 85 1a ee 22 45 5e d9 82 30 27 f7 7f 00 3c 85 1a ee 22 45 5e d9 82 30 27 f7 7f 00 3c
// Program(2039, 7) of fuzz/gen_mixed.py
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
extern "C" fn rust_0(a0: Near, a1: u32, a2: u32, a3: Near) -> *const u8 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { core::ptr::null() } }
unsafe extern "C" { fn c_0(a0: Near, a1: u32, a2: u32, a3: Near) -> *const u8; fn call_0_from_c(); }
fn call_0() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_0(near(0), unknown(0xf09828e3u32 as u32), 0xaeb2ea81u32 as u32, near(1)).record(); kept.record();
    call_0_from_c(); rust_0(near(0), unknown(0xf09828e3u32 as u32), 0xaeb2ea81u32 as u32, near(1)).record();
} check() }

// call 1
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_1(a0: u64, a1: i16, a2: i32, a3: Far) -> i32 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { unknown(0x55df5c3fu32 as i32) } }
unsafe extern "C" { fn c_1(a0: u64, a1: i16, a2: i32, a3: Far) -> i32; fn call_1_from_c(); fn pointer_1() -> extern "C" fn(u64, i16, i32, Far) -> i32; fn call_pointer_1(f: extern "C" fn(u64, i16, i32, Far) -> i32); }
fn call_1() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_1(0xd88e06d7b5a34d6u64 as u64, unknown(0x9825u16 as i16), 0x6c44fa20u32 as i32, far(1)).record(); kept.record();
    call_1_from_c(); rust_1(0xd88e06d7b5a34d6u64 as u64, unknown(0x9825u16 as i16), 0x6c44fa20u32 as i32, far(1)).record();
    pointer_1()(0xd88e06d7b5a34d6u64 as u64, unknown(0x9825u16 as i16), 0x6c44fa20u32 as i32, far(1)).record(); call_pointer_1(rust_1);
} check() }

// call 2
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_2() -> u32 {  unsafe { 0xf01bea0au32 as u32 } }
unsafe extern "C" { fn c_2() -> u32; fn call_2_from_c(); fn pointer_2() -> extern "C" fn() -> u32; fn call_pointer_2(f: extern "C" fn() -> u32); }
fn call_2() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_2().record(); kept.record();
    call_2_from_c(); rust_2().record();
    pointer_2()().record(); call_pointer_2(rust_2);
} check() }

// call 3
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_3(a0: f32, a1: *const u8, a2: u64, a3: u32) -> Near { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { near(1) } }
unsafe extern "C" { fn c_3(a0: f32, a1: *const u8, a2: u64, a3: u32) -> Near; fn call_3_from_c(); }
fn call_3() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_3(unknown(0.0f32), (&raw const RAM).cast(), 0x4a210873c83cbe55u64 as u64, 0x873691fcu32 as u32).record(); kept.record();
    call_3_from_c(); rust_3(unknown(0.0f32), (&raw const RAM).cast(), 0x4a210873c83cbe55u64 as u64, 0x873691fcu32 as u32).record();
} check() }

// call 4
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_4(a0: Far, a1: bool, a2: i16, a3: u16) -> i8 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { unknown(0xdau8 as i8) } }
unsafe extern "C" { fn c_4(a0: Far, a1: bool, a2: i16, a3: u16) -> i8; fn call_4_from_c(); }
fn call_4() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_4(far(1), unknown(true), 0x1482u16 as i16, unknown(0x852du16 as u16)).record(); kept.record();
    call_4_from_c(); rust_4(far(1), unknown(true), 0x1482u16 as i16, unknown(0x852du16 as u16)).record();
} check() }

// call 5
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_5(a0: u8, a1: Function, a2: u64, a3: f32) { a0.record(); a1.record(); a2.record(); a3.record(); unsafe {  } }
unsafe extern "C" { fn c_5(a0: u8, a1: Function, a2: u64, a3: f32); fn call_5_from_c(); }
fn call_5() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_5(unknown(0xdcu8 as u8), next, 0xf81c507fbd3aad80u64 as u64, unknown(0.0f32)).record(); kept.record();
    call_5_from_c(); rust_5(unknown(0xdcu8 as u8), next, 0xf81c507fbd3aad80u64 as u64, unknown(0.0f32)).record();
} check() }

// call 6
#[allow(unused_unsafe)] #[unsafe(no_mangle)]
extern "C" fn rust_6(a0: Fixed, a1: i64, a2: Function, a3: bool) -> u16 { a0.record(); a1.record(); a2.record(); a3.record(); unsafe { unknown(0xc46bu16 as u16) } }
unsafe extern "C" { fn c_6(a0: Fixed, a1: i64, a2: Function, a3: bool) -> u16; fn call_6_from_c(); fn pointer_6() -> extern "C" fn(Fixed, i64, Function, bool) -> u16; fn call_pointer_6(f: extern "C" fn(Fixed, i64, Function, bool) -> u16); }
fn call_6() { unsafe {
    let kept = (&raw const KEPT).read_volatile(); c_6(fixed(1), unknown(0x508e256debee18f8u64 as i64), next, false).record(); kept.record();
    call_6_from_c(); rust_6(fixed(1), unknown(0x508e256debee18f8u64 as i64), next, false).record();
    pointer_6()(fixed(1), unknown(0x508e256debee18f8u64 as i64), next, false).record(); call_pointer_6(rust_6);
} check() }

// calls
#[unsafe(no_mangle)] extern "C" fn run_tests() {
    call_0(); // 85 1a
    call_1(); // ee 22
    call_2(); // 45 5e
    call_3(); // d9 82
    call_4(); // 30 27
    call_5(); // f7 7f
    call_6(); // 00 3c
}

/* SDCC --model-large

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
extern const char * rust_0(__idata char * a0, unsigned long a1, unsigned long a2, __idata char * a3);
void call_0_from_c(void) { const char * r = rust_0((in_near + 0), (unsigned long)0x942358caull, (unsigned long)0x21931b79ull, (in_near + 1)); record(r ? *r : '0'); }
const char * c_0(__idata char * a0, unsigned long a1, unsigned long a2, __idata char * a3) { record_near(a0); put(&a1, sizeof a1); put(&a2, sizeof a2); record_near(a3); return ram + 1; }

// call 1
extern long rust_1(unsigned long long a0, int a1, long a2, __xdata char * a3) __reentrant;
void call_1_from_c(void) { long r = rust_1((unsigned long long)0x3e72f52b171e4610ull, (int)0xbd21ull, (long)0x65a57a40ull, (in_far + 0)); put(&r, sizeof r); }
long c_1(unsigned long long a0, int a1, long a2, __xdata char * a3) __reentrant { put(&a0, sizeof a0); put(&a1, sizeof a1); put(&a2, sizeof a2); record_far(a3); return (long)0x6cd9262eull; }
typedef long (*type_1)(unsigned long long a0, int a1, long a2, __xdata char * a3) __reentrant;
type_1 pointer_1(void) { return c_1; }
void call_pointer_1(type_1 f) { long r = f((unsigned long long)0x3e72f52b171e4610ull, (int)0xbd21ull, (long)0x65a57a40ull, (in_far + 0)); put(&r, sizeof r); }

// call 2
extern unsigned long rust_2(void);
void call_2_from_c(void) { unsigned long r = rust_2(); put(&r, sizeof r); }
unsigned long c_2(void) {  return (unsigned long)0x1cd1f686ull; }
typedef unsigned long (*type_2)(void);
type_2 pointer_2(void) { return c_2; }
void call_pointer_2(type_2 f) { unsigned long r = f(); put(&r, sizeof r); }

// call 3
extern __idata char * rust_3(float a0, const char * a1, unsigned long long a2, unsigned long a3);
void call_3_from_c(void) { __idata char * r = rust_3(1.5f, ram + 1, (unsigned long long)0x7862119ff1fb2175ull, (unsigned long)0x4c590610ull); record_near(r); }
__idata char * c_3(float a0, const char * a1, unsigned long long a2, unsigned long a3) { put(&a0, sizeof a0); record(a1 ? *a1 : '0'); put(&a2, sizeof a2); put(&a3, sizeof a3); return (in_near + 1); }

// call 4
extern signed char rust_4(__xdata char * a0, _Bool a1, int a2, unsigned int a3);
void call_4_from_c(void) { signed char r = rust_4((in_far + 0), 0, (int)0x5b73ull, (unsigned int)0xbe90ull); put(&r, sizeof r); }
signed char c_4(__xdata char * a0, _Bool a1, int a2, unsigned int a3) { record_far(a0); put(&a1, sizeof a1); put(&a2, sizeof a2); put(&a3, sizeof a3); return (signed char)0xd4ull; }

// call 5
extern void rust_5(unsigned char a0, function a1, unsigned long long a2, float a3);
void call_5_from_c(void) { rust_5((unsigned char)0x49ull, before, (unsigned long long)0x8ed9e7800819309full, -2.25f); }
void c_5(unsigned char a0, function a1, unsigned long long a2, float a3) { put(&a0, sizeof a0); record(a1(9)); put(&a2, sizeof a2); put(&a3, sizeof a3); return ; }

// call 6
extern unsigned int rust_6(__code const char * a0, long long a1, function a2, _Bool a3) __reentrant;
void call_6_from_c(void) { unsigned int r = rust_6((in_fixed + 0), (long long)0x6968a95ec49f833dull, before, 0); put(&r, sizeof r); }
unsigned int c_6(__code const char * a0, long long a1, function a2, _Bool a3) __reentrant { record_fixed(a0); put(&a1, sizeof a1); record(a2(9)); put(&a3, sizeof a3); return (unsigned int)0x62feull; }
typedef unsigned int (*type_6)(__code const char * a0, long long a1, function a2, _Bool a3) __reentrant;
type_6 pointer_6(void) { return c_6; }
void call_pointer_6(type_6 f) { unsigned int r = f((in_fixed + 0), (long long)0x6968a95ec49f833dull, before, 0); put(&r, sizeof r); }
*/
