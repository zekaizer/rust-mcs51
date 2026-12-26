//! Special function registers and their bits.
//!
//! A register is a constant whose type holds the address, so an access is one instruction and needs no RAM:
//!
//! ```
//! use mcs51::reg51::*;
//!
//! P1.write(0x55); //                      mov P1, #0x55
//! let pins = P1.read(); //                mov a, P1
//! P1.set_bits(0x01); //                   orl P1, #0x01
//! TR0.set(); //                           setb TR0
//! if RI.is_set() { /* ... */ } //         reads one bit
//! ```
//!
//! # Changing a register that an interrupt changes too
//!
//! [`set_bits`](Sfr::set_bits), [`clear_bits`](Sfr::clear_bits), [`toggle_bits`](Sfr::toggle_bits) and everything on
//! single bits are one instruction, which no interrupt can split. [`modify`](Sfr::modify) is a read and a write. A
//! change an interrupt makes in between is lost, so use it in a critical section, or for registers that only one side
//! writes.
//!
//! # Registers of other chips
//!
//! [`sfr!`](crate::sfr!) declares them.

use crate::raw;

/// The special function register at address `A`. [`sfr!`](crate::sfr!) makes one.
#[derive(Clone, Copy)]
pub struct Sfr<const A: u8>(());

/// A special function register that is safe to read but not to write: a wrong value breaks what Rust relies on. The stack
/// pointer is one, and so is the register that enables the interrupts, because critical sections depend on it.
#[derive(Clone, Copy)]
pub struct UnsafeSfr<const A: u8>(());

/// Bit `N` of the special function register at address `A`, or of the byte at `A` of internal RAM. Only registers at
/// addresses divisible by 8 and the bytes `0x20` to `0x2F` have bits; anything else does not compile.
#[derive(Clone, Copy)]
pub struct SfrBit<const A: u8, const N: u8>(());

/// A bit that is safe to read but not to write, like the register it belongs to: see [`UnsafeSfr`].
#[derive(Clone, Copy)]
pub struct UnsafeSfrBit<const A: u8, const N: u8>(());

const fn check_register(a: u8) {
    assert!(a >= 0x80, "special function registers have addresses from 0x80 to 0xFF");
    assert!(
        !matches!(a, 0x82 | 0x83 | 0xe0 | 0xf0),
        "DPL, DPH, ACC and B hold values of the compiler and cannot be used as registers"
    );
}

const fn check_safe_register(a: u8) {
    check_register(a);
    assert!(
        !matches!(a, 0x81 | 0xa8 | 0xd0),
        "a wrong value in SP, PSW or IE breaks compiled code or critical sections: declare the register `unsafe`"
    );
}

const fn check_bit(a: u8, _: u8) {
    if a >= 0x80 {
        check_register(a);
    }
}

const fn check_safe_bit(a: u8, n: u8) {
    check_bit(a, n);
    assert!(
        a != 0xd0 && !(a == 0xa8 && n == 7),
        "a bit of PSW, or EA, breaks compiled code or critical sections: use `UnsafeSfrBit`"
    );
}

/// The address of a bit, as `setb` takes it.
const fn bit_address(a: u8, n: u8) -> u8 {
    assert!(n < 8, "a register has the bits 0 to 7");
    assert!(
        matches!(a, 0x20..=0x2f) || (a >= 0x80 && a.is_multiple_of(8)),
        "only registers at addresses divisible by 8 and the bytes 0x20 to 0x2F of internal RAM have bits"
    );
    if a < 0x80 { (a - 0x20) * 8 + n } else { a + n }
}

macro_rules! register {
    ($name:ident, $bit:ident, $check:ident, [$($unsafety:tt)?], $safety:literal) => {
        impl<const A: u8> $name<A> {
            /// # Safety
            ///
            /// The chip must have a register at this address, and no write to it that this type allows in safe code may
            /// break what Rust relies on, such as the memory that references point to.
            #[inline(always)]
            pub const unsafe fn new() -> Self {
                const { $check(A) }
                Self(())
            }

            /// The address of the register.
            pub const ADDRESS: u8 = A;

            /// Reads the register. On a port this reads the pins, not the values written to them.
            #[inline(always)]
            pub fn read(self) -> u8 {
                raw::sfr_read(A)
            }

            /// Writes the register.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn write(self, value: u8) {
                unsafe { raw::sfr_write(A, value) }
            }

            /// Reads the register and writes what `f` makes of the value.
            ///
            /// These are two accesses. A change that an interrupt makes in between is lost, and on a port the value can
            /// come from the pins: a pin that something outside pulls low is written as 0 then. Prefer
            /// [`set_bits`](Self::set_bits) and its siblings.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn modify(self, f: impl FnOnce(u8) -> u8) {
                unsafe { raw::sfr_write(A, f(raw::sfr_read(A))) }
            }

            /// Sets the bits that are 1 in `mask`, in one instruction. On a port it works on the written values.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn set_bits(self, mask: u8) {
                unsafe { raw::sfr_or(A, mask) }
            }

            /// Clears the bits that are 1 in `mask`, in one instruction. On a port it works on the written values.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn clear_bits(self, mask: u8) {
                unsafe { raw::sfr_and(A, !mask) }
            }

            /// Inverts the bits that are 1 in `mask`, in one instruction. On a port it works on the written values.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn toggle_bits(self, mask: u8) {
                unsafe { raw::sfr_xor(A, mask) }
            }

            /// Bit `N` of the register: `P1.bit::<3>()`. Does not compile for a register without bit addresses.
            #[inline(always)]
            pub const fn bit<const N: u8>(self) -> $bit<A, N> {
                unsafe { $bit::new() }
            }
        }
    };
}

