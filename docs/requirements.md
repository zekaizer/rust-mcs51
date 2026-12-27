# Requirements, taken from two reference firmwares

Two chips, each with an 8051 inside, show what real firmware needs. They are reference cases: the toolchain serves any
8051, and a value of one chip belongs in the profile of that chip. IDs R1 to R14 come from the MS2131 port and keep
their numbers; R15 to R18 come from the RTL8188E.

## Targets

| | RTL8188E (T cut), Wi-Fi | MS2131 V2, video capture |
|---|---|---|
| Program memory | 16 KiB at `0x4000`; 2 bytes are the checksum | `0x0000` up to at most `0xFC00`, length not `0x8000` |
| Start | the ROM of the chip calls `0x4000` | reset vector at `0x0000`, four interrupt vectors |
| Internal RAM | shared with the ROM. The firmware allows itself 9 bytes at fixed places for the compiler, R0 to R7 among them. Nothing uses `0x29`-`0x34` and `0x5B`-`0x7F`. The ROM leaves 62 bytes of stack, `0xC2`-`0xFF` | 256 bytes, all ours; stack from `0x4B` in the stock firmware |
| XDATA | registers of the chip and RAM shared with the ROM, all at fixed addresses. Nothing placed by the compiler | RAM `0x0000`-`0x7FFF` without `0x1FD0`-`0x1FFF`; `0x8000`-`0x8FFF` paged SDRAM; `0xD000`-`0xFFFF` registers |
| Runs at the same time | two tasks that take turns, three interrupts | main and four interrupts of one priority |
| Calls | about 20 functions in the ROM, each with its own registers | none outside the image |
| Reference | open C source, built with SDCC 4.5.0 | stock firmware, built with Keil C51 |
| Budget | 15,271 bytes for compiled code (1111 bytes are assembly). The reduced C source takes 12,307 with SDCC | the stock firmware takes 63,958 of 64,512 bytes |

## Code size

Measured with whole programs from the same C source, kept alive from every function the assembly calls. Code and
constants in bytes, the ratio to SDCC behind it. The backend of this repository, with 24 bytes of virtual registers:

| RTL8188E program | SDCC | C with memory spaces | all pointers XDATA |
|---|---|---|---|
| normal | 15,265 | 11,426 (0.75) | 11,831 (0.78) |
| reduced: without Wi-Fi Direct and init offload | 12,307 | 9,000 (0.73) | 9,240 (0.75) |
| reduced, with waking the host | 15,497 | 11,092 (0.72) | 11,272 (0.73) |

- The last column starts from the same LLVM IR as t51, the way Rust reaches the backend. This IR has the special
  function registers, the variables in internal RAM and the constants in XDATA, too. No program has locals there.
- Only SDCC has the code of the critical sections, about 200 bytes. With as much added, the last column is at 0.74 to
  0.79.
- With 16 virtual registers the last column has 11,826, 9,295 and 11,280 bytes, with 8 it has 11,928, 9,289 and
  11,405.
- The reduced program with waking does not fit the budget of 15,271 bytes with SDCC. With this backend all three do,
  with 200 bytes for the critical sections as well, and with 8 virtual registers too.
- The receive path was also written in Rust. It takes 679 bytes, as many with 16 virtual registers, and 697 with 8. SDCC
  takes 1036 for the C source.
- Two of these ran in an emulator, with the same results as from SDCC: the program `normal` from C with memory spaces,
  in 4423 calls of its interrupt handlers and its host worker, and the receive path in Rust. The others are sizes only.

### The gate

These were the numbers for the choice of the code generator (`docs/adr/0002`):

| RTL8188E program | SDCC | t51 | LLVM fork, C with memory spaces | LLVM fork, all pointers XDATA |
|---|---|---|---|---|
| normal | 15,265 | 42,449 (2.78) | 15,255 (1.00) | 16,112 (1.06) |
| reduced: without Wi-Fi Direct and init offload | 12,307 | 33,047 (2.69) | 12,254 (1.00) | 12,711 (1.03) |
| reduced, with waking the host | 15,497 | 39,361 (2.54) | 15,368 (0.99) | 15,733 (1.02) |

