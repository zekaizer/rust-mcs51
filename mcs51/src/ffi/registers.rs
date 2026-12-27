use crate::raw;
use core::mem::MaybeUninit;

/// The values that a function takes in registers of its own choice, as those in the ROM of many chips do.
///
/// Each register is set by its name; one that is not set takes no instruction. [`call`](Self::call) calls the function
/// at an address:
///
/// ```no_run
/// use mcs51::ffi::Registers;
///
/// /// Writes a byte to the flash memory. False if that failed.
/// fn program(address: u16, byte: u8) -> bool {
///     /// From the data sheet: the clock in MHz in R0, and the number of the function in R1.
///     const PROGRAM: Registers = Registers::new().r0(12).r1(2);
///     // SAFETY: from the data sheet. The function changes nothing but the flash memory and the registers.
///     let returned = unsafe { PROGRAM.dptr(address).a(byte).call::<0xFFF0>() };
///     returned.a() == 0
/// }
/// ```
///
/// C51 of Keil passes the first argument in R7, R6 and R7, or R4 to R7, the highest byte in the lowest register, and the
/// result as well. A generic pointer is in R3, R2 and R1. Functions of SDCC need none of this: they are `extern "C"`.
///
/// ```no_run
/// use mcs51::ffi::Registers;
///
/// /// `unsigned int divide(unsigned int a, unsigned int b)`
/// fn divide(a: u16, b: u16) -> u16 {
///     let ([r6, r7], [r4, r5]) = (a.to_be_bytes(), b.to_be_bytes());
///     // SAFETY: from the listing of the ROM.
///     unsafe { Registers::new().r6(r6).r7(r7).r4(r4).r5(r5).call::<0x2030>() }.u16()
/// }
/// ```
#[derive(Clone, Copy)]
#[must_use = "`call` calls the function"]
pub struct Registers {
    values: raw::Registers,
    r1: Option<u8>,
}

macro_rules! set {
    ($($(#[$meta:meta])* $register:ident: $type:ty)*) => { $(
        $(#[$meta])*
        #[inline(always)]
        pub const fn $register(mut self, value: $type) -> Self {
            self.values.$register = MaybeUninit::new(value);
            self
        }
    )* };
}

impl Registers {
    /// Sets no register.
    #[inline(always)]
    pub const fn new() -> Self {
        const NO: MaybeUninit<u8> = MaybeUninit::uninit();
        let dptr = MaybeUninit::uninit();
        let values = raw::Registers { dptr, a: NO, b: NO, r0: NO, r2: NO, r3: NO, r4: NO, r5: NO, r6: NO, r7: NO };
        Self { values, r1: None }
    }

    set! {
        /// Sets the accumulator.
        a: u8
        /// Sets B.
        b: u8
        /// Sets DPTR, the high byte in DPH.
        dptr: u16
        /// Sets R0.
        r0: u8
    }

    /// Sets R1.
    #[inline(always)]
    pub const fn r1(mut self, value: u8) -> Self {
        self.r1 = Some(value);
        self
    }

    set! {
        /// Sets R2.
        r2: u8
        /// Sets R3.
        r3: u8
        /// Sets R4.
        r4: u8
        /// Sets R5.
        r5: u8
        /// Sets R6.
        r6: u8
        /// Sets R7.
        r7: u8
    }

    /// Calls the function at `ADDRESS`. A register that is not set holds any value.
    ///
    /// # Safety
    ///
    /// - A function starts at `ADDRESS`, in the memory where the processor reads instructions at that time, and returns
    ///   with `ret`.
    /// - It may change every register, but leaves the bank of R0 to R7 as it was, and SP.
    /// - It writes to no memory that the profile gives to the program, where the virtual registers, the variables and the
    ///   stack are, except through a pointer that it gets for that.
    /// - The stack has room for it. The linker knows nothing about the function, so `[stack.outside]` in the profile lists
    ///   what it needs, or `[stack] size` how much is enough for the whole program.
    ///
    /// # Panics
    ///
    /// On other machines than the 8051.
    #[inline(always)]
    pub unsafe fn call<const ADDRESS: u16>(self) -> Returned {
        let mut returned = Self::new().values;
        unsafe { raw::call(&mut returned, ADDRESS, &self.values, self.r1.is_some(), self.r1.unwrap_or(0)) };
        Returned(returned)
    }
}

impl Default for Registers {
    /// Sets no register.
    fn default() -> Self {
        Self::new()
    }
}

/// What a function that was called with [`Registers`] has left in them.
///
/// A register that nobody reads takes no instruction. There is no R1, which the compiler itself needs right after the
/// call:
///
/// ```compile_fail,E0599
/// # use mcs51::ffi::Registers;
/// let r1 = unsafe { Registers::new().call::<0x2030>() }.r1();
/// ```
#[derive(Clone, Copy)]
pub struct Returned(raw::Registers);

macro_rules! get {
    ($($(#[$meta:meta])* $register:ident: $type:ty)*) => { $(
        $(#[$meta])*
        #[inline(always)]
        pub const fn $register(self) -> $type {
            // SAFETY: the call sets every value.
            unsafe { self.0.$register.assume_init() }
        }
    )* };
}

impl Returned {
    get! {
        /// The accumulator.
        a: u8
        /// B.
        b: u8
        /// DPTR.
        dptr: u16
        /// R0.
        r0: u8
        /// R2.
        r2: u8
        /// R3.
        r3: u8
        /// R4.
        r4: u8
        /// R5.
        r5: u8
        /// R6.
        r6: u8
        /// R7.
        r7: u8
    }

    /// A byte as C51 returns it, in R7.
    #[inline(always)]
    pub const fn u8(self) -> u8 {
        self.r7()
    }

    /// A word as C51 returns it, in R6 and R7, the high byte in R6.
    #[inline(always)]
    pub const fn u16(self) -> u16 {
        u16::from_be_bytes([self.r6(), self.r7()])
    }

    /// 32 bits as C51 returns them, in R4 to R7, the highest byte in R4.
    #[inline(always)]
    pub const fn u32(self) -> u32 {
        u32::from_be_bytes([self.r4(), self.r5(), self.r6(), self.r7()])
    }
}
