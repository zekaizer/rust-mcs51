//! Text output without `core::fmt`.
//!
//! `core::fmt` hands text and digits to `write_str` through the same reference, although text lies in program memory and
//! digits in RAM, so it does not link once a number is written. Without numbers it takes 2.5 KB of code.
//! [`uwrite!`](crate::uwrite) looks like `write!` and becomes a sequence of plain calls. Its text stays in program memory.
//!
//! ```
//! use mcs51::{fmt::Write, uwriteln};
//!
//! struct Line(Vec<u8>);
//! impl Write for Line {
//!     fn write_byte(&mut self, byte: u8) {
//!         self.0.push(byte);
//!     }
//! }
//!
//! let mut out = Line(vec![]);
//! let volts: u16 = 5034;
//! uwriteln!(out, "ADC {} = {volts} mV, status {:02x}", 3u8, 0x0Au8);
//! assert_eq!(out.0, b"ADC 3 = 5034 mV, status 0a\r\n");
//! ```
//!
//! To write a type of your own, implement [`Display`] for it.

use crate::Code;

/// Where text goes: a serial port, a display, a buffer. Writing cannot fail; an output that can keeps the error itself.
pub trait Write {
    /// Writes one byte.
    fn write_byte(&mut self, byte: u8);
}

impl<W: Write> Write for &mut W {
    #[inline(always)]
    fn write_byte(&mut self, byte: u8) {
        (**self).write_byte(byte);
    }
}

/// What `{}` writes.
pub trait Display {
    /// Writes the value.
    fn fmt(&self, out: &mut impl Write);
}

/// What `{:x}` writes.
pub trait Hex: Copy {
    /// Writes at least `digits` hexadecimal digits. `a` is the letter for the digit ten, `b'a'` or `b'A'`.
    fn hex(self, out: &mut impl Write, digits: u8, a: u8);
}

impl<T: Display> Display for &T {
    fn fmt(&self, out: &mut impl Write) {
        (**self).fmt(out);
    }
}

impl Display for str {
    fn fmt(&self, out: &mut impl Write) {
        self.bytes().for_each(|b| out.write_byte(b));
    }
}

impl Display for &str {
    fn fmt(&self, out: &mut impl Write) {
        (**self).fmt(out);
    }
}

/// The bytes, up to the end of the array.
impl<const N: usize> Display for Code<[u8; N]> {
    fn fmt(&self, out: &mut impl Write) {
        self.iter().for_each(|b| out.write_byte(b));
    }
}

impl Display for bool {
    fn fmt(&self, out: &mut impl Write) {
        if *self { crate::__text!(out, "true") } else { crate::__text!(out, "false") }
    }
}

// Digits come from subtracting powers of ten: that is shorter and faster here than a division for each digit.

macro_rules! decimal {
    ($($name:ident: $t:ty = $powers:expr;)*) => { $(
        fn $name(mut n: $t, out: &mut impl Write) {
            const COUNT: usize = <$t>::MAX.ilog10() as usize;
            crate::place! { static POWERS: Code<[$t; COUNT]> = $powers; }
            let mut started = false;
            for power in POWERS {
                let mut digit = b'0';
                while n >= power {
                    n -= power;
                    digit += 1;
                }
                started |= digit != b'0';
                if started {
                    out.write_byte(digit);
                }
            }
            out.write_byte(b'0' + n as u8);
        }
    )* };
}
decimal! {
    decimal16: u16 = [10_000, 1000, 100, 10];
    decimal32: u32 = [1_000_000_000, 100_000_000, 10_000_000, 1_000_000, 100_000, 10_000, 1000, 100, 10];
}

macro_rules! hexadecimal {
    ($($name:ident: $t:ty;)*) => { $(
        fn $name(mut n: $t, mut digits: u8, a: u8, out: &mut impl Write) {
            let mut left = (<$t>::BITS / 4) as u8;
            while left != 0 {
                let digit = (n >> (<$t>::BITS - 4)) as u8;
                n <<= 4;
                if digit != 0 || left <= digits {
                    digits = u8::MAX;
                    out.write_byte(if digit < 10 { b'0' + digit } else { a + digit - 10 });
                }
                left -= 1;
            }
        }
    )* };
}
hexadecimal! { hex8: u8; hex16: u16; hex32: u32; }

