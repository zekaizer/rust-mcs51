# Rust toolchain for the 8051

Compiles Rust into firmware images for chips with an 8051 (MCS-51) core.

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

## Status

The `mcs51` target builds images for chips with XDATA and for chips that have only internal RAM.
`docs/adr/0002`, `0003` and `0004` decide the structure; `docs/interrupts.md` describes interrupts, and `docs/sdcc.md`
how to link with C and assembly from SDCC. The older `t51`, a translator that borrows the msp430 target of the stock
`rustc`, stays until its tests pass on the new target; the last part of this file describes it.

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
at another place and gives 16 of them back to the program. The code gets larger, in `corpus/cases/ctest` by 2.3 % with 8
and by 0.1 % with 16.

Machine code from our LLVM that goes into the link, such as an object from `llc`, must have been compiled for the same
`ram` and `registers`. Otherwise the build fails and names the object.

The build fails when a stack is too small for the calls and the interrupt handlers on it, and names the chain of calls.
The program has one stack and each task has another (`docs/contexts.md`). The linker makes the stacks of the tasks as
large as they must be and puts them behind the variables; the program gets the rest. `hello.size` shows them all.

The linker follows the machine code of the whole image for that, so it covers assembly and the startup code too. It
cannot tell the depth of a recursion, of code outside of the image such as a ROM, or of code that moves the stack
pointer to a place it has computed. Such a program needs `[stack] size` in the profile, and such a task `[tasks.NAME]
size`. A call through a pointer counts as a call of every function with the same signature whose address the program
takes, but not of the function that a task begins with. Two things go unnoticed: a function pointer that the program
makes from a number at run time, and what an interrupt entry outside of the image saves before it calls a function in it.

The file is beside the `Cargo.toml` of the crate of the chip, or of the firmware if there is no such crate, and a
`build.rs` there says so, as other embedded crates do for `memory.x`:

```rust
fn main() {
    println!("cargo::rustc-link-search={}", env!("CARGO_MANIFEST_DIR"));
    println!("cargo::rerun-if-changed=mcs51.toml");
}
```

A program that does not fit, an unknown key or a second profile is an error.

## t51

`t51` translates LLVM IR (from stock rustc or clang, msp430 target: 16-bit
pointers) into sdas8051 assembly. No LLVM fork; links against LLVM 22 or 23.

## Toolchain
- `LLVM` selects the LLVM install (absolute path, default `/usr/lib/llvm-23`:
  `llvm-23-dev`, `llvm-23` and `clang-23` from apt.llvm.org) for `cargo build`
  and every script, e.g. `LLVM=/usr/lib/llvm-22 cargo build`. The `t51` package's build
  script compiles `t51/t51.cpp` against it; `target/debug/t51` runs the result.
  The scripts use that binary with `$LLVM/bin/clang`, so run `cargo build`
  with the same `LLVM` first.
- Rust firmware lives in the `firmware/` workspace, pinned to
  `nightly-2026-09-26`, the last nightly before Rust 1.100 branched (LLVM 23
  bitcode). msp430-none-elf is a tier 3 target without a prebuilt `core`, so
  firmware builds `core` with cargo's unstable `build-std`. LLVM guarantees
  only that t51 reads bitcode from its own LLVM or older, so build t51 against
  LLVM 23 (the default). A t51 built against LLVM 22 passed the firmware tests
  with this nightly, but nothing promises it.
- `cargo build` in the root builds `t51` and `t51-ld`, the linker of the
  firmware bins. Then `cargo build` (or `--release`) inside
  `firmware/` links every bin of `firmware/images` into an Intel HEX image at
  `firmware/target/msp430-none-elf/<profile>/<bin>`; t51, sdas8051 and sdcc
  intermediates stay in `.../deps/<bin>-<hash>.t51/`. Each image's C harness,
  t51 hooks and DATA start are declared in `firmware/images/build.rs`
  (`t51_image::Image::bin`). See `docs/adr/0001-build-firmware-images-with-cargo.md`.
- `rt/rt51.bc` is LLVM 22 bitcode, readable by both.
- The scripts call the simulator as `s51`; SDCC 4.5 packages name it
  `ucsim_51`, so put an `s51` symlink on `PATH`.

