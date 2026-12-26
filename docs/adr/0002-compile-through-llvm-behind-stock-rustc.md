# 2. Compile through LLVM behind the stock rustc

Date: 2026-12-26

## Status

Accepted

## Context

t51 translates the LLVM IR of a borrowed msp430 target. Three real programs come out 2.5 to 2.8 times as large as with
SDCC, and t51 needs at least 23 bytes of internal RAM at fixed places. The fork `devbis/llvm-mcs51`, an LLVM 23 backend
for the 8051, takes 1.02 to 1.06 times the size of SDCC for the same IR (`docs/requirements.md`).

Rust can reach that backend in two ways that keep `mcs51` a target of its own:

| | Patched rustc | Stock rustc with a codegen backend beside it |
|---|---|---|
| Change to rustc | about 140 lines, more for `asm!` and an interrupt ABI | none. A shared library of 1.1 MB, 61 lines of it for the C ABI |
| To build and ship | rustc and its LLVM | the library and `lld` |
| `asm!`, `extern "interrupt"` | possible | rejected by rustc |
| Test program, two crates | 2283 bytes, correct for 100 inputs in ucsim | the same image, byte for byte |

rustc needs the backend only for the data layout. With the target options `obj-is-bitcode` and `requires-lto` it writes
bitcode, and `lld` generates the machine code of the whole program at once. Options given to rustc, `-Ctarget-cpu`
among them, do not reach that step; options given to `lld` do.

## Decision

- The toolchain is an unmodified rustc and cargo of a pinned version, plus our codegen backend, a target file for
  `mcs51-unknown-none`, a prebuilt `core` and our `lld`. It installs as one rustup toolchain.
- Every crate is bitcode. `lld` optimizes the program as one module and is the only place that generates code.
- LLVM is the release tag `23.1.6-mcs51-20261120` of the fork, mirrored by us. Our changes are a series of patches in
  this repository. Later work of the fork comes in by picking commits, not by following its branch.
- One profile file per chip describes memory ranges, holes, stack, the registers kept in RAM, vectors and budgets. It
  belongs to the crate of the chip. Our linker wrapper derives the linker script and the options of the backend from
  it. The compiler has no list of chips.
- `lld` is the only linker. Objects of SDCC are converted from `.rel` to ELF and join the same link.
- Assembly lives in files of its own. Interrupt handlers are marked in a way that rustc passes through and the backend
  understands. If a program cannot do without `asm!` (R13), the patched rustc is the way to add it.
- t51 stays until its tests pass on the new target.

## Consequences

- LLVM reads bitcode only from its own version or older, so the pinned rustc cannot move past the LLVM of our `lld`.
- The codegen backend uses internal interfaces of rustc. It is rebuilt, and may need changes, for every version. Its C
  ABI is tested with 1.100.1 only.
- rustc needs its unstable options: a pinned nightly, or `RUSTC_BOOTSTRAP=1`.
- Errors of code generation appear when linking, for the whole program, not for the crate that caused them.
- The backend is ours to correct. Known today: wrong results for some constant returns, small pairs, and addresses
  chosen at run time; operations without an implementation; no debug information, so `cargo build` without `--release`
  fails.
- `core` is built once with its paths replaced. With `build-std` the place where the toolchain is installed gets into
  the images, and two computers build different ones.
