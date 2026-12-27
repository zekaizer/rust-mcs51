# mcs51-emu

An 8051 on the computer, to run firmware and to test it with models of the hardware around it. The program `mcs51-emu`
runs an image; the library of the same name is for tests in Rust. Both take ELF files and Intel HEX files, of this
toolchain or of any other.

## Run a program

```text
$ mcs51-emu hello.elf
Hello, 8051!
the program stops at 0x00a1 (main+0x52) after 14.2ms
```

It is an 8052 at 12 MHz with nothing connected to it. What the program sends over the serial port goes to stdout,
everything else to stderr. The toolchain has `mcs51-emu`, and with two lines in `.cargo/config.toml` it is what
`cargo run` starts:

```toml
[target.mcs51-unknown-none]
runner = "mcs51-emu"
```

With `--dump` it prints the registers, internal RAM and XDATA at the end.

**The end.** A program stops when it jumps to itself or sleeps and no interrupt is enabled that could wake it. Most
firmware never does; then Ctrl-C ends the run, or a limit in seconds of the 8052: `cargo run --release -- --time 2`. The
emulator does not wait for the clock on the wall: 10 seconds of the 8052 took 0.4 seconds on the computer where this was
written.

**The exit status** is 0 when the program has stopped or the time is over, 1 after a fault, and 2 if there is no program
to run. A panic stops the program like any other end; the message names the function.

**A fault** is something that no program for the chip may do: execute memory without code, use XDATA or internal RAM that
the chip does not have, or the undefined instruction 0xa5. A real chip would go on somehow. The messages have the
instruction, the calls and interrupts that led to it, the registers and the end of the stack:

```text
error: 0x001a: there is no XDATA at 0x0800
in clear+0x14
from 0x0031 (main+0xb)
pc=0x001a a=0x00 b=0x00 dptr=0x0800 sp=0x49 psw=0xc0 (cy ac bank 0) r0-r7=00 9f 3d db 79 17 b5 53
stack 0x3a..=0x49: d9 77 15 b3 51 ef 8d 2d cb 69 07 a5 43 e1 34 00
```

**The memory of the chip** is that of the profile `mcs51.toml`. The linker of the toolchain writes it into the ELF file.
Any other file runs with 256 bytes of internal RAM and 64 KiB of XDATA.

A program for a chip with registers of its own faults here, or waits for them forever. It needs a model of the chip, and
that is a test.

## Test a firmware project

`examples/hello` in the repository is a complete project with tests. `cargo run` and `cargo test` both work in its folder:

```text
hello/
  .cargo/config.toml    target and runner
  Cargo.toml            the firmware, and the workspace with `tests`
  src/main.rs
  tests/Cargo.toml      a package for the computer, with `mcs51-emu` in its dev-dependencies
  tests/src/lib.rs      the tests and the model of the board
```

A test builds the firmware, puts it into a machine and looks at what comes out:

```rust
use std::error::Error;
use std::time::Duration;

use mcs51_emu::peripherals::Standard8052;
use mcs51_emu::{Config, Image, Machine};

#[test]
fn greets() -> Result<(), Box<dyn Error>> {
    let mut machine = Machine::new(Config::default(), Standard8052::default());
    machine.load(&Image::from_cargo("..", "hello")?);
    machine.run_for(Duration::from_millis(100))?;
    assert_eq!(machine.device.uart.sent(), b"Hello, 8051!\r\n");
    Ok(())
}
```

The firmware of the test is always the one of the sources: `Image::from_cargo` runs `cargo build --release` first.

Two entries in the manifests are unusual. Both are there because the target of the project is the 8051, which cannot run
the test harness, and stable cargo has no way to choose the target for each package:

- `tests/Cargo.toml` says `proc-macro = true`. cargo builds procedural macros for the computer, whatever the target is,
  and their unit tests as well. So the tests are unit tests: in `src/lib.rs` and its modules, not in a folder `tests`.
  The rest of the package is `#![cfg(test)]`.
- The firmware says `test = false` and `bench = false` for its program, so that `cargo test` and
  `cargo clippy --all-targets` leave it out.

A variable `NAME` is found as `_NAME` if the firmware has it as `#[unsafe(no_mangle)] static`. The compiler removes a
variable that the program only writes; one that is there for the test needs `write_volatile`.

A failing run says more with the registers and the stack: print the machine, as in `panic!("{fault}\n{machine}")`.

## Write a model of a chip

A model is a type that implements `Device`. It answers when the program reads or writes a register, sees time pass and
asks for interrupts. `mcs51-emu/examples/checksum.rs` is one to copy, with its tests, and the documentation of `Device`
says when each method is called. The peripherals of the 8052 are devices as well, with the addresses of their registers
and their interrupt as parameters, so that a chip with a second serial port uses the same type twice.

A pair of devices is a device, and the first one is asked first. `(Model, Standard8052::default())` is an 8052 with a
model in front of it.

A model can end the run with `Bus::fail` when the program does what the chip does not allow. That is often the most
useful part of it: writing to a unit that is busy goes wrong on the chip only now and then.

`Config` holds what is not a register: the size of the memories, the interrupts, the frequency and the length of the
instructions. Say which XDATA the chip has, and a program that leaves it ends with a fault. The machine of a test does not
take this from `mcs51.toml`, so the test also notices a mistake there.

The model belongs to the firmware project, or to a crate of its own that several projects use.

## How it is compared with another simulator

`cargo test -p mcs51-emu` runs random instructions and random programs with timers and interrupts here and in `s51` of
ucsim, and compares all registers, all memory and the clock. Without `s51` this test is ignored. The head of
`tests/ucsim/main.rs` says how to run more of them, and how to compare a program of your own.

The two differ in some places where the emulator follows the manual of the 8051, for example in the length of an interrupt
entry and in `push sp`. `tests/ucsim/known.rs` has them all with a program and the page of the manual. A firmware that
passes in one and not in the other may have met one of these.

## What an emulator cannot tell

A passing test means that the program and the model agree. It does not mean that the chip agrees:

- A model knows what its author has read or measured. What the data sheet leaves out is missing in the model as well, and
  so are its errors.
- The time of an instruction comes from a table. Waits for a slow memory, a clock that is off, and the time that a flash
  or an oscillator takes to be ready are only there if a model has them.
- Pins are high or low. There is no voltage, no load, no noise and no bounce of a contact.
- RAM starts with a fixed pattern that is not zero. A program that depends on it is wrong, but another pattern might
  show it sooner.

So a new driver still needs the chip once, and so does a release.