- The fork is `devbis/llvm-mcs51` 23.1.6, a backend for the 8051. The last column starts from the same LLVM IR as t51,
  the way Rust would reach it. Without that change to the pointers the reduced program takes 21,825 bytes, because the
  backend loads a constant address through two registers in RAM.
- About 229 bytes of t51 are stand-ins for the ROM functions.
- Fixed internal RAM: 71 bytes with t51, 24 with the fork, R0 to R7 not included. t51 needs at least 23; limited to 30,
  the reduced program takes 57.9 kB. The fork with 8 bytes in place of 24 takes 13,175 (1.07) for the reduced program
  and 16,700 (1.08) with waking. With its critical sections the former takes 13,717 (1.115).
- The receive path in Rust took 2262 bytes with t51, against 2247 for the C source. With the fork and references into
  internal RAM (an experiment) it took 1114 bytes with 24 bytes of registers in RAM, 1131 with 16 and 1335 with 8.

| Target | Needed |
|---|---|
| RTL8188E | at most 1.15 times SDCC. That leaves about 1.1 kB for new functions |
| MS2131 V2, whole port | at most 1.0087 times Keil. Out of reach by far today |

Seen in the output of t51: `mov dpl` and `mov dph` in place of `mov dptr` (6 bytes, not 3), DPTR and A loaded again with
the value they hold, `ljmp` to the next line, `ljmp` where `sjmp` reaches, 16-bit arithmetic for 8-bit values. Removing
the first three from the text of the assembly saves about a fifth (an experiment, not run). The rest needs values in
registers, not in fixed places.

The unused internal RAM comes from following the code of the boot ROM and of the firmware. It is not tested on the chip.

## Requirements

| ID | What | RTL8188E | MS2131 |
|---|---|---|---|
| R14 | Verdict on the size, measured against the reference, before anything else | yes | yes |
| R1 | Memory profile per image: sizes, ranges, holes, budgets. The link fails when one is exceeded | yes | yes |
| R2 | Raw binary and a map with symbols, besides Intel HEX | yes | yes |
| R3 | Interrupt handlers in Rust, with vectors, saved registers and RETI | entry and exit are assembly today | yes |
| R4 | Frames of code that can run at the same time never share a place | two tasks and three interrupts | main and interrupts |
| R5 | SFR bytes and bits without inline assembly, volatile | `EA`, `0x91`, `0xE8` | many |
| R6 | Volatile XDATA: ascending order of bytes, no access more or less | yes | yes |
| R7 | Critical sections that restore `EA` | yes | yes |
| R8 | Constants stay in CODE, also behind a reference. The memory of a pointer is known when linking, or the link fails; no choice at run time | small tables | several KiB |
| R9 | Statics at fixed XDATA and IDATA addresses | all state, some of it in IDATA | some |
| R10 | Start-up without a C file | own entry at `0x4000`, no clearing of RAM | full start-up |
| R11 | Size of the soft stack from the profile, none if it is not needed | none | yes |
| R12 | Delay loop with a fixed sequence of instructions | the ROM has one | yes |
| R13 | Inline assembly with one output of up to 4 bytes, and a memory clobber | useful | yes |
| R15 | Calls to functions outside the module, with the calling convention of SDCC, and with arguments in any registers for those in the ROM | yes | no |
| R16 | Frames on the hardware stack or in registers, so that fixed internal RAM stays within the profile | 9 bytes with R0 to R7 | useful |
| R17 | Mix with SDCC: `mcs51-ld` links a Rust part with the `.rel` files of C and assembly, both calling each other | yes, to move one part after the other | no |
| R18 | Internal RAM by address, below and above `0x80` | yes, it is shared with the ROM | yes |

Code banking of the MS2131 V3 is out of scope, but nothing may make it impossible later.

## Rules

- Existing tests keep passing: `cargo test`, `ctest`, `htest`.
- A failing test that builds comes first, then the implementation. Run in ucsim what can run there.
- R3 with R4, R8 and R16 are hard to reverse: one ADR each before the work.
- Firmware logic stays out of this repository. Fixtures for measuring are the exception and are never shipped.
