//! Pointers of C that name their memory, for functions and structures that SDCC compiles.
//!
//! In an `extern "C"` function, `T *` of C is an ordinary pointer or reference of Rust. A pointer that names its memory
//! is another type in C, with another size:
//!
//! | C | Rust | Bytes |
//! |---|---|---|
//! | `__xdata T *` | [`XdataPtr<T>`] | 2 |
//! | `__code T *` | [`CodePtr<T>`] | 2 |
//! | `__idata T *`, `__data T *` | [`IdataPtr<T>`] | 1 |
//! | `__pdata T *` | [`PdataPtr<T>`] | 1 |
//! | `T *` in a structure, an array, or behind another pointer | [`GenericPtr<T>`] | 3 |
//!
//! ```no_run
//! use mcs51::ffi::{CodePtr, GenericPtr, XdataPtr};
//!
//! /// ```c
//! /// struct packet { __xdata unsigned char *data; unsigned char length; const char *name; };
//! /// ```
//! #[repr(C)]
//! struct Packet {
//!     data: XdataPtr<u8>,
//!     length: u8,
//!     name: GenericPtr<u8>,
//! }
//!
//! unsafe extern "C" {
//!     /// `void send(struct packet *packet, __code const unsigned char *key);`
//!     fn send(packet: *mut Packet, key: CodePtr<u8>);
//! }
//!
//! static KEY: [u8; 4] = [1, 2, 3, 4];
//!
//! let mut data = [0u8; 16];
//! let mut packet = Packet { data: data.as_mut_ptr().into(), length: 16, name: c"first".as_ptr().cast::<u8>().into() };
//! // SAFETY: C keeps none of the pointers.
//! unsafe { send(&mut packet, KEY.as_ptr().into()) };
//! ```
//!
//! # From a pointer of Rust
//!
//! A pointer or a reference of Rust does not say which memory it leads to: a variable is in the RAM that the profile
//! names, a constant in CODE. The linker knows, so these conversions are safe, and the program does not link if the
//! memory is another one than that of the type:
//!
//! ```text
//! error: in 'main': C needs a pointer to XDATA, but this one leads to CODE: constant 'KEY'
//! ```
//!
//! Like a raw pointer, the result does not keep the variable alive. A constant or a `static` can only have
//! [`null`](XdataPtr::null), because nothing has an address before the program is linked.
//!
//! # From and to a handle
//!
//! The handles [`Xdata`], [`Idata`] and [`Code`] convert too, with any profile.
//!
//! ```
//! use mcs51::{Xdata, ffi::XdataPtr};
//!
//! /// `void fill(__xdata unsigned char *to);`
//! extern "C" fn fill(to: XdataPtr<u8>) {
//!     // SAFETY: C gives the address of a variable, or null.
//!     if let Some(to) = unsafe { to.handle() } {
//!         to.write(0xFF);
//!     }
//! }
//!
//! /// SAFETY: from the data sheet.
//! const FIFO: Xdata<[u8; 64]> = unsafe { Xdata::new(0x8000) };
//!
//! fill(FIFO.at(3).into());
//! assert_eq!(FIFO.at(3).read(), 0xFF);
//! ```
//!
//! That of another memory does not compile, and a handle itself is no type for C:
//!
//! ```compile_fail,E0277
//! use mcs51::{Idata, ffi::XdataPtr};
//! const COUNT: Idata<u8> = unsafe { Idata::new(0x40) };
//! let pointer = XdataPtr::from(COUNT);
//! ```
//! ```compile_fail
//! #![deny(improper_ctypes)] // a warning otherwise
//! unsafe extern "C" { fn fill(to: mcs51::Xdata<u8>); }
//! ```

use crate::mem::{Code, Idata, Plain, Xdata};
use crate::raw;
use core::marker::PhantomData;

