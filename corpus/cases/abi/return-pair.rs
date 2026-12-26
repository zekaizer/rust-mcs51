// RUN: --cfg 't="bool"' => 44 3c 3c 73 3c a7 c0 3c 7e 6c 3c 28 a5 3c cc 95 3c d4 6c 3c 28 94 3c 54 4d c4 c4 c4 c4 00 cc c4 04 dc c4 0c 9d c4 ac ea c4 17 dc c4 0c d4 c4 08
// RUN: --cfg 't="u8"' => 7d 05 3c 4a 05 a7 f9 05 7e 55 05 28 9c 05 cc ac 05 d4 55 05 28 ad 05 54 09 80 c4 80 80 00 88 80 04 98 80 0c d9 80 ac ae 80 17 98 80 0c 90 80 08
// RUN: --cfg 't="u16"' => dc a4 3c eb a4 a7 58 a4 7e f4 a4 28 3d a4 cc 0d a4 d4 f4 a4 28 0c a4 54 f6 7f c4 7f 7f 00 77 7f 04 67 7f 0c 26 7f ac 51 7f 17 67 7f 0c 6f 7f 08
// RUN: --cfg 't="u32"' => a1 d9 3c 96 d9 a7 25 d9 7e 89 d9 28 40 d9 cc 70 d9 d4 89 d9 28 71 d9 54 09 80 c4 80 80 00 88 80 04 98 80 0c d9 80 ac ae 80 17 98 80 0c 90 80 08
// RUN: --cfg 't="u64"' => 9b e3 3c ac e3 a7 1f e3 7e b3 e3 28 7a e3 cc 4a e3 d4 b3 e3 28 4b e3 54 4d c4 c4 c4 c4 00 cc c4 04 dc c4 0c 9d c4 ac ea c4 17 dc c4 0c d4 c4 08
// RUN(xdata): --cfg 't="u128"' => 33 4b 3c 04 4b a7 b7 4b 7e 1b 4b 28 d2 4b cc e2 4b d4 1b 4b 28 e3 4b 54 5b d2 c4 d2 d2 00 da d2 04 ca d2 0c 8b d2 ac fc d2 17 ca d2 0c c2 d2 08
// RUN: --cfg 't="f32"' => a1 d9 3c 96 d9 a7 25 d9 7e 89 d9 28 40 d9 cc 70 d9 d4 89 d9 28 71 d9 54 09 80 c4 80 80 00 88 80 04 98 80 0c d9 80 ac ae 80 17 98 80 0c 90 80 08
// RUN: --cfg 't="slice"' => e4 9c 3c d3 9c a7 60 9c 7e cc 9c 28 05 9c cc 35 9c d4 cc 9c 28 34 9c 54 01 88 c4 88 88 00 80 88 04 90 88 0c d1 88 ac a6 88 17 90 88 0c 98 88 08
#![no_std]
#![no_main]
include!("../../support/abi.rs");

#[cfg(t = "bool")]
type T = bool;
#[cfg(t = "u8")]
type T = u8;
#[cfg(t = "u16")]
type T = u16;
#[cfg(t = "u32")]
type T = u32;
#[cfg(t = "u64")]
type T = u64;
#[cfg(t = "u128")]
type T = u128;
#[cfg(t = "f32")]
type T = f32;
#[cfg(t = "slice")]
type T = &'static [u8];

macro_rules! pair {
    ($a:ty, $b:ty) => {{
        #[inline(never)]
        fn make(at: u8) -> ($a, $b) {
            (<$a>::get(at), <$b>::get(at + 3))
        }
        #[inline(never)]
        fn swap(p: ($a, $b), hold: u8) -> ($b, $a) {
            touch(hold);
            (p.1, p.0)
        }
        #[inline(never)]
        fn sum(p: ($b, $a)) -> u8 {
            p.0.fold().rotate_left(1) ^ p.1.fold()
        }
        // Not inlined: the frames of all pairs together do not fit in internal RAM.
        #[inline(never)]
        fn check() {
            let p = make(1);
            let q = hide(swap as fn(($a, $b), u8) -> ($b, $a))(p, 0x5a);
            put(sum(q));
            put(p.0.fold());
            put(p.1.fold());
        }
        check();
    }};
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    get_input();
    pair!(T, bool);
    pair!(T, u8);
    pair!(T, u16);
    pair!(T, u32);
    pair!(T, u64);
    pair!(T, u128);
    pair!(T, f32);
    pair!(T, &'static [u8]);
}
