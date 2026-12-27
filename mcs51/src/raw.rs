//! The instructions behind this crate. For the 8051 they are functions in LLVM IR that come with every image
//! (`rt/mcs51/intrinsics.ll`) and vanish when linking. On other machines, where unit tests run, arrays stand in for the
//! memories.
//!
//! An argument named `const_*` is part of an instruction: it must be a constant when the program is linked.

use core::mem::MaybeUninit;

pub use imp::*;

/// The registers of a function that `call` calls: `%registers` in `intrinsics.ll`.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Registers {
    pub dptr: MaybeUninit<u16>,
    pub a: MaybeUninit<u8>,
    pub b: MaybeUninit<u8>,
    pub r0: MaybeUninit<u8>,
    pub r2: MaybeUninit<u8>,
    pub r3: MaybeUninit<u8>,
    pub r4: MaybeUninit<u8>,
    pub r5: MaybeUninit<u8>,
    pub r6: MaybeUninit<u8>,
    pub r7: MaybeUninit<u8>,
}

#[inline(always)]
pub unsafe fn idata_read2(p: *mut u8) -> [u8; 2] {
    unsafe { [idata_read(p), idata_read(p.wrapping_add(1))] }
}

#[inline(always)]
pub unsafe fn idata_write2(p: *mut u8, v: [u8; 2]) {
    unsafe {
        idata_write(p, v[0]);
        idata_write(p.wrapping_add(1), v[1]);
    }
}

#[inline(always)]
pub unsafe fn code_read2(p: *mut u8) -> [u8; 2] {
    unsafe { [code_read(p), code_read(p.wrapping_add(1))] }
}

#[cfg(target_arch = "mcs51")]
mod imp {
    use super::Registers;
    use crate::task::First;
    use core::ptr::without_provenance_mut;

    // `extern "C"` is the convention of SDCC. These have ours, which that of Rust is.
    unsafe extern "Rust" {
        #[link_name = "__mcs51_sfr_read"]
        pub safe fn sfr_read(const_addr: u8) -> u8;
        #[link_name = "__mcs51_sfr_write"]
        pub fn sfr_write(const_addr: u8, v: u8);
        #[link_name = "__mcs51_sfr_or"]
        pub fn sfr_or(const_addr: u8, v: u8);
        #[link_name = "__mcs51_sfr_and"]
        pub fn sfr_and(const_addr: u8, v: u8);
        #[link_name = "__mcs51_sfr_xor"]
        pub fn sfr_xor(const_addr: u8, v: u8);

        #[link_name = "__mcs51_bit_read"]
        pub safe fn bit_read(const_bit: u8) -> bool;
        #[link_name = "__mcs51_bit_write"]
        pub fn bit_write(const_bit: u8, v: bool);
        #[link_name = "__mcs51_bit_cpl"]
        pub fn bit_cpl(const_bit: u8);
        #[link_name = "__mcs51_bit_take"]
        pub fn bit_take(const_bit: u8) -> bool;

        #[link_name = "__mcs51_irq_disable"]
        pub safe fn irq_disable();
        #[link_name = "__mcs51_irq_enable"]
        pub fn irq_enable();
        #[cfg(feature = "critical-section")]
        #[link_name = "__mcs51_irq_save"]
        pub safe fn irq_save() -> bool;
        #[cfg(feature = "critical-section")]
        #[link_name = "__mcs51_irq_restore"]
        pub fn irq_restore(on: bool);

        #[cfg(feature = "critical-section")]
        #[link_name = "__mcs51_irq_enable_idle"]
        pub fn irq_enable_idle();

        #[link_name = "__mcs51_nop"]
        pub safe fn nop();
        #[link_name = "__mcs51_delay8"]
        pub safe fn delay8(const_n: u8);
        #[link_name = "__mcs51_delay16"]
        pub safe fn delay16(const_lo: u8, const_hi: u8);
        #[link_name = "__mcs51_delay24"]
        pub safe fn delay24(const_lo: u8, const_mid: u8, const_hi: u8);

        #[link_name = "__mcs51_task_start"]
        pub fn task_start(const_sp: *mut u8, const_stack: unsafe fn(), const_first: First);
        #[link_name = "__mcs51_task_switch"]
        pub fn task_switch(sp: u8) -> u8;

        /// Sets all of `returned`. R1 gets `r1` if `has_r1`.
        #[link_name = "__mcs51_call"]
        pub fn call(returned: *mut Registers, const_address: u16, values: *const Registers, has_r1: bool, r1: u8);

        #[link_name = "__mcs51_direct_read"]
        pub fn direct_read(const_p: *mut u8) -> u8;
        #[link_name = "__mcs51_direct_write"]
        pub fn direct_write(const_p: *mut u8, v: u8);
        fn __mcs51_idata_read(a: u8) -> u8;
        fn __mcs51_idata_write(a: u8, v: u8);
        fn __mcs51_xdata_read(a: u16) -> u8;
        fn __mcs51_xdata_write(a: u16, v: u8);
        fn __mcs51_xdata_read16(a: u16) -> u16;
        fn __mcs51_xdata_write16(a: u16, v: u16);
        fn __mcs51_code_read(a: *const u8) -> u8;

        // These are not in `intrinsics.ll`: the linker answers them when it knows where each object is. An address is an
        // error if the pointer leads to another memory. C may write there from then on.
        #[link_name = "__mcs51_sdcc_xdata_address"]
        pub safe fn sdcc_xdata_address(p: *const ()) -> u16;
        #[link_name = "__mcs51_sdcc_idata_address"]
        pub safe fn sdcc_idata_address(p: *const ()) -> u16;
        #[link_name = "__mcs51_sdcc_code_address"]
        pub safe fn sdcc_code_address(p: *const ()) -> u16;
        /// The byte of a generic pointer in SDCC that names the memory.
        #[link_name = "__mcs51_sdcc_memory_tag"]
        pub safe fn sdcc_memory_tag(p: *const ()) -> u8;
        /// A pointer that comes from C, to the memory of references.
        #[link_name = "__mcs51_sdcc_ram_pointer"]
        pub safe fn sdcc_ram_pointer(address: u16) -> *mut ();
    }

