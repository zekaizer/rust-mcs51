// Shared by the Rust cases of corpus/cases/abi: values of every scalar type that rustc passes, made of the input.
#[allow(unused_imports)]
use io::*;

/// The input in memory, for slices. `get_input` fills it.
static mut INPUT: [u8; 16] = [0; 16];
#[allow(dead_code)]
fn get_input() {
    for k in 0..16 {
        unsafe { (&raw mut INPUT[k]).write_volatile(inp(k as u8)) }
    }
}
#[allow(dead_code)]
fn get(at: u8) -> u8 {
    inp(at & 15)
}

static mut CELL: u8 = 0;
/// An access that the optimizer keeps, and a call where `put` would write output.
#[allow(dead_code)]
#[inline(never)]
fn touch(v: u8) {
    unsafe { (&raw mut CELL).write_volatile(v) }
}
/// `v`, in a way the optimizer cannot see through.
#[allow(dead_code)]
fn hide<X: Copy>(v: X) -> X {
    static mut GATE: u8 = 0;
    // The second way is never taken. rustc does not know that: the byte is volatile.
    unsafe { if (&raw const GATE).read_volatile() == 0 { v } else { (&raw const INPUT as *const X).read_volatile() } }
}

trait Scalar: Copy {
    /// A value made of the input from address `at` on.
    fn get(at: u8) -> Self;
    /// All bytes of the value, folded so that their order counts.
    fn fold(self) -> u8;
}
impl Scalar for bool {
    fn get(at: u8) -> Self {
        get(at) & 1 != 0
    }
    fn fold(self) -> u8 {
        if self { 0x3c } else { 0xc4 }
    }
}
impl Scalar for u8 {
    fn get(at: u8) -> Self {
        get(at)
    }
    fn fold(self) -> u8 {
        self
    }
}
macro_rules! wide {
    ($($t:ty = $half:ty),*) => {$(
        impl Scalar for $t {
            fn get(at: u8) -> Self {
                const N: u32 = <$half>::BITS;
                <$half as Scalar>::get(at) as $t | (<$half as Scalar>::get(at + N as u8 / 8) as $t) << N
            }
            fn fold(self) -> u8 {
                ((self >> <$half>::BITS) as $half).fold().rotate_left(3) ^ (self as $half).fold()
            }
        }
    )*};
}
wide!(u16 = u8, u32 = u16, u64 = u32, u128 = u64);
macro_rules! bits {
    ($($t:ty = $bits:ty),*) => {$(
        impl Scalar for $t {
            fn get(at: u8) -> Self {
                <$t>::from_bits(<$bits as Scalar>::get(at))
            }
            fn fold(self) -> u8 {
                self.to_bits().fold()
            }
        }
    )*};
}
bits!(f32 = u32, f64 = u64);
impl Scalar for &'static [u8] {
    fn get(at: u8) -> Self {
        unsafe { core::slice::from_raw_parts((&raw const INPUT as *const u8).add((at & 7) as usize), 1 + (get(at) & 3) as usize) }
    }
    fn fold(self) -> u8 {
        let mut s = self.len() as u8;
        for &b in self {
            s = s.rotate_left(3) ^ b;
        }
        s
    }
}
