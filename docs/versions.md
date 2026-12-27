# Versions

One number, `MAJOR.MINOR.PATCH`, covers the whole repository: the backend, `mcs51-ld`, `mcs51-emu`, and the crates
`mcs51` and `mcs51-macros`. They are built and tested together, and no other combination is supported.

| Part | Changes when |
|---|---|
| MINOR, before 1.0 | a project may have to change: profile, crate APIs, output files, calling convention, `rustc` |
| PATCH | everything else: fixes, smaller code, new options that are off by default |

Larger code or a deeper stack is not a breaking change, but the changelog says so, because an image may no longer fit.

## What a toolchain is made of

`rustc -V` stays that of the stock compiler. `mcs51-ld --version` and `mcs51-emu --version` say the number above, and
the file `lib/rustlib/mcs51-unknown-none/version` of the toolchain says the rest:

    rust-mcs51 0.1.0 (a1d97c7)
    rustc 1.100.1 (20ddd0171 2026-11-25)
    llvm 23.1.6-mcs51-20261120 with 162 patches

`-dirty` behind the commit means that files differed from it.

## A release

1. All tests pass, the external suites included, and the lists of their results are committed.
2. The four `Cargo.toml` and `CHANGELOG.md` get the number, and the changelog the date, the pinned parts and the sizes
   of the reference programs. `rust/test.py Versions` compares the numbers.
3. The commit gets the annotated tag `vMAJOR.MINOR.PATCH`.

`rustup toolchain link mcs51-0.1.0 FOLDER` keeps two versions next to each other.

## 1.0

Not before images run on at least two different chips, and one MINOR version went by without a breaking change.
