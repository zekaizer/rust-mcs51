# mcs51

Firmware for the 8051 and its descendants in ordinary Rust: registers, the memories a reference does not reach,
interrupts, exact delays, text output and panics.

```rust,ignore
#![no_std]
#![no_main]

use mcs51::{delay::Delay, reg51::P1};

/// 12 MHz, 12 clocks per machine cycle
const DELAY: Delay<1_000_000> = Delay;

#[mcs51::entry]
fn main() -> ! {
    let led = P1.bit::<0>();
    loop {
        led.toggle();
        DELAY.ms(100);
    }
}
```

This is 16 bytes of code besides the start-up. `examples/` has three more programs: a timer interrupt that shares its
count with the main loop, output to the serial port, and both at once as two tasks.

## Registers

`reg51` has the registers of the 8051, `reg52` those of the 8052 as well. An access is one instruction.

```no_run
use mcs51::reg51::*;

TMOD.write(0x21);
TMOD.set_bits(0x80); // orl TMOD, #0x80: no interrupt comes in between
P1.modify(|v| v.rotate_left(1)); // reads, then writes: an interrupt can come in between
TR0.set();
while !TF0.take() {} // jbc: tests and clears at once
```

Chips have registers of their own. Only an address divisible by 8 has bits; anything else does not compile.

```
mcs51::sfr! {
    // SAFETY: from the data sheet; writing them cannot break Rust code.
    unsafe {
        /// Auxiliary register
        pub AUXR = 0x8E;
        pub P4 = 0xC0 { INT3 = 3, INT2 = 2 };
    }
}
```

Writing `IE`, `SP`, `PSW` and `EA` is `unsafe`: it can end a critical section or move the stack.

## Memories

A reference means the RAM that the profile of the chip names: XDATA, or internal RAM on a chip without XDATA. The
handles `Xdata`, `Idata` and `Code` reach the other memories and the registers of peripherals, with any profile; making
one from an address is `unsafe`, using it is not.

```
use mcs51::Xdata;

/// SAFETY: from the data sheet.
const FIFO: Xdata<[u8; 64]> = unsafe { Xdata::new(0x8000) };

mcs51::place! {
    static FRAME: Xdata<[u8; 256]>;
    static GAMMA: Code<[u8; 4]> = [0, 12, 80, 255];
}

for (to, level) in FIFO.iter().zip(GAMMA) {
    to.write(level);
}
FRAME.at(7).write(GAMMA.at(3).read());
```

`place!` knows the names of the memories without `use`. Accesses are volatile and go from the lowest address to the
highest, each byte once.

C of SDCC has pointers with the name of a memory too, such as `__xdata char *`. `ffi` has types for them, for
`extern "C"` functions and structures:

```no_run
use mcs51::ffi::XdataPtr;

unsafe extern "C" {
    /// `void send(__xdata const unsigned char *data, unsigned char length);`
    fn send(data: XdataPtr<u8>, length: u8);
}

let data = [1, 2, 3];
// SAFETY: C only reads the array.
unsafe { send(data.as_ptr().into(), 3) }; // does not link if the array is not in XDATA
```

`ffi::Registers` calls a function at an address with arguments in the registers that you name, such as one in the ROM of
the chip or one that C51 of Keil has compiled. A register that is not set, or not read afterwards, takes no instruction.
The profile needs a `[stack] size`, because the linker cannot see such a function.

```no_run
use mcs51::ffi::Registers;

/// Writes a byte to the flash memory. False if that failed.
fn program(address: u16, byte: u8) -> bool {
    let program = Registers::new().r0(12).r1(2).dptr(address).a(byte);
    // SAFETY: from the data sheet.
    let returned = unsafe { program.call::<0xFFF0>() };
    returned.a() == 0
}
```

## Interrupts

```no_run
use core::cell::Cell;
use critical_section::Mutex;
use mcs51::reg51::*;

static TICKS: Mutex<Cell<u16>> = Mutex::new(Cell::new(0));

#[mcs51::interrupt(TIMER0)]
fn tick() {
    critical_section::with(|cs| TICKS.borrow(cs).update(|n| n + 1));
}

ET0.set();
// SAFETY: not in a critical section.
unsafe { mcs51::interrupt::enable() };
```

