//! The memories of the 8051 that a plain reference does not reach.
//!
//! A Rust reference means the RAM that the profile of the chip names. Hardware registers in XDATA, single bytes of
//! internal RAM at addresses that other code knows, and tables in program memory are reached through handles:
//! [`Xdata`], [`Idata`] and [`Code`]. A handle is an address with a type. It is `Copy`, and it compiles to the one
//! instruction that reaches its memory: `movx`, `mov` or `movc`. It names that memory whatever a reference means,
//! so a driver with handles works with any profile.
//!
//! # At an address
//!
//! Making a handle from a number is unsafe; using it is not.
//!
//! ```
//! use mcs51::{Idata, Xdata};
//!
//! /// SAFETY: from the data sheet, and nothing else is placed there.
//! const FIFO: Xdata<[u8; 64]> = unsafe { Xdata::new(0x8000) };
//! const LENGTH: Xdata<u16> = unsafe { Xdata::new(0x8040) };
//! const FROM_BOOT: Idata<u8> = unsafe { Idata::new(0x5B) };
//!
//! for (to, byte) in FIFO.iter().zip([1, 2, 3]) {
//!     to.write(byte);
//! }
//! LENGTH.write(3); // byte 0x8040 first, then 0x8041
//! FROM_BOOT.write(1);
//! ```
//!
//! Every access is volatile. A value of several bytes is accessed from the lowest address to the highest, each byte
//! once. An interrupt can come in between: use a critical section when it touches the same place.
//!
//! # As a static
//!
//! [`place!`](crate::place) puts a variable or a table into one of the memories and gives you the handle.
//!
//! ```
//! mcs51::place! {
//!     /// No value: the start-up code clears it.
//!     static BUFFER: Xdata<[u8; 256]>;
//!     static SEGMENTS: Code<[u8; 4]> = [0x3F, 0x06, 0x5B, 0x4F];
//! }
//!
//! for (to, from) in BUFFER.iter().zip(SEGMENTS) {
//!     to.write(from);
//! }
//! assert_eq!(BUFFER.at(2).read(), 0x5B);
//! ```

use crate::raw;
use core::cell::UnsafeCell;
use core::fmt;
use core::marker::PhantomData;
use core::mem::MaybeUninit;

/// Types that any bytes are a valid value of, such as the integers. Only these can be read from memory that hardware
/// or other code writes.
///
/// # Safety
///
/// Every pattern of bytes is a value of the type, and it has no padding. A `#[repr(C)]` struct of such fields
/// qualifies if the fields leave no gaps, on the host as well if it is used in tests there.
pub unsafe trait Plain: Copy {}

macro_rules! plain {
    ($($t:ty)*) => { $(unsafe impl Plain for $t {})* };
}
plain!(u8 i8 u16 i16 u32 i32 u64 i64 usize isize);
unsafe impl<T: Plain, const N: usize> Plain for [T; N] {}

/// Reads a value from the lowest byte to the highest, with the functions for one and for two bytes.
macro_rules! load {
    ($from:expr, $t:ty, $one:path, $two:path) => {{
        let from: *mut u8 = $from;
        let mut value = MaybeUninit::<$t>::uninit();
        let to = value.as_mut_ptr().cast::<u8>();
        // The sizes of integers are written out: a loop that stays in the program would keep the value in memory.
        unsafe {
            match size_of::<$t>() {
                1 => to.write($one(from)),
                2 => to.cast::<[u8; 2]>().write($two(from)),
                3 => {
                    to.cast::<[u8; 2]>().write($two(from));
                    to.add(2).write($one(from.wrapping_add(2)));
                }
                4 => {
                    to.cast::<[u8; 2]>().write($two(from));
                    to.add(2).cast::<[u8; 2]>().write($two(from.wrapping_add(2)));
                }
                size => {
                    for i in 0..size {
                        to.add(i).write($one(from.wrapping_add(i)));
                    }
                }
            }
            value.assume_init()
        }
    }};
}

