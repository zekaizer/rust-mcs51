<img src="docs/logo.svg" width="96" alt="">

# rust-mcs51

Rust for the 8051. It adds the target `mcs51-unknown-none` to the stock `rustc`, with an LLVM backend, a linker and an
emulator, and it links with C from SDCC.

```rust
#![no_std]
#![no_main]

use mcs51::reg51::*;

#[mcs51::entry]
fn main() -> ! {
    TMOD.write(0x20); // timer 1 reloads itself
    TH1.write(0xFD); // 9600 baud with a crystal of 11.0592 MHz
    SCON.write(0x40);
    TR1.set();
    for letter in b"Hello, 8051!\r\n" {
        SBUF.write(*letter);
        while !TI.take() {}
    }
    loop {}
}
```

The complete project is `examples/hello`. Its image has 101 bytes, and `cargo run` starts it in the emulator:

```console
$ cargo run --release
Hello, 8051!
```

> **Experimental.** The tests run in emulators. No image of this backend has run on a chip yet.

## What you get

- **The usual `cargo build`.** `rustc` and `cargo` 1.100.1 are the released programs. The toolchain sits next to your
  others in rustup, and a project picks it in `rust-toolchain.toml`.
- **Any 8051, described in one file.** `mcs51.toml` has the memories of the chip, from 128 bytes of internal RAM to
  64 KiB each of CODE and XDATA. An image that does not fit does not link.
- **A checked stack.** The linker follows every call in the machine code. The build fails when the stack is too small,
  and names the chain of calls.
- **C and assembly from SDCC.** Both sides can call each other, so a firmware can move to Rust one part at a time.
- **Tests without hardware.** `mcs51-emu` runs images under `cargo test`, with models of your peripherals in Rust.

## Build the toolchain

On x86-64 Linux with CMake, Ninja, Clang and curl:

```sh
llvm/build.sh                                 # our LLVM, once
rt/mcs51/build.sh                             # the runtime libraries, after each build of LLVM
rust/build.sh                                 # makes the folder toolchain/; downloads rustc 1.100.1 (260 MB) once
rustup toolchain link mcs51 "$PWD/toolchain"
rust/test.py                                  # builds and tests two toolchains of its own; needs ucsim's s51
```

After a change of the toolchain, run `cargo clean` in the projects that use it: cargo does not see that it is another one.

## Use it

`examples/hello` is a complete project. Two files select the toolchain:

```toml
# rust-toolchain.toml
[toolchain]
channel = "mcs51"
```

```toml
# .cargo/config.toml
[build]
target = "mcs51-unknown-none"
```

`cargo build --release` then writes to `target/mcs51-unknown-none/release`, `cargo build` to `debug` beside it:

| File | |
|---|---|
| `hello.hex` | Intel HEX |
| `hello.bin` | the same from the first byte of CODE on, gaps filled with 0xff |
| `hello.elf`, `hello.map` | for tools and for reading addresses |
| `hello.size` | how much of each memory is in use, the room for the stack, the calls that need most of it, and the functions with locals there |

The crate `mcs51/` has registers, interrupts and the start of the program.

### Run and test on the computer

The toolchain has an emulator, `mcs51-emu`. With two more lines in `.cargo/config.toml`, `cargo run` starts the program in
it and shows what it sends over the serial port:

```toml
[target.mcs51-unknown-none]
runner = "mcs51-emu"
```

The emulator is also a library, for tests that `cargo test` runs on the computer: a test loads the image into a machine,
connects models of the hardware around it, and looks at what the program does. `examples/hello/tests` shows how, and
`mcs51-emu/README.md` says how to write a model and what a test in an emulator cannot tell about the chip.

### The profile of the chip

The linker takes the memories of the chip from a file `mcs51.toml`. Without one it assumes a plain 8052 with 64 KiB of
CODE and 64 KiB of XDATA. `mcs51-ld/default.toml` describes every key; a profile has only those that differ:

```toml
[code]
ranges = [[0x0000, 0x7fff]]

[xdata]
ranges = [[0x0000, 0x1fcf], [0x2000, 0x7fff]]   # a hole for the registers of the chip

[budget]
code = 0x6000
```

A chip with 128 bytes of RAM and nothing else needs three lines. References then mean internal RAM, and locals are on the
stack:

```toml
ram = "idata"
[iram]
size = 128
```

The compiler uses 24 bytes of internal RAM like registers. `registers = { first = 0x08, count = 8 }` in `[iram]` puts them
at another place and gives 16 of them back to the program. The firmware below gets up to 1.2 % larger with 8, and up to
0.6 % with 16.

Machine code from our LLVM that goes into the link, such as an object from `llc`, must have been compiled for the same
`ram` and `registers`. Otherwise the build fails and names the object.

The build fails when a stack is too small for the calls and the interrupt handlers on it, and names the chain of calls.
The program has one stack and each task has another (`docs/contexts.md`). The linker makes the stacks of the tasks as
large as they must be and puts them behind the variables; the program gets the rest. `hello.size` shows them all.

