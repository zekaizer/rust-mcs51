// XFAIL(idata): => 32 34 30 03 31 32 37 03
// RUN(xdata): => 32 34 30 03 31 32 37 03
#![no_std]
#![no_main]
use core::fmt::Write;
use io::*;

/// Wrong code. `core::fmt::Arguments` keeps a flag in the low bit of the address of its arguments, which are
/// `#[repr(align(2))]`. On the hardware stack a local has no alignment (local-alignment.ll): at an odd address the
/// arguments are taken for the length of a text, and the writer gets bytes of CODE behind the format.
struct Count(u8);

impl Write for Count {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for b in s.bytes() {
            put(b);
        }
        self.0 += s.len() as u8;
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let mut c = Count(0);
    let _ = write!(c, "{}", inp(0));
    put(c.0);
}
