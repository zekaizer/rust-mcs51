# 1. Build firmware images with cargo through a t51 linker

Date: 2026-12-19

## Status

Accepted

## Context

Rust firmware for the 8051 was built by shell scripts: rustc emitted LLVM IR from a staticlib
(`--emit=llvm-ir`), then t51, sdas8051 and sdcc ran by hand and ucsim checked the result against
a breakpoint at `_halt` taken from the SDCC map file. Each script repeated the SDCC flags and the
simulator protocol, the xt case was chosen by an environment variable read at compile time, and
the input vectors were duplicated between a C harness and a separate host oracle crate.

t51 links against LLVM 22 or 23; LLVM guarantees only that it reads bitcode from its own version or older. The
msp430 target is tier 3 with no prebuilt `core`, so it needs cargo's unstable `build-std`, which a
stable toolchain accepts only with `RUSTC_BOOTSTRAP=1`, a switch meant for building the compiler
itself. rustc links
each bin once with one configuration, and cargo fingerprints none of a linker's hidden inputs.

## Decision

- Two workspaces. The root (stable Rust) holds the `t51` package (code generator, the `t51-ld`
  linker, firmware tests) and the `t51-image` crate. `firmware/` pins
  `nightly-2026-09-26`, the last nightly before Rust 1.100 branched (LLVM 23), and targets
  msp430-none-elf with build-std. t51 is built against LLVM 23 by default.
- Every bin target of `firmware/images` is one 8051 image. rustc links it with `t51-ld`
  (`target.msp430-none-elf.linker`); `-Clinker-plugin-lto` with fat LTO makes rustc pass the whole
  program as one bitcode object, and `-Clinker-flavor=ld` fixes the argument style regardless of the
  linker's file name. `t51-ld` runs t51, sdas8051 and sdcc and writes Intel HEX to rustc's `-o`.
  It accepts only the argument shapes it knows and fails naming any other.
- The package's `build.rs` declares each image's C harness, t51 hooks and DATA start with
  `t51_image::Image::bin`. The declaration travels to `t51-ld` as one `--t51-image=` link argument
  whose encoder and decoder live in `t51-image`. `declare()` makes cargo relink when `t51-ld` or the
  harness directory changes; `t51-ld` embeds `rt51.bc` and `t51.h`, so a toolchain change is a
  `t51-ld` change.
- Harnesses stop the simulator themselves through ucsim's simulator interface (`halt()` in
  `t51/include/t51.h`), so the cargo artifact alone is enough to run an image.
- Tests own the data. Harnesses hold no input; the test writes inputs into XDATA before the run
  and compares the mailbox with a literal requirement or with `xtcore::run_case` on the host.
- Rust firmware tests are `cargo test` integration tests in the `t51` package. They build
  `firmware/` with a nested cargo stripped of the outer cargo and rustup environment, into a
  target directory of their own. C tests stay scripts.

## Consequences

- `cargo test` in the root builds and checks every image. Building images by hand needs
  `cargo build` in the root first, then `cargo build` in `firmware/`.
- Code linked under two configurations needs two bins (`hook`, `hook_shim`); an xt case is one bin
  per `xtcore::Case`.
- A rustc upgrade that changes the linker arguments fails the link with the argument named.
- Moving the firmware toolchain to a newer LLVM needs t51 rebuilt against that LLVM or newer.
- The fixture memory map (mailbox 0x7C00, input 0x7D00) is shared by firmware and tests through
  `xtcore::map`; the C harnesses repeat it as literals, and a mismatch fails the image's test.
- The C scripts keep their `_halt` breakpoint protocol; Rust images use the simulator interface.
