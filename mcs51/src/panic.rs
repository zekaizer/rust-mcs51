//! What happens on a panic. A program needs exactly one of these:
//!
//! - the feature `panic-halt` of this crate: the interrupts are disabled and the program stops,
//! - [`panic_code!`](crate::panic_code): the same, after writing a code to a port,
//! - a `#[panic_handler]` of its own.
//!
//! The message of the panic is not part of the image as long as the handler does not look at it.

#[cfg(all(feature = "panic-halt", target_arch = "mcs51"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    halt()
}

/// Disables the interrupts and stops.
pub fn halt() -> ! {
    crate::interrupt::disable();
    #[allow(clippy::empty_loop, reason = "nothing is left to do, and `idle` takes more code")]
    loop {}
}

/// Makes a panic write a code to a register, disable the interrupts and stop.
///
/// ```
/// use mcs51::reg51::P1;
///
/// mcs51::panic_code!(P1 = 0xEE);
/// ```
#[macro_export]
macro_rules! panic_code {
    ($register:ident = $code:expr) => {
        #[cfg(target_arch = "mcs51")]
        #[panic_handler]
        fn panic(_: &::core::panic::PanicInfo) -> ! {
            $register.write($code);
            $crate::panic::halt()
        }
        #[cfg(not(target_arch = "mcs51"))]
        const _: fn() = || $register.write($code);
    };
}
