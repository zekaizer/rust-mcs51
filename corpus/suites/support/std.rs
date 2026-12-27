//! Stand-in for `std`: `core`, the macros of `std` without formatting, and an entry point that reports how the run ended.
//!
//! The reports: 'E' reached the end, 'A' an assertion or panic!() of the test with its line, 'P' a panic inside `core`,
//! 'X' process::exit with its code. On the host they go to standard output.
#![no_std]
#![feature(lang_items, prelude_import, core_intrinsics, concat_bytes, const_format_args, log_syntax, trace_macros)]
#![feature(cfg_accessible, cfg_eval, derive_const, type_ascription, deref_patterns, pattern_type_macro)]
#![feature(panic_internals, decl_macro, const_eval_select, rustc_attrs)]
#![allow(internal_features, unused_imports, ambiguous_glob_reexports, hidden_glob_reexports, unused_features)]

pub use core::*;

/// The run ends in support/external.ll on the 8051 and in support/interpret.ll in the interpreter of LLVM.
#[cfg(target_arch = "mcs51")]
mod run {
    unsafe extern "Rust" {
        safe fn __external_assert(line: u16) -> !;
        safe fn __external_panic() -> !;
        safe fn __external_exit(code: u16) -> !;
    }
    #[inline(never)]
    #[cold]
    pub fn assertion(line: u16) -> ! {
        __external_assert(line)
    }
    pub fn exit(code: i32) -> ! {
        __external_exit(code as u16)
    }
    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        __external_panic()
    }
    pub fn end() {}
}

#[cfg(not(target_arch = "mcs51"))]
mod run {
    #[link(name = "c")]
    unsafe extern "C" {
        fn _exit(code: i32) -> !;
        fn dprintf(fd: i32, format: *const u8, ...) -> i32;
    }
    fn stop(state: u8, code: i32) -> ! {
        unsafe {
            dprintf(1, c"%c %d\n".as_ptr().cast(), state as i32, code);
            _exit(0)
        }
    }
    pub fn assertion(line: u16) -> ! {
        stop(b'A', line as i32)
    }
    pub fn exit(code: i32) -> ! {
        stop(b'X', code)
    }
    #[panic_handler]
    fn panic(i: &core::panic::PanicInfo) -> ! {
        stop(b'P', i.location().map_or(0, |l| l.line() as i32))
    }
    /// core of the host was built to unwind and names it.
    #[unsafe(no_mangle)]
    extern "C" fn rust_eh_personality() {}
    #[unsafe(no_mangle)]
    pub extern "C" fn external_end() {
        end()
    }
    pub fn end() {
        stop(b'E', 0)
    }
}

#[doc(hidden)]
#[inline(always)]
pub const fn __fail(line: u32) -> ! {
    const fn at_compile_time(_: u16) -> ! {
        core::panicking::panic("assertion failed")
    }
    core::intrinsics::const_eval_select((line as u16,), at_compile_time, run::assertion)
}

pub mod process {
    pub fn exit(code: i32) -> ! {
        super::run::exit(code)
    }
    pub fn abort() -> ! {
        super::run::exit(134)
    }
    pub struct ExitCode(u8);
    impl ExitCode {
        pub const SUCCESS: ExitCode = ExitCode(0);
        pub const FAILURE: ExitCode = ExitCode(1);
    }
    #[lang = "termination"]
    pub trait Termination {
        fn report(self) -> ExitCode;
    }
    impl Termination for () {
        fn report(self) -> ExitCode {
            ExitCode::SUCCESS
        }
    }
    impl Termination for ! {
        fn report(self) -> ExitCode {
            self
        }
    }
    impl Termination for ExitCode {
        fn report(self) -> ExitCode {
            self
        }
    }
    impl<T: Termination, E> Termination for Result<T, E> {
        fn report(self) -> ExitCode {
            match self {
                Ok(v) => v.report(),
                Err(_) => ExitCode::FAILURE,
            }
        }
    }
    #[lang = "start"]
    fn lang_start<T: Termination + 'static>(main: fn() -> T, _: isize, _: *const *const u8, _: u8) -> isize {
        let c = main().report().0;
        if c != 0 {
            exit(c as i32)
        }
        super::run::end();
        0
    }
}

