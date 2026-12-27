// RUN: => 92 bc 69 ac f9 3d 44 78 54 49 9d 32 61 11 14 97 91 2a 0d c2 9f ee 17 2d 61 11 14 97 3a 77 12 44 95 dc 17 f9 fc 8a 02 6c e9 be 48 f4 df 8e 32 08 d0 85 27 0c 67 d7 80 43 c0 84 db 27 d0 85 27 0c 71 38 38 37 a2 4a e3 99
// More arguments than registers, of every size, to direct and indirect calls.
#![no_std]
#![no_main]
include!("../../support/abi.rs");

macro_rules! call {
    ($($name:ident: $t:ty = $at:literal),*) => {{
        #[inline(never)]
        fn callee($($name: $t),*) -> u16 {
            touch(1);
            let mut s = 0u16;
            $(s = s.rotate_left(5) ^ $name.fold() as u16;)*
            s
        }
        let r = callee($(<$t as Scalar>::get($at)),*);
        put(r as u8);
        put((r >> 8) as u8);
        let r = hide(callee as fn($($t),*) -> u16)($(<$t as Scalar>::get(5 - $at)),*);
        put(r as u8);
        put((r >> 8) as u8);
    }};
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    get_input();
    call!(a: u8 = 0, b: u8 = 1, c: u8 = 2, d: u8 = 3, e: u8 = 4, f: u8 = 5);
    call!(a: u16 = 0, b: u16 = 1, c: u16 = 2, d: u16 = 3, e: u16 = 4, f: u8 = 5, g: u16 = 5);
    call!(a: bool = 0, b: u32 = 1, c: u8 = 2, d: u32 = 3, e: bool = 4, f: u32 = 5, g: u8 = 0);
    call!(a: u64 = 0, b: u8 = 1, c: u64 = 2, d: u16 = 3);
    call!(a: u8 = 0, b: u128 = 1, c: u8 = 2, d: u32 = 3);
    call!(a: f32 = 0, b: f32 = 1, c: f32 = 2, d: u8 = 3);
    call!(a: f64 = 0, b: u8 = 1, c: f64 = 2, d: u16 = 3);
    call!(a: &'static [u8] = 0, b: &'static [u8] = 1, c: &'static [u8] = 2, d: bool = 3);
    call!(a: u8 = 0, b: u8 = 1, c: u8 = 2, d: u8 = 3, e: u32 = 4, f: u8 = 5, g: u64 = 1, h: u8 = 2, i: u16 = 3);
}