macro_rules! bit {
    ($name:ident, $check:ident, [$($unsafety:tt)?], $safety:literal) => {
        impl<const A: u8, const N: u8> $name<A, N> {
            /// # Safety
            ///
            /// As for the register the bit belongs to. A bit of internal RAM must belong to nothing else in the
            /// program.
            #[inline(always)]
            pub const unsafe fn new() -> Self {
                const {
                    $check(A, N);
                    bit_address(A, N);
                }
                Self(())
            }

            /// The bit address, as the instructions take it.
            pub const ADDRESS: u8 = bit_address(A, N);

            /// Whether the bit is 1. On a port this reads the pin.
            #[inline(always)]
            pub fn is_set(self) -> bool {
                raw::bit_read(Self::ADDRESS)
            }

            /// Whether the bit is 0. On a port this reads the pin.
            #[inline(always)]
            pub fn is_clear(self) -> bool {
                !self.is_set()
            }

            /// Sets the bit.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn set(self) {
                unsafe { raw::bit_write(Self::ADDRESS, true) }
            }

            /// Clears the bit.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn clear(self) {
                unsafe { raw::bit_write(Self::ADDRESS, false) }
            }

            /// Writes the bit.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn write(self, value: bool) {
                unsafe { raw::bit_write(Self::ADDRESS, value) }
            }

            /// Inverts the bit, in one instruction. On a port it works on the written value.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn toggle(self) {
                unsafe { raw::bit_cpl(Self::ADDRESS) }
            }

            /// Clears the bit and tells whether it was set, in one instruction. Made for flags that hardware or an
            /// interrupt sets.
            #[doc = $safety]
            #[inline(always)]
            pub $($unsafety)? fn take(self) -> bool {
                unsafe { raw::bit_take(Self::ADDRESS) }
            }
        }
    };
}

register!(Sfr, SfrBit, check_safe_register, [], "");
bit!(SfrBit, check_safe_bit, [], "");
register!(UnsafeSfr, UnsafeSfrBit, check_register, [unsafe], "\n# Safety\n\nThe value must not break running code.");
bit!(UnsafeSfrBit, check_bit, [unsafe], "\n# Safety\n\nThe value must not break running code.");

/// Declares the special function registers of a chip and their bits.
///
/// ```
/// mcs51::sfr! {
///     // SAFETY: addresses from the data sheet. AUXR switches the RAM that `movx` reaches.
///     unsafe {
///         /// Port 4
///         pub P4 = 0xC0 { INT3 = 3, INT2 = 2 };
///         pub(crate) WDTRST = 0xA6;
///         pub unsafe AUXR = 0x8E;
///     }
/// }
///
/// P4.write(0xFF);
/// INT2.clear();
/// unsafe { AUXR.write(0) };
/// ```
///
/// Each name becomes a constant of the type [`Sfr`](crate::Sfr) or [`SfrBit`](crate::SfrBit). A register declared
/// `unsafe` becomes an [`UnsafeSfr`](crate::sfr::UnsafeSfr): writing it is unsafe. The `unsafe` around the list is the
/// promise that the registers exist and that writing the others is harmless to Rust.
///
/// A register whose address is not divisible by 8 has no bits:
///
/// ```compile_fail
/// mcs51::sfr! { unsafe { pub TMOD = 0x89 { GATE = 3 }; } }
/// ```
///
/// Nor is there a register below `0x80`, and `SP`, `PSW` and `IE` must be `unsafe`:
///
/// ```compile_fail
/// mcs51::sfr! { unsafe { pub RAM = 0x30; } }
/// ```
/// ```compile_fail
/// mcs51::sfr! { unsafe { pub SP = 0x81; } }
/// ```
#[macro_export]
macro_rules! sfr {
    (unsafe { $($body:tt)* }) => { $crate::__sfr!($($body)*); };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __sfr {
    () => {};
    ($(#[$meta:meta])* $vis:vis unsafe $name:ident = $address:literal $({ $($bit:ident = $n:literal),* $(,)? })?; $($rest:tt)*) => {
        $(#[$meta])* $vis const $name: $crate::sfr::UnsafeSfr<$address> = unsafe { $crate::sfr::UnsafeSfr::new() };
        $($(
            #[doc = concat!("Bit ", $n, " of `", stringify!($name), "`.")]
            $vis const $bit: $crate::sfr::UnsafeSfrBit<$address, $n> = unsafe { $crate::sfr::UnsafeSfrBit::new() };
        )*)?
        $crate::__sfr!($($rest)*);
    };
    ($(#[$meta:meta])* $vis:vis $name:ident = $address:literal $({ $($bit:ident = $n:literal),* $(,)? })?; $($rest:tt)*) => {
        $(#[$meta])* $vis const $name: $crate::Sfr<$address> = unsafe { $crate::Sfr::new() };
        $($(
            #[doc = concat!("Bit ", $n, " of `", stringify!($name), "`.")]
            $vis const $bit: $crate::SfrBit<$address, $n> = unsafe { $crate::SfrBit::new() };
        )*)?
        $crate::__sfr!($($rest)*);
    };
}