#[macro_export]
macro_rules! panic {
    ($($arg:tt)*) => { $crate::__fail(::core::line!()) };
}
#[macro_export]
macro_rules! unreachable {
    ($($arg:tt)*) => { $crate::__fail(::core::line!()) };
}
#[macro_export]
macro_rules! unimplemented {
    ($($arg:tt)*) => { $crate::__fail(::core::line!()) };
}
#[macro_export]
macro_rules! todo {
    ($($arg:tt)*) => { $crate::__fail(::core::line!()) };
}
#[macro_export]
macro_rules! assert {
    ($c:expr $(, $($arg:tt)*)?) => { if $c {} else { $crate::__fail(::core::line!()) } };
}
#[macro_export]
macro_rules! assert_eq {
    ($l:expr, $r:expr $(, $($arg:tt)*)?) => {
        match (&$l, &$r) { (l, r) => if !(*l == *r) { $crate::__fail(::core::line!()) } }
    };
}
#[macro_export]
macro_rules! assert_ne {
    ($l:expr, $r:expr $(, $($arg:tt)*)?) => {
        match (&$l, &$r) { (l, r) => if *l == *r { $crate::__fail(::core::line!()) } }
    };
}
#[macro_export]
macro_rules! debug_assert { ($($arg:tt)*) => { $crate::assert!($($arg)*) }; }
#[macro_export]
macro_rules! debug_assert_eq { ($($arg:tt)*) => { $crate::assert_eq!($($arg)*) }; }
#[macro_export]
macro_rules! debug_assert_ne { ($($arg:tt)*) => { $crate::assert_ne!($($arg)*) }; }
#[doc(hidden)]
#[macro_export]
macro_rules! __print {
    () => {};
    // The values are borrowed, so that the program still evaluates them; nothing is formatted.
    ($f:expr $(,)?) => { { let _ = $f; } };
    ($f:expr, $($n:ident = $v:expr),+ $(,)?) => { { $( let _ = &$v; )+ } };
    ($f:expr, $($v:expr),+ $(,)?) => { { $( let _ = &$v; )+ } };
    ($($arg:tt)*) => {};
}
#[macro_export]
macro_rules! print { ($($arg:tt)*) => { $crate::__print!($($arg)*) }; }
#[macro_export]
macro_rules! println { ($($arg:tt)*) => { $crate::__print!($($arg)*) }; }
#[macro_export]
macro_rules! eprint { ($($arg:tt)*) => { $crate::__print!($($arg)*) }; }
#[macro_export]
macro_rules! eprintln { ($($arg:tt)*) => { $crate::__print!($($arg)*) }; }
#[macro_export]
macro_rules! dbg {
    () => {};
    ($v:expr $(,)?) => { $v };
    ($($v:expr),+ $(,)?) => { ($($v),+,) };
}

pub mod prelude {
    pub mod v1 {
        pub use core::prelude::v1::*;
        pub use crate::{
            assert, assert_eq, assert_ne, dbg, debug_assert, debug_assert_eq, debug_assert_ne, eprint, eprintln, print,
            println, todo, unimplemented, unreachable,
        };
        mod macros_only {
            mod panic {}
            pub use crate::*;
        }
        pub use macros_only::panic;
        pub use external_test_macros::test;
    }
    macro_rules! editions {
        ($($e:ident)*) => { $( pub mod $e {
            pub use core::prelude::$e::*;
            pub use super::v1::*;
            pub use super::v1::{
                assert, assert_eq, assert_ne, dbg, debug_assert, debug_assert_eq, debug_assert_ne, eprint, eprintln, panic,
                print, println, test, todo, unimplemented, unreachable,
            };
        } )* };
    }
    editions!(rust_2015 rust_2018 rust_2021 rust_2024);
}
