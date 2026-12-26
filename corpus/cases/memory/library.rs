// The functions of the C library that follow a plain pointer: called by name, through a pointer, by core, by a loop that
// LLVM turns into strlen, and with a constant in program memory.
// RUN: => 5555555555555555015561626355555555015561616263555555616162636355555500ff0104000161620063635555556162616263555555616200000055555561626162636400556162616263000055ff01ff00010404
// RUN: --cfg pointer => 5555555555555555015561626355555555015561616263555555616162636355555500ff0104000161620063635555556162616263555555616200000055555561626162636400556162616263000055ff01ff00010404
// RUN: --cfg constant => 5555555555555555015561626355555555015561616263555555616162636355555500ff0104000161620063635555556162616263555555616200000055555561626162636400556162616263000055ff01ff00010404
// RUN: --cfg pointer --cfg constant => 5555555555555555015561626355555555015561616263555555616162636355555500ff0104000161620063635555556162616263555555616200000055555561626162636400556162616263000055ff01ff00010404
#![no_std]
#![no_main]
use core::ffi::CStr;
use core::hint::black_box;
use io::*;

// extern "C" would mean the functions of SDCC.
#[allow(invalid_runtime_symbol_definitions)]
unsafe extern "Rust" {
    fn memcpy(to: *mut u8, from: *const u8, n: usize) -> *mut u8;
    fn memmove(to: *mut u8, from: *const u8, n: usize) -> *mut u8;
    fn memset(to: *mut u8, byte: i16, n: usize) -> *mut u8;
    fn memcmp(a: *const u8, b: *const u8, n: usize) -> i16;
    fn strlen(text: *const u8) -> usize;
    fn strcpy(to: *mut u8, from: *const u8) -> *mut u8;
    fn strncpy(to: *mut u8, from: *const u8, n: usize) -> *mut u8;
    fn strcat(to: *mut u8, from: *const u8) -> *mut u8;
    fn strncat(to: *mut u8, from: *const u8, n: usize) -> *mut u8;
    fn strcmp(a: *const u8, b: *const u8) -> i16;
    fn strncmp(a: *const u8, b: *const u8, n: usize) -> i16;
}

macro_rules! f {
    ($name:ident: $($type:tt)*) => {{
        #[cfg(pointer)]
        let f = unsafe { (&raw const *&($name as unsafe fn $($type)*)).read_volatile() };
        #[cfg(not(pointer))]
        let f = $name;
        f
    }};
}

#[inline(never)]
fn show(bytes: &[u8; 12]) {
    for b in &bytes[..8] {
        put(*b);
    }
}

#[inline(never)]
unsafe fn length(text: *const u8) -> usize {
    let mut end = text;
    unsafe {
        while *end != 0 {
            end = end.add(1);
        }
        end.offset_from(text) as usize
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    #[cfg(constant)]
    let texts = (b"abcd\0", b"abce\0", b"ab\0");
    #[cfg(not(constant))]
    let texts = black_box((*b"abcd\0", *b"abce\0", *b"ab\0"));
    let (abcd, abce, ab) = (texts.0.as_ptr(), texts.1.as_ptr(), texts.2.as_ptr());
    let n = black_box(3);
    let mut array = [0u8; 12];
    let to = (&raw mut array).cast::<u8>();
    unsafe {
        let mut show = || show(&*to.cast());
        f!(memset: (*mut u8, i16, usize) -> *mut u8)(to, black_box(0x55), n + 7);
        show();
        put((f!(memcpy: (*mut u8, *const u8, usize) -> *mut u8)(to.add(1), abcd, n) == to.add(1)) as u8);
        show();
        put((f!(memmove: (*mut u8, *const u8, usize) -> *mut u8)(to.add(2), to.add(1), n) == to.add(2)) as u8);
        show();
        f!(memmove: (*mut u8, *const u8, usize) -> *mut u8)(to, to.add(1), n + 1);
        show();
        let compare = f!(memcmp: (*const u8, *const u8, usize) -> i16);
        put(compare(abcd, abce, n).signum() as u8);
        put(compare(abcd, abce, n + 1).signum() as u8);
        put(compare(abce, abcd, n + 1).signum() as u8);
        let measure = f!(strlen: (*const u8) -> usize);
        put(measure(abcd) as u8);
        put(measure(ab.add(n - 1)) as u8);
        let copy = f!(strcpy: (*mut u8, *const u8) -> *mut u8);
        put((copy(to, ab) == to) as u8);
        show();
        let copy_some = f!(strncpy: (*mut u8, *const u8, usize) -> *mut u8);
        copy_some(to.add(2), abcd, n);
        show();
        copy_some(to, ab, n + 2);
        show();
        f!(strcat: (*mut u8, *const u8) -> *mut u8)(to, abcd);
        show();
        copy(to, ab);
        f!(strncat: (*mut u8, *const u8, usize) -> *mut u8)(to, abcd, n);
        show();
        let compare = f!(strcmp: (*const u8, *const u8) -> i16);
        put(compare(abcd, abce).signum() as u8);
        put(compare(abcd, ab).signum() as u8);
        put(compare(ab, abcd).signum() as u8);
        let compare = f!(strncmp: (*const u8, *const u8, usize) -> i16);
        put(compare(abcd, abce, n).signum() as u8);
        put(compare(abce, abcd, n + 1).signum() as u8);
        put(length(abcd) as u8);
        put(CStr::from_ptr(abcd.cast()).count_bytes() as u8);
    }
}