macro_rules! pointer {
    ($(#[$meta:meta])* $name:ident($int:ty) = $null:expr) => {
        $(#[$meta])*
        #[repr(transparent)]
        pub struct $name<T>($int, PhantomData<fn(T) -> T>);

        impl<T> Clone for $name<T> {
            #[inline(always)]
            fn clone(&self) -> Self {
                *self
            }
        }
        impl<T> Copy for $name<T> {}

        // SAFETY: any number is an address, and using one is unsafe.
        unsafe impl<T> Plain for $name<T> {}

        impl<T> $name<T> {
            /// The null pointer of C.
            #[inline(always)]
            pub const fn null() -> Self {
                Self($null, PhantomData)
            }
        }
    };
}

pointer! {
    /// `__xdata T *`
    XdataPtr(u16) = 0
}
pointer! {
    /// `__code T *`
    CodePtr(u16) = 0
}
pointer! {
    /// `__idata T *`, and `__data T *`, which C can only use below `0x80`
    IdataPtr(u8) = 0
}
pointer! {
    /// `__pdata T *`: the low byte of an address in XDATA
    ///
    /// The high byte is the page, which C does not set: on most chips the port `P2` holds it, on others a register of
    /// their own.
    PdataPtr(u8) = 0
}
pointer! {
    /// `T *` where the compiler does not convert it: in a structure, an array, or behind another pointer
    ///
    /// It has the address and a byte that names the memory. A parameter or a result of this type is an error, because
    /// there `T *` is a pointer or a reference of Rust.
    GenericPtr([u8; 3]) = [0; 3]
}

/// The conversions between the pointer to a memory and the handle for it.
macro_rules! named {
    ($name:ident, $handle:ident, $address_of:ident, $($mutable:tt)?) => {
        impl<T> $name<T> {
            /// The place that the pointer leads to, or `None` for null.
            ///
            /// # Safety
            ///
            #[doc = concat!("As for [`", stringify!($handle), "::new`], unless the pointer is null.")]
            #[inline(always)]
            pub unsafe fn handle(self) -> Option<$handle<T>> {
                if self.0 == 0 { None } else { Some(unsafe { $handle::new(self.0) }) }
            }
        }

        impl<T> From<$handle<T>> for $name<T> {
            #[inline(always)]
            fn from(place: $handle<T>) -> Self {
                Self(place.address(), PhantomData)
            }
        }

        impl<T> From<*const T> for $name<T> {
            /// Does not link if the pointer leads to another memory.
            #[inline(always)]
            fn from(pointer: *const T) -> Self {
                Self(raw::$address_of(pointer.cast()) as _, PhantomData)
            }
        }

        $(impl<T> From<*$mutable T> for $name<T> {
            /// Does not link if the pointer leads to another memory.
            #[inline(always)]
            fn from(pointer: *$mutable T) -> Self {
                pointer.cast_const().into()
            }
        })?
    };
}
named!(XdataPtr, Xdata, sdcc_xdata_address, mut);
named!(IdataPtr, Idata, sdcc_idata_address, mut);
named!(CodePtr, Code, sdcc_code_address,);

impl<T> PdataPtr<T> {
    /// The place that the pointer leads to in the page `page`, the high byte of the address. Null is the first place of
    /// the page.
    ///
    /// # Safety
    ///
    /// As for [`Xdata::new`].
    #[inline(always)]
    pub unsafe fn handle(self, page: u8) -> Xdata<T> {
        unsafe { Xdata::new(u16::from_le_bytes([self.0, page])) }
    }
}

impl<T> From<Xdata<T>> for PdataPtr<T> {
    /// Drops the high byte of the address. The value has to lie in one page, which is set when C uses the pointer.
    #[inline(always)]
    fn from(place: Xdata<T>) -> Self {
        Self(place.address() as u8, PhantomData)
    }
}

// What the last byte of a generic pointer is in SDCC.
const XDATA: u8 = 0x00;
const IDATA: u8 = 0x40;
const CODE: u8 = 0x80;

impl<T> GenericPtr<T> {
    #[inline(always)]
    fn new(address: u16, memory: u8) -> Self {
        let [low, high] = address.to_le_bytes();
        Self([low, high, memory], PhantomData)
    }

    #[inline(always)]
    fn address(self) -> u16 {
        u16::from_le_bytes([self.0[0], self.0[1]])
    }

    /// The pointer of Rust. `None` if this one leads to a memory that such a pointer does not mean in this program,
    /// such as CODE. Null stays null.
    #[inline(always)]
    pub fn as_ptr(self) -> Option<*mut T> {
        // C does not look at the memory of a null pointer.
        let pointer = raw::sdcc_ram_pointer(self.address());
        (pointer.is_null() || raw::sdcc_memory_tag(pointer) == self.0[2]).then_some(pointer.cast())
    }

    /// The place in program memory that the pointer leads to. `None` if it leads to another memory or is null.
    ///
    /// # Safety
    ///
    /// As for [`Code::new`] if the pointer leads to program memory.
    #[inline(always)]
    pub unsafe fn code(self) -> Option<Code<T>> {
        if self.0[2] == CODE && self.address() != 0 { Some(unsafe { Code::new(self.address()) }) } else { None }
    }
}

impl<T> From<*const T> for GenericPtr<T> {
    #[inline(always)]
    fn from(pointer: *const T) -> Self {
        Self::new(pointer.expose_provenance() as u16, raw::sdcc_memory_tag(pointer.cast()))
    }
}

impl<T> From<*mut T> for GenericPtr<T> {
    #[inline(always)]
    fn from(pointer: *mut T) -> Self {
        pointer.cast_const().into()
    }
}

impl<T> From<Xdata<T>> for GenericPtr<T> {
    #[inline(always)]
    fn from(place: Xdata<T>) -> Self {
        Self::new(place.address(), XDATA)
    }
}

impl<T> From<Idata<T>> for GenericPtr<T> {
    #[inline(always)]
    fn from(place: Idata<T>) -> Self {
        Self::new(place.address() as u16, IDATA)
    }
}

impl<T> From<Code<T>> for GenericPtr<T> {
    #[inline(always)]
    fn from(place: Code<T>) -> Self {
        Self::new(place.address(), CODE)
    }
}