    // An address in one of the memories is kept as a pointer, so that a constant can name a `static` whose address
    // only the linker knows. No such pointer is dereferenced.

    pub const fn idata(addr: u8) -> *mut u8 {
        without_provenance_mut(addr as usize)
    }
    pub const fn xdata(addr: u16) -> *mut u8 {
        without_provenance_mut(addr as usize)
    }
    pub const fn code(addr: u16) -> *mut u8 {
        without_provenance_mut(addr as usize)
    }

    #[inline(always)]
    pub fn idata_addr(p: *mut u8) -> u8 {
        p.addr() as u8
    }
    #[inline(always)]
    pub fn xdata_addr(p: *mut u8) -> u16 {
        p.addr() as u16
    }
    #[inline(always)]
    pub fn code_addr(p: *mut u8) -> u16 {
        p.addr() as u16
    }

    #[inline(always)]
    pub unsafe fn idata_read(p: *mut u8) -> u8 {
        unsafe { __mcs51_idata_read(idata_addr(p)) }
    }
    #[inline(always)]
    pub unsafe fn idata_write(p: *mut u8, v: u8) {
        unsafe { __mcs51_idata_write(idata_addr(p), v) }
    }
    #[inline(always)]
    pub unsafe fn xdata_read(p: *mut u8) -> u8 {
        unsafe { __mcs51_xdata_read(xdata_addr(p)) }
    }
    #[inline(always)]
    pub unsafe fn xdata_write(p: *mut u8, v: u8) {
        unsafe { __mcs51_xdata_write(xdata_addr(p), v) }
    }
    #[inline(always)]
    pub unsafe fn xdata_read2(p: *mut u8) -> [u8; 2] {
        unsafe { __mcs51_xdata_read16(xdata_addr(p)) }.to_le_bytes()
    }
    #[inline(always)]
    pub unsafe fn xdata_write2(p: *mut u8, v: [u8; 2]) {
        unsafe { __mcs51_xdata_write16(xdata_addr(p), u16::from_le_bytes(v)) }
    }
    #[inline(always)]
    pub unsafe fn code_read(p: *mut u8) -> u8 {
        unsafe { __mcs51_code_read(p) }
    }
}

/// The memories of a simulated chip. They are shared by all threads of a test program and start as zeros. A place made
/// with `place!` lives in the memory of the host.
#[cfg(not(target_arch = "mcs51"))]
#[allow(clippy::missing_safety_doc, reason = "the contracts are those of the types that call these functions")]
mod imp {
    use super::Registers;
    use crate::task::First;
    use core::sync::atomic::{AtomicU8, Ordering::SeqCst};

    static mut IDATA: [u8; 0x100] = [0; 0x100];
    static mut XDATA: [u8; 0x1_0000] = [0; 0x1_0000];
    static mut CODE: [u8; 0x1_0000] = [0; 0x1_0000];
    static SFR: [AtomicU8; 0x100] = [const { AtomicU8::new(0) }; 0x100];

    pub fn sfr_read(addr: u8) -> u8 {
        SFR[addr as usize].load(SeqCst)
    }
    pub unsafe fn sfr_write(addr: u8, v: u8) {
        SFR[addr as usize].store(v, SeqCst)
    }
    pub unsafe fn sfr_or(addr: u8, v: u8) {
        SFR[addr as usize].fetch_or(v, SeqCst);
    }
    pub unsafe fn sfr_and(addr: u8, v: u8) {
        SFR[addr as usize].fetch_and(v, SeqCst);
    }
    pub unsafe fn sfr_xor(addr: u8, v: u8) {
        SFR[addr as usize].fetch_xor(v, SeqCst);
    }