A critical section clears `EA` and puts it back to what it was, so sections can be nested and used in handlers. A byte
that one side writes and the other reads needs none: `AtomicU8`, `AtomicI8` and `AtomicBool` have `load` and `store`.

`power::idle_until(|cs| ...)` sleeps until something that a handler does, and misses no interrupt between the check and
the sleep.

## Tasks

Two jobs that both wait can be written as if each were the only one. A task is a function with a stack of its own that
takes turns with `main`:

```no_run
#![no_main]
use mcs51::reg51::*;
use mcs51::task::Task;

#[mcs51::task]
fn echo(main: Task<echo>) -> ! {
    loop {
        until(main, || RI.take());
        SBUF.write(SBUF.read());
    }
}

#[mcs51::entry]
fn main(echo: Task<echo>) -> ! {
    // ... sets up the serial port ...
    loop {
        until(echo, || TF0.take());
        P1.toggle_bits(0x01);
    }
}

/// Lets the other side run until `done`.
#[inline(always)]
fn until(other: Task<echo>, mut done: impl FnMut() -> bool) {
    while !done() {
        // SAFETY: nothing calls this in a critical section.
        unsafe { other.switch() }
    }
}
```

The parameters of `main` are the tasks of the program. There is no scheduler: `switch` goes to the other side and
returns when that switches back. It takes 7 bytes of code; a program with tasks has 4 bytes more, and 12 for each task.
A task also needs one byte of internal RAM and its stack, with room for the interrupt handlers. The linker computes and
places the stacks. See `task` for what tasks can share, and why `until` is inlined.

`async` functions do the same on one stack, with an executor of your choice. They need no support from this crate, and
more code.

## Text, time, power, panics

- `uwriteln!(serial, "{value} = 0x{value:04x}")` writes integers, `bool` and `str` to anything that implements
  `fmt::Write`. `core::fmt` does not link once it writes a number, see `fmt`.
- `delay::cycles::<N>()` takes exactly `N` machine cycles. `Delay<CYCLES>` has milliseconds.
- `power::idle()`, `power::idle_until()` and `power::power_down()`.
- A panic needs one of: the feature `panic-halt`; `panic_code!(P1 = 0xEE);`, which shows a code first; or a
  `#[panic_handler]`. The first index that has to be checked takes 18 bytes, handler included; `get` takes 6.

## Features

| Feature | |
|---|---|
| `critical-section` (default) | implements the crate `critical-section` by clearing `EA` |
| `embedded-hal` | `OutputPin` and `InputPin` for bits of ports, `DelayNs` for `Delay` |
| `panic-halt` | a panic disables the interrupts and stops the program |

## What it needs from the toolchain

- The functions of `rt/mcs51/intrinsics.ll` in the run-time library. They are LLVM IR, because Rust has no name for the
  address spaces of the 8051. They belong to the toolchain, not to this crate: they depend on its LLVM, and a program is
  built without one of its own. Being bitcode, they are inlined.
- The functions `__mcs51_sdcc_xdata_address`, `__mcs51_sdcc_idata_address`, `__mcs51_sdcc_code_address`,
  `__mcs51_sdcc_memory_tag` and `__mcs51_sdcc_ram_pointer`, for `ffi`. The compiler back end answers them when it links,
  as only then the memory of each object is known.
- Start-up code that jumps to `_main`, the symbol of `extern "C" fn main() -> !`, and an interrupt vector for each static
  `__mcs51_vector_N`. That static is in the section `.mcs51.vector.N` and holds the address of the handler, an
  `extern "C" fn()`.
- The sections `.mcs51.xdata.bss`, `.mcs51.xdata.init`, `.mcs51.data1.bss`, `.mcs51.data2.bss`, `.mcs51.data2.init` and
  `.mcs51.code.rodata`.
- For tasks: a stack for each static in a section `.mcs51.task.NAME`, which holds the address of the first function. The
  symbol `__mcs51_task_NAME_stack_start` is its first byte.

## Tests

`cargo test --features embedded-hal,panic-halt` tests on the host, with simulated memories.
`sim-tests/run.py` builds the examples and the programs of `sim-tests` for the 8051, with references to XDATA and with
references to internal RAM, runs them in ucsim, compares instructions, and checks that the programs of `misuse` do not
build. Programs that wait for an interrupt also run in `mcs51-emu`, once for each instruction that it can come before.
`XFAIL` in a program names what the backend cannot do yet.