macro_rules! unsigned {
    ($($t:ty: $decimal:ident, $hex:ident;)*) => { $(
        impl Display for $t {
            fn fmt(&self, out: &mut impl Write) {
                $decimal((*self).into(), out);
            }
        }
        impl Hex for $t {
            fn hex(self, out: &mut impl Write, digits: u8, a: u8) {
                $hex(self, digits, a, out);
            }
        }
    )* };
}
unsigned! { u8: decimal16, hex8; u16: decimal16, hex16; u32: decimal32, hex32; }

macro_rules! signed {
    ($($t:ty: $unsigned:ty;)*) => { $(
        impl Display for $t {
            fn fmt(&self, out: &mut impl Write) {
                if *self < 0 {
                    out.write_byte(b'-');
                }
                self.unsigned_abs().fmt(out);
            }
        }
        impl Hex for $t {
            fn hex(self, out: &mut impl Write, digits: u8, a: u8) {
                (self as $unsigned).hex(out, digits, a);
            }
        }
    )* };
}
signed! { i8: u8; i16: u16; i32: u32; }

/// Writes the bytes at `text` up to a zero.
#[doc(hidden)]
pub fn text(out: &mut impl Write, text: Code<u8>) {
    let mut next = text;
    loop {
        let byte = next.read();
        if byte == 0 {
            return;
        }
        out.write_byte(byte);
        next = unsafe { next.add(1) };
    }
}

/// `text` with zeros behind it.
#[doc(hidden)]
pub const fn terminated<const N: usize>(text: &str) -> [u8; N] {
    let text = text.as_bytes();
    let mut out = [0; N];
    let mut i = 0;
    while i < text.len() {
        assert!(text[i] != 0, "text of `uwrite!` cannot contain `\\0`; use `write_byte`");
        out[i] = text[i];
        i += 1;
    }
    out
}

#[doc(hidden)]
#[macro_export]
macro_rules! __text {
    ($out:expr, $text:expr) => {{
        const TEXT: &str = $text;
        if TEXT.len() == 1 {
            $crate::fmt::Write::write_byte($out, TEXT.as_bytes()[0]);
        } else {
            $crate::place! { static BYTES: Code<[u8; TEXT.len() + 1]> = $crate::fmt::terminated(TEXT); }
            // SAFETY: the bytes end with a zero.
            $crate::fmt::text($out, unsafe { BYTES.cast() });
        }
    }};
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::Write;

    struct Out(std::string::String);

    impl Write for Out {
        fn write_byte(&mut self, byte: u8) {
            self.0.push(byte.into());
        }
    }

    macro_rules! written {
        ($($t:tt)*) => {{
            let mut out = Out(Default::default());
            crate::uwrite!(out, $($t)*);
            out.0
        }};
    }

    #[test]
    fn hexadecimal_has_at_least_the_digits() {
        assert_eq!(written!("{:x} {:02x} {:X}", 0u8, 10u8, 255u8), "0 0a FF");
        assert_eq!(written!("{:04x} {:x} {:02x}", 0xABCu16, 0x100u16, 0x100u16), "0abc 100 100");
        assert_eq!(written!("{:08X} {:x} {:x}", 0xBEEFu32, 0x1234_5678u32, 0u32), "0000BEEF 12345678 0");
        assert_eq!(written!("{:x} {:x}", -1i8, i16::MIN), "ff 8000");
    }

    #[test]
    fn decimal_reaches_the_ends_of_the_types() {
        assert_eq!(written!("{} {} {}", 0u8, 10u8, u8::MAX), "0 10 255");
        assert_eq!(written!("{} {} {}", 10_000u16, u16::MAX, i16::MIN), "10000 65535 -32768");
        assert_eq!(written!("{} {} {}", 1_000_000_000u32, u32::MAX, i32::MIN), "1000000000 4294967295 -2147483648");
        assert_eq!(written!("{} {}", i8::MIN, true), "-128 true");
    }
}