## Code generator (`t51/t51.cpp`)
- Memory model: values <= 4 bytes live in DATA frames, wider values (i64,
  i128, double) in XDATA frames and are staged through DATA scratch. Frames are
  static: call-DAG overlay + liveness-based slot sharing. If DATA exceeds
  `-data-limit=N` (default 100 bytes) the largest frames move to XDATA.
- Pointers are 16-bit XDATA addresses. Constant globals that are only loaded go
  to CODE (MOVC). With `-code-window=0xC000` every constant goes to CODE (area
  `T51C`, link with `-Wl-bT51C=0xC000`) and pointers of unknown origin pick
  MOVC/MOVX at run time by their high byte. Fixed addresses (inttoptr) are XDATA.
- Integers of any width (i128 tested): wide ops through loop helpers
  (@r0/@r1), shared mul/udiv helpers, ctlz/cttz/ctpop, saturating ops.
- Recursion: recursive call-graph SCCs share a frame base; intra-SCC calls push
  and pop the caller frame on an XDATA soft stack (`SSTK`, 1 KB).
- Dynamic alloca / VLA / alloca in recursive functions: soft stack, with
  stacksave/stackrestore; released on return.
- Function pointers: `_ind` entries, `jmp @a+dptr` trampoline.
- float/double: FP instructions are lowered to compiler-rt soft-float calls;
  pass `-rt=rt/rt51.bc` (built by `rt/build.sh <compiler-rt/lib/builtins>`,
  includes saturating conversions, fmod/fmodf, sqrt/sqrtf (correctly rounded),
  floor/ceil/trunc/round/rint/nearbyint/roundeven). Bit-exact vs host IEEE,
  including NaN/inf/subnormals.
- `-f32=sdcc`: f32 add/sub/div and int<->f32 conversions use SDCC's hand-written
  libfloat (about 2.5x smaller ROM). Exact for finite normal values; differs
  from IEEE for NaN/inf/subnormals and on exact rounding ties. f32 mul and all
  comparisons stay on compiler-rt.
- Stack checks: soft-stack growth traps at `__t51_trap_sstk` (`-sstack=N`
  bytes, default 1024); a recursive call with less than `-hw-margin=N` (default
  32) bytes of hardware stack left traps at `__t51_trap_hwstk`.
- Vectors: element-wise ops are scalarized (LLVM Scalarizer); vector values,
  constant-index insert/extract and shuffles are byte copies.
- Atomics: atomicrmw/cmpxchg/atomic load-store and libatomic calls
  (`__atomic_*`) run with EA cleared and restored; fences are dropped (single core).
- Inline asm (8051 syntax): "r" operands are DATA addresses of byte 0 (use
  `($N+1)` for the next byte), "i"/"n" become `#value`, `$$` is a literal `$`.
- `-hook=fn`: register/PSW/DPTR-preserving entry `_fn_entry`, stack estimate.

## Tests
- `cargo test` (root): builds `firmware/` with the fresh `t51-ld` and runs
  every image in ucsim: `hook` against its required mailbox bytes,
  `hook_shim` additionally for register preservation, and `xt_u128`,
  `xt_recursion`, `xt_f32`, `xt_f64` against the host `xtcore::run_case` on
  fixed and seeded inputs. Needs rustup (it installs the pinned nightly), SDCC and `s51`.
- `ctest/run.sh N` (1..19): C programs, clang->t51 vs SDCC.
- `htest/run.sh file.c`: clang->t51 vs the same C built for the host
  (vla, dem, cptr, misc, fp/fp32/fp64, fstress, mathf32/mathf64).
  `EXTRA`/`LDX` pass t51/link flags. `htest/ovf.sh` checks the stack traps.
- `fuzz/fuzz.sh A B`: random UB-free C programs vs an expected-value oracle
  (`EXTRA=-data-limit=30` stresses XDATA frames).

## Limits
- ROM: compiler-rt soft-float is large (f32 test ~38 KB, f64 ~32 KB); with
  `-f32=sdcc` both fit in one image (~50 KB).
- Hardware-stack check covers recursive calls only (non-recursive depth is
  static; `-hook` reports it).
- With `-code-window`, XDATA above the window is reachable only through fixed
  (inttoptr) addresses, not through computed pointers.
- Not handled: transcendental libm (sin, exp, log, ...), half/x87/fp128,
  i1 vectors and variable-index vector element access, inline asm memory
  operands and multiple outputs, exceptions/unwinding.
