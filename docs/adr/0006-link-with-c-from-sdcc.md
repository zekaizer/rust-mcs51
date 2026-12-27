# 6. Link with C from SDCC

Date: 2026-12-26

## Status

Accepted. Covers R15 and R17, and the part of R4 that concerns C.

## Context

Firmware for the 8051 exists in C for SDCC. To move it to Rust one part after the other, both have to be in one image
and call each other. ADR 0002 already says that objects of SDCC are converted to ELF. It says nothing about the calls.

**Objects.** A prototype converts `.rel` files of SDCC 4.5.0. Our `lld`, given the addresses that `sdld` chose, writes
the same bytes as `sdld`: 0 of 16308 differ for a firmware of 29 modules. All members of the libraries of the three
memory models convert. ELF has no name for four things, which the converter and `mcs51-ld` have to agree on: areas that
overlay each other (`OSEG`), bit variables, register banks, and pieces of start-up code (`GSINIT`). A `.rel` file does
not say which memory an outside symbol is in, how large a symbol is, or which interrupt a handler serves. The assembly
text of `sdcc` says more, but its libraries exist only as `.rel`.

The other direction works too. A Rust part, linked first and then written as `.rel`, ran under `sdld` with `main` in C.
The checks of our linker do not see such a program.

**Calls.** The two conventions have little in common:

| | Our backend | SDCC 4.5.0 |
|---|---|---|
| First argument | bytes in R7 to R4, words in virtual registers | DPL, DPH, B, A |
| Further arguments | registers, then the stack | variables `_f_PARM_n` in internal RAM (small model) or XDATA (large) |
| Further arguments, `__reentrant` | the same | the stack |
| Result | A, or virtual registers | DPL, DPH, B, A |
| Preserved | R2 to R7, 16 virtual registers | nothing |
| Plain pointer | 2 bytes | 3 bytes, the last one names the memory |
| Symbol of `f` | `f` | `_f` |

Shims in assembly take 18 to 58 bytes for each function, and 6 bytes of stack to preserve R2 to R7.

rustc accepts three ABI strings for this target without a warning or a feature: `"C"`, `"C-unwind"` and `"system"`. The
Rust reference defines `"C"` as the ABI of the dominant C compiler for the target, and `"system"` as equal to `"C"`
outside 32-bit Windows. The codegen backend sees the string. In a trial it passed `"system"` on to LLVM as a calling
convention, for definitions, calls and calls through pointers, and put `_` before the names.

**Places.** Functions that are not `__reentrant` get arguments at fixed places, and those in C keep their locals there
too. In a trial an interrupt and `main` both passed an argument in `_f_PARM_2` of one function, and a sum was 606
instead of 618. In another, a C handler that called Rust did not save the virtual registers, and the interrupted Rust
code never finished.

**Settings.** An object compiled for other virtual registers or another RAM than the program links without an error
today. A test program printed `100 15` and `307 61` instead of `307 8`.

## Decision

- `lld` stays the only linker. `mcs51-ld` takes `.rel` and `.lib` files as they are and converts them. There is no
  output as `.rel`.
- `extern "C"` is the convention of SDCC, in both directions and for function pointers. The symbols get their `_`. Our
  own convention stays that of Rust functions and of the runtime library, and is no public interface.
- A function is called as `__reentrant` when it is called through a pointer, or when the objects have no `_f_PARM_n`
  for it. The memory model is the one in the `.rel` files. Two models in one program are an error.
- A raw pointer or reference in such a signature is a plain pointer of C. The compiler adds the byte that names the
  memory. Pointers with a memory of their own, such as `__xdata char *`, get types in the support crate.
- What the backend cannot translate is an error, not a guess: at first structures by value, variadic functions, `__bit`
  arguments and `__using`.
- The link fails when two contexts (ADR 0007) reach the same C function with fixed places, or overlay the same bytes.
  The profile can name functions that the program protects with a critical section.
- The link fails when a C `__interrupt` function reaches Rust. Such a handler is written in Rust and calls C.
- Each object with generated code carries its settings in `e_flags`: version of the convention, RAM of plain
  references, place and number of virtual registers, memory model of SDCC. `lld` compares them and names the object
  that differs. 0 means that the object does not depend on them, as assembly does.

## Consequences

- Bindings from `bindgen` have the right ABI string without an option. They still need care for pointers with a memory
  and for enums, which take 1 byte in SDCC when the values fit.
- One assembly file serves C and Rust.
- Assembly that follows our present convention has to change, or its symbols are undefined. This includes the
  intrinsics of the `mcs51` crate. The functions of `compiler_builtins` are `extern "C"` too and need an exception, as
  LLVM calls them by its own convention.
- A Rust function that C calls has fixed places for its further arguments, so the rule for two contexts applies to it.
- A project in C has to give its last step to `mcs51-ld`. In return the checks of the profile and of the stack cover
  the C code as well.
- `mcs51-ld` puts the `OSEG` of all objects at one place, as `sdld` does, or that of none. It starts with the first and
  takes the second if contexts or hidden calls can mix the variables up. So a call in a handler can cost internal RAM
  far from it, and `prog.size` names the cause.
- Only SDCC 4.5.0 was examined. Another version needs the tests of the convention and of the converter first.
- `e_flags` costs no byte in the image. Objects from before this change count as independent of the settings, so
  prebuilt libraries have to be built again once.
- Changes in LLVM: a calling convention, the variables `_f_PARM_n`, `e_flags` in the assembler and in `lld`.
