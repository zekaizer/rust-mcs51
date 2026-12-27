# Changelog

`docs/versions.md` says what the numbers mean.

## Unreleased

- At `opt-level = "z"` functions share the code that they have in common. The reference firmware gets 8 % smaller and
  takes 8 % more cycles, and a program can need two or three more bytes of stack. `opt-level = "s"` leaves the code
  where it is, and so does inline assembly, `delay::cycles` included, for the code around it.
- Shifts and rotations of 32 bits by a constant do without a loop, and shifts of 8 bits take at most four instructions.
- Calls and jumps take two bytes instead of three where the target is near enough, and the linker puts functions that call
  each other close together. The reference firmware gets 3.1 to 3.8 % smaller and takes as long as before. In
  assembly write `call` and `jmp` for that: `lcall` and `ljmp` always keep their three bytes, for tables of jumps and
  code that is patched. Calls in SDCC objects do not change either.

## 0.1.0 - 2026-12-27

The first public version. rustc 1.100.1, LLVM 23.1.6-mcs51-20261120 with 163 patches.

### Known limits

- No image has run on a chip yet.
- No `f64`, no recursive linked lists, and most of `core::fmt` is refused.
- A program with recursion or with calls into a ROM must give the size of its stack.
- From SDCC only the memory models small and large. `docs/sdcc.md` names what the linker cannot check.

### Sizes

The programs of `docs/requirements.md`, on the path that Rust takes:

| Program | Bytes | Against SDCC 4.5.0 |
|---|---|---|
| normal | 14,952 | 0.98 |
| reduced | 11,757 | 0.96 |
| reduced, with waking the host | 14,502 | 0.94 |

### Tests of other projects

`corpus/suites/lists` has the result of every test. The compiler or the linker refuses what it cannot translate. Of the
51 tests that fail, 39 run out of time and 11 out of stack; the last one is an assertion in `ptr::is_aligned`.

| Collection | Pass | Fail | Refused | Not for an 8051 |
|---|---|---|---|---|
| Rust, `coretests` | 3,147 | 38 | 798 | 473 |
| Rust, `tests/ui` | 4,694 | 1 | 183 | 1,549 |
| SDCC, regression tests | 7,930 | 4 | 174 | 68 |
| GCC, `c-torture/execute` | 2,729 | 6 | 226 | 200 |
| c-testsuite | 412 | 2 | 7 | 10 |
| LLVM, unit tests of its test suite | 100 | 0 | 10 | 38 |
| compiler-rt, tests of the builtins | 79 | 0 | 17 | 2 |
| the same on `compiler_builtins` | 92 | 0 | 36 | 162 |
