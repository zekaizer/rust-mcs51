//! Rust side of the firmware images; each bin in `src/bin` exports one entry point.
#![no_std]

pub mod hook;
pub mod xt;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
