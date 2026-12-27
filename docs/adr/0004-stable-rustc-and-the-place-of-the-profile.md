# 4. A stable rustc, and a profile found like a linker script

Date: 2026-12-26

## Status

Accepted. Fills in two points that ADR 0002 left open.

## Context

**Version of rustc.** rustc reads our target file only with `-Zunstable-options`. A nightly accepts that option, a
stable rustc only with `RUSTC_BOOTSTRAP=1`, a switch meant for building the compiler itself. Both candidates have an LLVM
below ours (23.1.6), and the same source of the codegen backend compiles for both. Code size was measured with 24 small
programs at the levels z, s, 2 and 3. 45 of these 96 images link today, the same ones with both.

| | nightly-2026-09-26 | 1.100.1 |
|---|---|---|
| LLVM | 23.1.1 | 23.1.5 |
| Code of the images that link | 34,296 bytes | 34,296 bytes, each image the same size |
| Fixes after the branch | none | a point release |
| What a build script finds | a nightly, so crates that probe for it turn on unstable features | a stable compiler |

Neither works without help: someone has to pass the option in every call of rustc, rustdoc and clippy.

**Place of the profile.** The linker needs the profile of the chip, which belongs to the crate of the chip. cargo
offers:

- `cargo::rustc-link-arg` in a build script. It reaches only the targets of its own package, not the program that
  depends on it.
- Link arguments in `.cargo/config.toml`. Every firmware would repeat them, with a path into another crate.
- `cargo::rustc-link-search`. It does reach the program. `cortex-m-rt` and `riscv-rt` find `memory.x` this way.

## Decision

- The toolchain is made of the stable release 1.100.1.
- `bin/rustc`, `bin/rustdoc` and `bin/clippy-driver` are small programs of ours that start the unmodified ones. Only
  when the target is `mcs51-unknown-none` do they add `-Zunstable-options` and `RUSTC_BOOTSTRAP=1`, and the option that
  keeps the place of the toolchain out of images.
- `bin/cargo` is such a program as well. It adds the folder `bin` to the search path, where rustup does not put it, so
  that cargo finds the runner `mcs51-emu` in the toolchain.
- The profile is a file with the fixed name `mcs51.toml` in a directory that a build script adds with
  `cargo::rustc-link-search`. None means a plain 8052 with 64 KiB of CODE and of XDATA. Two are an error.

## Consequences

- A project needs `channel` in `rust-toolchain.toml` and `target` in `.cargo/config.toml`, nothing else to build. For
  `cargo run` it names the runner.
- A crate built for the 8051 can turn on unstable features with `#![feature]`, although the compiler is a stable one.
  Such a crate may break when the pin moves.
- cargo is a stable cargo and rejects its own `-Z` options.
- A firmware cannot change a single value of the profile of its chip crate. The chip crate has to offer the choice, for
  example as a feature.
- Moving the pin means new hashes in `rust/pin.sh`, a run of `rust/test.py`, and possibly changes to `rust/backend`.