/// Writes a value from the lowest byte to the highest, with the functions for one and for two bytes.
macro_rules! store {
    ($to:expr, $value:expr, $t:ty, $one:path, $two:path) => {{
        let (to, value): (*mut u8, $t) = ($to, $value);
        let from = (&raw const value).cast::<u8>();
        unsafe {
            match size_of::<$t>() {
                1 => $one(to, from.read()),
                2 => $two(to, from.cast::<[u8; 2]>().read()),
                3 => {
                    $two(to, from.cast::<[u8; 2]>().read());
                    $one(to.wrapping_add(2), from.add(2).read());
                }
                4 => {
                    $two(to, from.cast::<[u8; 2]>().read());
                    $two(to.wrapping_add(2), from.add(2).cast::<[u8; 2]>().read());
                }
                size => {
                    for i in 0..size {
                        $one(to.wrapping_add(i), from.add(i).read());
                    }
                }
            }
        }
    }};
}

#[cold]
fn out_of_bounds() -> ! {
    panic!("index out of bounds")
}

/// What the three handles have in common.
macro_rules! handle {
    ($name:ident, $int:ty, $addr:ident) => {
        impl<T> Clone for $name<T> {
            #[inline(always)]
            fn clone(&self) -> Self {
                *self
            }
        }
        impl<T> Copy for $name<T> {}

        impl<T> PartialEq for $name<T> {
            /// Compares the addresses, not the values.
            #[inline(always)]
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }
        impl<T> Eq for $name<T> {}

        impl<T> fmt::Debug for $name<T> {
            /// Prints the address, not the value.
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        // SAFETY: a handle is an address. Accesses go through functions that work on whole values of plain bytes or on
        // memory that never changes, so no access from an interrupt can make an invalid value.
        unsafe impl<T> Send for $name<T> {}
        unsafe impl<T> Sync for $name<T> {}

        impl<T> $name<T> {
            #[doc(hidden)]
            pub const unsafe fn from_place(place: *mut T) -> Self {
                Self(place.cast(), PhantomData)
            }

            /// The address.
            #[inline(always)]
            pub fn address(self) -> $int {
                raw::$addr(self.0)
            }

            /// The same address with another type.
            ///
            /// # Safety
            ///
            /// As for [`new`](Self::new).
            #[inline(always)]
            pub const unsafe fn cast<U>(self) -> $name<U> {
                $name(self.0, PhantomData)
            }

            /// The place `count` values of type `T` further.
            ///
            /// # Safety
            ///
            /// As for [`new`](Self::new).
            #[inline(always)]
            pub const unsafe fn add(self, count: usize) -> Self {
                Self(self.0.wrapping_add(count * size_of::<T>()), PhantomData)
            }
        }

        impl<T, const N: usize> $name<[T; N]> {
            /// The number of elements.
            #[inline(always)]
            #[allow(clippy::len_without_is_empty, reason = "the length is part of the type")]
            pub const fn len(self) -> usize {
                N
            }

            /// Element `index`. Panics when there is none.
            #[inline(always)]
            pub fn at(self, index: usize) -> $name<T> {
                if index >= N {
                    out_of_bounds();
                }
                unsafe { self.cast::<T>().add(index) }
            }

            /// Element `index`, or `None`.
            #[inline(always)]
            pub fn get(self, index: usize) -> Option<$name<T>> {
                if index < N { Some(unsafe { self.cast::<T>().add(index) }) } else { None }
            }
        }
    };
}

// The handles are not `#[repr(transparent)]`: in `extern "C"` they would be generic pointers, which `ffi` is for.

/// A place in XDATA, the memory of `movx`.
pub struct Xdata<T>(*mut u8, PhantomData<*mut T>);

/// A place in internal RAM: `0x00` to `0x7F`, and up to `0xFF` where the chip has it. A constant address below `0x80`
/// is part of the instruction, `mov a, 0x4E`. Any other one is reached through `@r0` or `@r1`.
pub struct Idata<T>(*mut u8, PhantomData<*mut T>);

/// A place in program memory, the memory of `movc`.
///
/// The compiler may evaluate a read when it compiles the program, or do it once for several reads.
pub struct Code<T>(*mut u8, PhantomData<*mut T>);

handle!(Xdata, u16, xdata_addr);
handle!(Idata, u8, idata_addr);
handle!(Code, u16, code_addr);

macro_rules! writable {
    ($name:ident, $int:ty, $end:literal, $make:ident, $iter:ident, $read:ident, $read2:ident, $write:ident, $write2:ident) => {
        impl<T> $name<T> {
            /// The place at `address`. Does not compile for a constant that reaches beyond the end of the memory.
            ///
            /// # Safety
            ///
            /// Nothing the compiler placed may be there: no variable, no stack, no register it keeps in RAM. If a
            /// peripheral is there, no access may break what Rust relies on.
            #[inline(always)]
            pub const unsafe fn new(address: $int) -> Self {
                assert!(address as u32 + size_of::<T>() as u32 <= $end, "reaches beyond the end of the memory");
                Self(raw::$make(address), PhantomData)
            }
        }

        impl<T: Plain> $name<T> {
            /// Reads the value: volatile, from the lowest address to the highest, each byte once.
            #[inline(always)]
            pub fn read(self) -> T {
                load!(self.0, T, raw::$read, raw::$read2)
            }

            /// Writes the value: volatile, from the lowest address to the highest, each byte once.
            #[inline(always)]
            pub fn write(self, value: T) {
                store!(self.0, value, T, raw::$write, raw::$write2)
            }

            /// Reads the value and writes what `f` makes of it. A change that an interrupt makes in between is lost.
            #[inline(always)]
            pub fn modify(self, f: impl FnOnce(T) -> T) {
                self.write(f(self.read()));
            }
        }

        impl<T, const N: usize> $name<[T; N]> {
            /// The places of the elements, in order.
            #[inline(always)]
            pub fn iter(self) -> $iter<T> {
                $iter { first: unsafe { self.cast() }, index: 0, len: N }
            }
        }

        impl<T, const N: usize> IntoIterator for $name<[T; N]> {
            type Item = $name<T>;
            type IntoIter = $iter<T>;
            #[inline(always)]
            fn into_iter(self) -> $iter<T> {
                self.iter()
            }
        }

        #[doc = concat!("The places of the elements of an array in [`", stringify!($name), "`].")]
        pub struct $iter<T> {
            first: $name<T>,
            // Not the next address and the last one: loops over several arrays share one index.
            index: usize,
            len: usize,
        }

        impl<T> Iterator for $iter<T> {
            type Item = $name<T>;
            // Always inline: otherwise the iterator lives in memory.
            #[inline(always)]
            fn next(&mut self) -> Option<$name<T>> {
                if self.index == self.len {
                    return None;
                }
                let item = unsafe { self.first.add(self.index) };
                self.index += 1;
                Some(item)
            }
        }
    };
}

writable!(Xdata, u16, 0x1_0000, xdata, XdataIter, xdata_read, xdata_read2, xdata_write, xdata_write2);
writable!(Idata, u8, 0x100, idata, IdataIter, idata_read, idata_read2, idata_write, idata_write2);

impl<T> Code<T> {
    /// The place at `address`. Does not compile for a constant that reaches beyond the end of the memory.
    ///
    /// # Safety
    ///
    /// The program memory must hold a valid value of type `T` there.
    #[inline(always)]
    pub const unsafe fn new(address: u16) -> Self {
        assert!(address as u32 + size_of::<T>() as u32 <= 0x1_0000, "reaches beyond the end of the memory");
        Self(raw::code(address), PhantomData)
    }
}

impl<T: Copy> Code<T> {
    /// Reads the value.
    #[inline(always)]
    pub fn read(self) -> T {
        load!(self.0, T, raw::code_read, raw::code_read2)
    }
}

impl<T: Copy, const N: usize> Code<[T; N]> {
    /// The elements, in order. Unlike [`Xdata::iter`] this gives the values, because there is nothing else to do with a
    /// place in program memory than to read it.
    #[inline(always)]
    pub fn iter(self) -> CodeIter<T> {
        CodeIter { first: unsafe { self.cast() }, index: 0, len: N }
    }
}

impl<T: Copy, const N: usize> IntoIterator for Code<[T; N]> {
    type Item = T;
    type IntoIter = CodeIter<T>;
    #[inline(always)]
    fn into_iter(self) -> CodeIter<T> {
        self.iter()
    }
}

/// The elements of an array in [`Code`].
pub struct CodeIter<T> {
    first: Code<T>,
    index: usize,
    len: usize,
}

impl<T: Copy> Iterator for CodeIter<T> {
    type Item = T;
    #[inline(always)]
    fn next(&mut self) -> Option<T> {
        if self.index == self.len {
            return None;
        }
        let item = unsafe { self.first.add(self.index) };
        self.index += 1;
        Some(item.read())
    }
}

/// Puts variables into internal RAM or XDATA and tables into program memory. It knows the names of the memories without
/// `use`.
///
/// ```
/// mcs51::place! {
///     static FRAME: Xdata<[u8; 512]>;
///     static LEVEL: Xdata<u16> = 512;
///     pub static RETRIES: Idata<u8>;
///     static BRIGHTNESS: Idata<u8> = 8;
///     static PERIODS: Code<[u16; 3]> = [4545, 4290, 4049];
/// }
///
/// RETRIES.modify(|n| n + 1);
/// let period: u16 = PERIODS.at(1).read();
/// ```
///
/// Each name becomes a constant handle. The type of the handle picks the memory. A variable without a value is cleared
/// by the start-up code and takes no program memory; one with a value takes its size there, even if the value is zero.
///
/// There is no reference to such a variable, so it cannot reach code that expects ordinary RAM. The contents must be
/// [`Plain`](crate::mem::Plain), and [`Code`](crate::Code) needs a value:
///
/// ```compile_fail,E0277
/// mcs51::place! { static FLAG: Xdata<bool> = false; }
/// ```
/// ```compile_fail
/// mcs51::place! { static TABLE: Code<[u8; 4]>; }
/// ```
#[macro_export]
macro_rules! place {
    () => {};
    ($(#[$meta:meta])* $vis:vis static $name:ident: Xdata<$t:ty>; $($rest:tt)*) => {
        $crate::__place!([$(#[$meta])* $vis] $name Xdata $t, ".mcs51.xdata.bss", $crate::mem::Place::zeroed());
        $crate::place!($($rest)*);
    };
    ($(#[$meta:meta])* $vis:vis static $name:ident: Xdata<$t:ty> = $value:expr; $($rest:tt)*) => {
        $crate::__place!([$(#[$meta])* $vis] $name Xdata $t, ".mcs51.xdata.init", $crate::mem::Place::new($value));
        $crate::place!($($rest)*);
    };
    ($(#[$meta:meta])* $vis:vis static $name:ident: Idata<$t:ty>; $($rest:tt)*) => {
        $crate::__place!([$(#[$meta])* $vis] $name Idata $t, ".mcs51.data2.bss", $crate::mem::Place::zeroed());
        $crate::place!($($rest)*);
    };
    ($(#[$meta:meta])* $vis:vis static $name:ident: Idata<$t:ty> = $value:expr; $($rest:tt)*) => {
        $crate::__place!([$(#[$meta])* $vis] $name Idata $t, ".mcs51.data2.init", $crate::mem::Place::new($value));
        $crate::place!($($rest)*);
    };
    ($(#[$meta:meta])* $vis:vis static $name:ident: Code<$t:ty> = $value:expr; $($rest:tt)*) => {
        $crate::__place!([$(#[$meta])* $vis] $name Code $t, ".mcs51.code.rodata", $crate::mem::Table::new($value));
        $crate::place!($($rest)*);
    };
    ($(#[$meta:meta])* $vis:vis static $name:ident: Code<$t:ty>; $($rest:tt)*) => {
        ::core::compile_error!("a table in program memory needs a value");
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __place {
    ([$($item:tt)*] $name:ident $handle:ident $t:ty, $section:literal, $value:expr) => {
        $($item)* const $name: $crate::$handle<$t> = {
            #[cfg_attr(target_arch = "mcs51", unsafe(link_section = $section))]
            static PLACE: $crate::__place!(@$handle $t) = $value;
            // SAFETY: the static is in the memory of the handle, and nothing else can name it.
            unsafe { $crate::$handle::from_place((&raw const PLACE).cast_mut().cast()) }
        };
    };
    (@Code $t:ty) => { $crate::mem::Table<$t> };
    (@$handle:ident $t:ty) => { $crate::mem::Place<$t> };
}

/// What `place!` makes in RAM.
#[doc(hidden)]
#[repr(transparent)]
pub struct Place<T>(UnsafeCell<MaybeUninit<T>>);

// SAFETY: only the handle reaches the contents.
unsafe impl<T> Sync for Place<T> {}

impl<T: Plain> Place<T> {
    pub const fn new(value: T) -> Self {
        Self(UnsafeCell::new(MaybeUninit::new(value)))
    }
    pub const fn zeroed() -> Self {
        Self(UnsafeCell::new(MaybeUninit::zeroed()))
    }
}

/// What `place!` makes in program memory. `Copy` keeps out types that can change behind a shared reference.
#[doc(hidden)]
#[repr(transparent)]
pub struct Table<T>(T);

// SAFETY: it never changes, and the handle only hands out copies.
unsafe impl<T: Copy> Sync for Table<T> {}

impl<T: Copy> Table<T> {
    pub const fn new(value: T) -> Self {
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// Has none of the traits.
    #[derive(Clone, Copy)]
    struct Opaque;

    #[derive(Debug, PartialEq, Eq)]
    struct Device {
        buffer: Xdata<Opaque>,
        flags: Idata<Opaque>,
        table: Code<Opaque>,
    }

    fn device(at: u8) -> Device {
        unsafe { Device { buffer: Xdata::new(at as u16), flags: Idata::new(at), table: Code::new(at as u16) } }
    }

    #[test]
    fn a_structure_of_handles_derives_the_traits() {
        let text = |at| std::format!("{:?}", device(at));
        assert!(device(5) == device(5) && device(5) != device(6));
        assert_eq!(text(5), text(5));
        assert_ne!(text(5), text(6));
    }

    #[test]
    fn an_iterator_gives_every_element_once() {
        crate::place! { static A: Xdata<[u16; 3]>; static B: Idata<[u8; 0]>; static C: Code<[u16; 3]> = [4, 5, 6]; }
        assert!(A.iter().eq([A.at(0), A.at(1), A.at(2)]));
        assert_eq!(B.iter().count(), 0);
        assert!(C.iter().eq([4, 5, 6]));

        let mut places = A.iter();
        assert_eq!(places.by_ref().count(), 3);
        assert_eq!(places.next(), None);

        const NOTHING: Xdata<[[u8; 0]; 3]> = unsafe { Xdata::new(0) };
        assert_eq!(NOTHING.iter().count(), 3);
        const PAGE: Idata<[u8; 256]> = unsafe { Idata::new(0) };
        assert!(PAGE.iter().map(Idata::address).eq(0..=255));
    }

    #[test]
    fn placed_variables_compare_and_print() {
        crate::place! { static A: Xdata<u8>; static B: Xdata<u8>; }
        assert_eq!(A, A);
        assert_ne!(A, B);
        assert!(std::format!("{A:?}").starts_with("0x"));
    }
}
