# Requirements of the firmwares that will use this toolchain

Two chips, each with an 8051 inside, want firmware in Rust. IDs R1 to R14 come from the MS2131 port and keep their
numbers; R15 to R18 come from the RTL8188E.

## Targets

| | RTL8188E (T cut), Wi-Fi | MS2131 V2, video capture |
|---|---|---|
| Program memory | 16 KiB at `0x4000`; 2 bytes are the checksum | `0x0000` up to at most `0xFC00`, length not `0x8000` |
| Start | the ROM of the chip calls `0x4000` | reset vector at `0x0000`, four interrupt vectors |
| Internal RAM | the ROM and its scheduler own it. At most 9 bytes at fixed places, the stack besides | 256 bytes, all ours; stack from `0x4B` in the stock firmware |
| XDATA | registers of the chip and RAM shared with the ROM, all at fixed addresses. Nothing placed by the compiler | RAM `0x0000`-`0x7FFF` without `0x1FD0`-`0x1FFF`; `0x8000`-`0x8FFF` paged SDRAM; `0xD000`-`0xFFFF` registers |
| Runs at the same time | two tasks that take turns, three interrupts | main and four interrupts of one priority |
| Calls | about 20 functions in the ROM, each with its own registers | none outside the image |
| Reference | open C source, built with SDCC 4.5.0 | stock firmware, built with Keil C51 |
| Budget | 15,271 bytes for compiled code (1111 bytes are assembly). The reduced C source takes 12,307 with SDCC | the stock firmware takes 63,958 of 64,512 bytes |

## Code size: the gate

Measured with whole programs, the same C source for both columns. Code and constants in bytes:

| RTL8188E program | SDCC | t51 | Ratio | t51, fixed internal RAM |
|---|---|---|---|---|
| normal | 15,265 | 26,145 | 1.71 | 71 |
| reduced: without Wi-Fi Direct and init offload | 12,307 | 24,225 | 1.97 | 71 |
| reduced, with waking the host | 15,497 | 30,553 | 1.97 | 71 |

About 229 bytes of the t51 column are stand-ins for the ROM functions. With all frames in XDATA the normal program takes
about 43 kB. The language is not the reason: one part takes 2247 bytes in C and 2262 in Rust, both with t51.

| Target | Needed |
|---|---|
| RTL8188E | at most 1.15 times SDCC. That leaves about 1.1 kB for new functions |
| MS2131 V2, whole port | at most 1.0087 times Keil. Out of reach by far today |

Seen in the output of t51: `mov dpl` and `mov dph` in place of `mov dptr` (6 bytes, not 3), DPTR and A loaded again with
the value they hold, `ljmp` to the next line, `ljmp` where `sjmp` reaches, 16-bit arithmetic for 8-bit values. Removing
the first three from the text of the assembly gave 19,586 in place of 24,208 bytes for the reduced program (an
experiment, not run). The rest needs values in registers, not in fixed places.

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
| R8 | Constants stay in CODE, also behind a reference | small tables | several KiB |
| R9 | Statics at fixed XDATA and IDATA addresses | all state, some of it in IDATA | some |
| R10 | Start-up without a C file | own entry at `0x4000`, no clearing of RAM | full start-up |
| R11 | Size of the soft stack from the profile, none if it is not needed | none | yes |
| R12 | Delay loop with a fixed sequence of instructions | the ROM has one | yes |
| R13 | Inline assembly with one output of up to 4 bytes, and a memory clobber | useful | yes |
| R15 | Calls to functions outside the module, with the calling convention of SDCC. Assembly wrappers then reach the ROM | yes | no |
| R16 | Frames on the hardware stack or in registers, so that fixed internal RAM stays within the profile | 9 bytes | useful |
| R17 | Mix with SDCC: a Rust part becomes a `.rel` file that links with C and assembly, both calling each other | yes, to move one part after the other | no |
| R18 | Internal RAM by address, below and above `0x80` | yes, it is shared with the ROM | yes |

Code banking of the MS2131 V3 is out of scope, but nothing may make it impossible later.

## Rules

- Existing tests keep passing: `cargo test`, `ctest`, `htest`.
- A failing test that builds comes first, then the implementation. Run in ucsim what can run there.
- R3 with R4, R8 and R16 are hard to reverse: one ADR each before the work.
- Firmware logic stays out of this repository. Fixtures for measuring are the exception and are never shipped.
