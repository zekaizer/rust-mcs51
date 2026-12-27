// Address 0 is the reset vector. No program may get there because a function is missing.
// REJECT: --cfg strong => undefined symbol: _missing
// REJECT: --cfg strong -Copt-level=0 -Cdebuginfo=2 => undefined symbol: _missing
// RUN: --cfg hook => 07 07
// RUN: --cfg hook -Copt-level=0 -Cdebuginfo=2 => 07 07
#![no_std]
#![no_main]
#![cfg_attr(hook, feature(linkage))]
use io::*;

#[cfg(strong)]
unsafe extern "C" {
    fn missing();
}

// A weak symbol whose address the program looks at.
#[cfg(hook)]
unsafe extern "C" {
    #[linkage = "extern_weak"]
    static missing: Option<unsafe extern "C" fn()>;
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    #[cfg(strong)]
    unsafe { missing() }
    #[cfg(hook)]
    if let Some(f) = unsafe { missing } { unsafe { f() } }
    put(7);
}
