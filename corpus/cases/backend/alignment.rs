// RUN: => 00 00 00 00 00 00 00 00 00 00 00 00 f0 05 34 92 3b 00 00 00 00 00 00 00 00 00 00 00 00 7f 80 ff ff 80
// RUN: -Cdebuginfo=2 => 00 00 00 00 00 00 00 00 00 00 00 00 f0 05 34 92 3b
#![no_std]
#![no_main]
#![allow(static_mut_refs)]
use io::*;

/// The instructions need no alignment, but a program may keep flags in the low bits of an address: `#[repr(align(N))]`
/// holds for statics, locals, arguments, results, and locals of a function that runs more than once at a time.
#[derive(Clone, Copy)]
#[repr(align(2))]
struct Two([u8; 3]);
#[derive(Clone, Copy)]
#[repr(align(8))]
struct Eight([u8; 11]);

static CONSTANT: Two = Two([1, 2, 3]);
static mut ODD: u8 = 1;
static mut VALUE: Eight = Eight([1; 11]);
static mut ZERO: Two = Two([0; 3]);

/// The optimizer knows the alignment and would not look at the address.
fn low<T>(p: &T) -> u8 {
    static mut ADDRESS: usize = 0;
    unsafe {
        (&raw mut ADDRESS).write_volatile(p as *const T as usize);
        (&raw const ADDRESS).read_volatile() as u8 & (align_of::<T>() - 1) as u8
    }
}

#[inline(never)]
fn argument(a: Two, odd: u8, b: Eight) -> Eight {
    put(low(&a));
    put(low(&b));
    let mut result = b;
    result.0[1] ^= odd;
    put(low(&result));
    result
}

#[inline(never)]
fn again(left: u8) -> u8 {
    let odd = [left; 3];
    let local = Two([inp(left); 3]);
    put(low(&local));
    if left == 0 { local.0[1] } else { again(left - 1) ^ local.0[2] ^ odd[1] }
}

/// A pointer with a flag in its low bit, as `core::fmt::Arguments` has one.
#[inline(never)]
fn tagged(p: usize) -> u8 {
    let value = unsafe { &*((p & !1) as *const Two) };
    value.0[usize::from(p & 1 != 0)]
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    unsafe {
        ODD = inp(0);
        put(low(&CONSTANT));
        put(low(&VALUE));
        put(low(&ZERO));
        let result = argument(ZERO, ODD, VALUE);
        put(low(&result));
        again(4);
        put(result.0[1] ^ 1);
    }
    let first = Two([inp(1), inp(2), 0]);
    let second = Two([inp(3), inp(5), 0]);
    put(tagged(&raw const first as usize));
    put(tagged(&raw const first as usize | 1));
    put(tagged(&raw const second as usize));
    put(tagged(&raw const second as usize | 1));
}
