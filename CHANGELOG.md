# Changelog

`docs/versions.md` says what the numbers mean.

## Unreleased

- `[stack.outside]` in a profile says how much stack each function in a ROM takes, by address. The linker then computes
  the stack of a program that calls them, which needed `[stack] size` before and had no check.
- `mcs51::ffi::Registers` calls a function at an address with arguments in any registers, such as those in the ROM of many
  chips: `Registers::new().dptr(address).a(byte).call::<0xFFF0>()`. No assembly is needed for them any more.
- `for x in ARRAY` over the elements of an array in memory is as small as a loop with `at(i)`, and loops over several
  arrays with `zip` or `enumerate` share one index. They get a third smaller. An array of elements without a size gives
  every element now, where it gave none.
- Loops with a fixed number of rounds are written out only where that makes the code no larger.
- A function whose last act is a call, or that never returns, jumps there and takes no return address on the stack. The
  deepest interrupt handler of a firmware in Rust needs 51 bytes instead of 57.
- Internal RAM at a constant address below `0x80`, such as an `Idata` made from a number, is read and written with a
  direct address, `mov a, 0x4E`. That leaves R0 and R1 free. Variables that the linker places do not change.
- A change of such a byte by a constant takes one instruction, `inc`, `dec`, `anl`, `orl` or `xrl`, where the result is
  not used again. Special function registers keep their separate read and write.
- `to_be_bytes`, `from_be_bytes` and `swap_bytes` do not exchange the bytes of a word any more, they use each one where the
  other would be. Writing a `u16` to a device with the high byte first takes as many bytes as with the low one first. The
  high byte of a word is stored from where it is.
- A byte of a `u16` that is known, such as the high one of a widened `u8`, is not computed. `0x1C00 | byte as u16` takes two
  moves.
- Fixed: `read` and `write` of a value of three bytes, such as a pointer of SDCC, went through variables in XDATA. A chip
  without XDATA for the compiler could not link such a program.
- Fixed: the compiler stopped with an error of its own at an address whose two bytes are the same computed value. No Rust
  program for 0.1.1 is known that has one: `x * 0x101` is a multiplication.
- Fixed: `"psw"` and `"c"` in the clobbers of inline assembly in C had no effect, so an interrupt handler with such assembly
  did not save the flags.

## 0.1.1 - 2026-12-27

The code of the reference programs is a fifth smaller. No project has to change. rustc 1.100.1, LLVM
23.1.6-mcs51-20261120 with 200 patches.

- At `opt-level = "z"` functions share the code that they have in common. The reference firmware gets 8 % smaller and
  takes 8 % more cycles, and a program can need two or three more bytes of stack. `opt-level = "s"` leaves the code
  where it is, and so does inline assembly, `delay::cycles` included, for the code around it.
- Shifts and rotations of 32 bits by a constant do without a loop, and shifts of 8 bits take at most four instructions.
- Calls and jumps take two bytes instead of three where the target is near enough, and the linker puts functions that call
  each other close together. The reference firmware gets 3.1 to 3.8 % smaller and takes as long as before. In
  assembly write `call` and `jmp` for that: `lcall` and `ljmp` always keep their three bytes, for tables of jumps and
  code that is patched. Calls in SDCC objects do not change either.
- Bytes and words can be in R0 to R7 or in the virtual registers, whichever makes the code shorter. A function that only
  its own program calls saves no registers: its callers know what it changes. Most programs need less stack, some more.
- Loops with at most 256 rounds count in one byte, and `djnz`, `cjne`, `jb` and `jnb` replace longer tests.
- `n / 10` and `n % 10` of a `u32` take one call and about a tenth of the time, as do all divisions of 16 and 32 bits
  by a constant up to 15. `f32` arithmetic takes about 40 % less time, and `memcpy` and its relatives about a quarter.
  At `opt-level` 2 and 3 multiplications of 32 bits use a larger and faster routine.
- Fixed: an interrupt handler that calls a naked function saved no registers.
- Fixed: `--emit=asm` wrote moves such as `mov r2, @r1`, which the assembler refuses.
- Fixed: a 16-bit value that moves between registers and the stack could lose one of its bytes. 0.1.0 has the fault too,
  but no program is known that it compiles wrongly.

The known limits are those of 0.1.0.

### Sizes

The programs of `docs/requirements.md`, on the path that Rust takes:

| Program | Bytes | With 0.1.0 | Against SDCC 4.5.0 |
|---|---|---|---|
| normal | 11,831 | 14,952 | 0.78 |
| reduced | 9,240 | 11,757 | 0.75 |
| reduced, with waking the host | 11,272 | 14,502 | 0.73 |

### Tests of other projects

Of the 52 tests that fail, 40 run out of time and 11 out of stack; the last one is an assertion in `ptr::is_aligned`.

| Collection | Pass | Fail | Refused | Not for an 8051 |
|---|---|---|---|---|
| Rust, `coretests` | 3,163 | 39 | 781 | 473 |
| Rust, `tests/ui` | 4,695 | 1 | 181 | 1,550 |
| SDCC, regression tests | 7,931 | 4 | 173 | 68 |
| GCC, `c-torture/execute` | 2,731 | 6 | 224 | 200 |
| c-testsuite | 412 | 2 | 7 | 10 |
| LLVM, unit tests of its test suite | 100 | 0 | 10 | 38 |
| compiler-rt, tests of the builtins | 79 | 0 | 17 | 2 |
| the same on `compiler_builtins` | 97 | 0 | 31 | 162 |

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