    /// The byte and the mask of a bit address. Bits of internal RAM are kept in `SFR[0x20..0x30]`, apart from `IDATA`.
    fn bit(bit: u8) -> (&'static AtomicU8, u8) {
        let byte = if bit < 0x80 { 0x20 + bit / 8 } else { bit & !7 };
        (&SFR[byte as usize], 1 << (bit % 8))
    }
    pub fn bit_read(b: u8) -> bool {
        let (byte, mask) = bit(b);
        byte.load(SeqCst) & mask != 0
    }
    pub unsafe fn bit_write(b: u8, v: bool) {
        let (byte, mask) = bit(b);
        if v {
            byte.fetch_or(mask, SeqCst);
        } else {
            byte.fetch_and(!mask, SeqCst);
        }
    }
    pub unsafe fn bit_cpl(b: u8) {
        let (byte, mask) = bit(b);
        byte.fetch_xor(mask, SeqCst);
    }
    pub unsafe fn bit_take(b: u8) -> bool {
        let (byte, mask) = bit(b);
        byte.fetch_and(!mask, SeqCst) & mask != 0
    }

    pub fn irq_disable() {
        unsafe { bit_write(0xaf, false) }
    }
    pub unsafe fn irq_enable() {
        unsafe { bit_write(0xaf, true) }
    }

    #[cfg(feature = "critical-section")]
    pub unsafe fn irq_enable_idle() {
        unsafe {
            irq_enable();
            sfr_or(0x87, 1);
        }
    }

    pub unsafe fn task_start(_: *mut u8, _: unsafe fn(), _: First) {}
    pub unsafe fn task_switch(_: u8) -> u8 {
        panic!("tasks run on the 8051 only")
    }
    pub unsafe fn call(_: *mut Registers, _: u16, _: *const Registers, _: bool, _: u8) {
        panic!("a function at an address is on the 8051 only")
    }
    pub unsafe fn direct_read(p: *mut u8) -> u8 {
        unsafe { p.read_volatile() }
    }
    pub unsafe fn direct_write(p: *mut u8, v: u8) {
        unsafe { p.write_volatile(v) }
    }

    pub fn nop() {}
    pub fn delay8(_: u8) {}
    pub fn delay16(_: u8, _: u8) {}
    pub fn delay24(_: u8, _: u8, _: u8) {}

    pub const fn idata(addr: u8) -> *mut u8 {
        (&raw mut IDATA).cast::<u8>().wrapping_add(addr as usize)
    }
    pub const fn xdata(addr: u16) -> *mut u8 {
        (&raw mut XDATA).cast::<u8>().wrapping_add(addr as usize)
    }
    pub const fn code(addr: u16) -> *mut u8 {
        (&raw mut CODE).cast::<u8>().wrapping_add(addr as usize)
    }

    pub fn idata_addr(p: *mut u8) -> u8 {
        (p.addr() - idata(0).addr()) as u8
    }
    pub fn xdata_addr(p: *mut u8) -> u16 {
        (p.addr() - xdata(0).addr()) as u16
    }
    pub fn code_addr(p: *mut u8) -> u16 {
        (p.addr() - code(0).addr()) as u16
    }

    pub unsafe fn idata_read(p: *mut u8) -> u8 {
        unsafe { p.read_volatile() }
    }
    pub unsafe fn idata_write(p: *mut u8, v: u8) {
        unsafe { p.write_volatile(v) }
    }
    pub unsafe fn xdata_read(p: *mut u8) -> u8 {
        unsafe { p.read_volatile() }
    }
    pub unsafe fn xdata_write(p: *mut u8, v: u8) {
        unsafe { p.write_volatile(v) }
    }
    pub unsafe fn xdata_read2(p: *mut u8) -> [u8; 2] {
        unsafe { p.cast::<[u8; 2]>().read_volatile() }
    }
    pub unsafe fn xdata_write2(p: *mut u8, v: [u8; 2]) {
        unsafe { p.cast::<[u8; 2]>().write_volatile(v) }
    }
    pub unsafe fn code_read(p: *mut u8) -> u8 {
        unsafe { p.read_volatile() }
    }

    fn no_sdcc() -> ! {
        panic!("the memory of a pointer is known on the 8051 only")
    }
    pub fn sdcc_xdata_address(_: *const ()) -> u16 {
        no_sdcc()
    }
    pub fn sdcc_idata_address(_: *const ()) -> u16 {
        no_sdcc()
    }
    pub fn sdcc_code_address(_: *const ()) -> u16 {
        no_sdcc()
    }
    pub fn sdcc_memory_tag(_: *const ()) -> u8 {
        no_sdcc()
    }
    pub fn sdcc_ram_pointer(_: u16) -> *mut () {
        no_sdcc()
    }
}