The linker follows the machine code of the whole image for that, so it covers assembly and the startup code too. It
cannot tell the depth of a recursion or of code that moves the stack pointer to a place it has computed. Such a program
needs `[stack] size` in the profile, and such a task `[tasks.NAME] size`. For code outside of the image, such as a ROM,
`[stack.outside]` lists the address of each function that the program calls with the bytes that it takes: `0x1234 = 6`.
A call through a pointer counts as a call of every function with the same signature whose address the program takes, but
not of the function that a task begins with. Two things go unnoticed: a function pointer that the program makes from a
number at run time, and what an interrupt entry outside of the image saves before it calls a function in it.

The file is beside the `Cargo.toml` of the crate of the chip, or of the firmware if there is no such crate, and a
`build.rs` there says so, as other embedded crates do for `memory.x`:

```rust
fn main() {
    println!("cargo::rustc-link-search={}", env!("CARGO_MANIFEST_DIR"));
    println!("cargo::rerun-if-changed=mcs51.toml");
}
```

A program that does not fit, an unknown key or a second profile is an error.

## Code size

An open Wi-Fi firmware in C, compiled by SDCC 4.5.0 and by this backend on the path that Rust takes, in bytes:

| Program | SDCC | rust-mcs51 | Ratio |
|---|---|---|---|
| normal | 15,265 | 11,831 | 0.78 |
| reduced | 12,307 | 9,240 | 0.75 |
| reduced, with waking the host | 15,497 | 11,272 | 0.73 |

About 200 bytes of critical sections are in the SDCC column only. With as much added, the ratios are 0.74 to 0.79.
`docs/requirements.md` says how this was measured.

## Goals

- **A real target in `rustc`.** `mcs51` is a target of its own with an LLVM backend behind it, as AVR and MSP430 have.
  `core` and `cargo build` work the usual way.
- **Next to the stock toolchain.** It installs as one more rustup toolchain. A project picks it in
  `rust-toolchain.toml`; the stock `rustc` stays the default.
- **Many 8051 configurations, chosen by settings.** Size of the internal RAM, place of the stack and of the registers
  the compiler keeps in RAM, XDATA or none, start and banks of the code, interrupt vectors. The compiler holds no value
  that fits only one chip. An image that exceeds its memory does not link.
- **Small code and little internal RAM come first**, before speed.
- **Works with C from SDCC.** Rust can replace a C firmware one part at a time.
- **Real firmware is the measure, not the purpose.** The RTL8188E and the MS2131 are reference cases for size, memory
  and settings. The aim for size is at most 1.15 times SDCC. See `docs/requirements.md`.

## Non-goals

- **Going upstream.** The changes to LLVM stay here, as small patches on a pinned version. `rustc` is not changed.
- **Speed for its own sake.** Timing counts only where it is fixed: interrupt handlers and delay loops.
- **Firmware.** Code for a chip lives in the project that uses it. This repository has only the toolchain and its tests.
- **`std`, threads and unwinding.** Programs use `core`, and a panic aborts.
- **A C compiler.** C parts come from SDCC and are linked in.
- **Other instruction sets** of the family, such as the 80251 and the 80C51XA.

## What differs from the stock Rust

`rustc` and `cargo` are not modified. This project adds a codegen backend, a linker, the target and its prebuilt `core`,
which has a small patch (`rust/core.patch`). LLVM is a patched build of
[llvm-mcs51](https://github.com/devbis/llvm-mcs51); the patches are in `llvm/patches`.

This is an independent project. It is not part of the Rust Project, and neither the Rust Project nor the Rust Foundation
has reviewed or endorsed it.

## Documents

| | |
|---|---|
| `mcs51/README.md` | the crate: registers, memories, start of the program |
| `mcs51-emu/README.md` | the emulator and models of peripherals |
| `docs/interrupts.md`, `docs/contexts.md` | interrupt handlers, tasks, and what they share |
| `docs/sdcc.md` | linking with C and assembly from SDCC |
| `mcs51-ld/default.toml` | every key of the profile |
| `docs/requirements.md`, `docs/adr` | what the toolchain must do, and why it is built this way |

The folders `t51`, `t51-image`, `firmware`, `ctest`, `htest` and `fuzz` belong to `t51`, an older translator that borrows
the msp430 target of the stock `rustc`. It stays until its tests pass on the new target. `t51/README.md` describes it.

## Versions

One number covers the whole repository, see `docs/versions.md` and `CHANGELOG.md`.

## Licence

MIT or Apache-2.0, as you choose (`LICENSE-MIT`, `LICENSE-APACHE`). `llvm/` and `rt/` are under the licence of LLVM,
Apache-2.0 WITH LLVM-exception (`llvm/LICENSE.TXT`, `rt/LICENSE.TXT`). `rt/fmod.c` follows musl and has its notice.

Contributions are under the same licences, without any additional terms.
