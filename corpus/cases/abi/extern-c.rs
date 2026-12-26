// RUN: => f0 31 a7 43 f0 05 68 d8 a5 7e f1 d8 a4 68 dd 6f 28 d3 dd d9 68 9c d7 cc 54 9c e3 68 c4 b0 3c c3 c4 3c 68 dd 88 28 7e dd d9 68 3b 01
// `extern "C"` is the convention of SDCC (docs/sdcc.md). Without C code in the program only calls through pointers use
// it: the first argument is in registers, the others are on the stack.
#![no_std]
#![no_main]
include!("../../support/abi.rs");

macro_rules! calls {
    ($($name:ident: $a:ty, $b:ty, $c:ty => $r:ty;)*) => {$({
        #[inline(never)]
        extern "C" fn $name(a: $a, b: $b, c: $c, d: u8) -> $r {
            touch(d);
            put(a.fold());
            put(b.fold() ^ c.fold());
            <$r as Scalar>::get(d)
        }
        let kept = <u32 as Scalar>::get(3);
        let f = hide($name as extern "C" fn($a, $b, $c, u8) -> $r);
        let x = f(Scalar::get(0), Scalar::get(1), Scalar::get(2), 1);
        put($name(Scalar::get(4), Scalar::get(5), Scalar::get(6), 0).fold());
        put(x.fold());
        put(kept.fold());
    })*};
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    get_input();
    calls! {
        bytes: u8, u8, u8 => u8;
        words: u16, u8, u16 => u16;
        longs: u32, bool, u32 => u32;
        long_longs: u64, u64, u8 => u64;
        mixed: bool, u64, f32 => bool;
        float: f32, u16, u64 => f32;
    }
    extern "C" fn first(p: *const u8, n: u8) -> *const u8 {
        p.wrapping_add(n as usize)
    }
    let p = hide(first as extern "C" fn(*const u8, u8) -> *const u8)((&raw const INPUT).cast(), 5);
    put(unsafe { p.read_volatile() });
    put(hide(first as extern "C" fn(*const u8, u8) -> *const u8)(core::ptr::null(), 0).is_null() as u8);
}
