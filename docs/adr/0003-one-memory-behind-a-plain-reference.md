# 3. One memory behind a plain reference

Date: 2026-12-26

## Status

Accepted. Covers R8 and R16. R3 with R4 needs an ADR of its own.

## Context

The 8051 reaches internal RAM, XDATA and CODE with different instructions, and the same number is a valid address in
each. A Rust reference does not say which memory it means. Chips differ in what they have: 128 or 256 bytes of internal
RAM, XDATA or none, XDATA that the compiler may use or that belongs to the hardware.

- A pointer that carries its memory does not fit: rustc rejects 3 bytes, and `core` breaks when a pointer is wider than
  `usize`.
- All references in XDATA is impossible on chips without XDATA the compiler may use.
- Address windows, with a choice at run time where the memory is unknown, took 5688 bytes for a test crate against 5449
  with a single memory. R8 forbids the choice at run time.

The backend also wants virtual registers in internal RAM. Fewer of them leave more RAM to the program and make the code
larger. One example, the receive path of a Wi-Fi firmware in Rust, against 1036 bytes for its C original with SDCC:

| Virtual registers | Bytes | Ratio |
|---|---|---|
| 24 | 1114 | 1.08 |
| 16 | 1131 | 1.09 |
| 8 | 1335 | 1.29 |

## Decision

- A plain reference or pointer means the RAM that the profile of the chip names: XDATA, or internal RAM.
- Everything else goes through types of a support crate: `Sfr`, `Idata<T>`, `Xdata<T>`, `Code<T>`. They take addresses
  as numbers and compile to the one matching instruction.
- Constants stay in CODE. Where every path to an access leads to constants, a plain reference reads CODE. Where it could
  be a constant or RAM, the link fails and names the constant. The compiler never chooses at run time.
- A fixed address outside the RAM of the profile, used as a plain pointer, fails the link.
- The profile gives the place and the number of the virtual registers. The default is 24 bytes.
- The profile says where frames live: at fixed places in XDATA, or on the hardware stack in internal RAM.
- The profile gives a stack budget to each task and interrupt. The link fails when the deepest call exceeds it, or when
  recursion or a call through an unknown pointer leaves the depth open.
- Giving up the processor to another task is `unsafe`: every register is lost, and no reference to a local may be alive,
  because a scheduler may move stack frames.

## Consequences

- Code of `core` that takes strings and RAM through the same function, `core::fmt` above all, does not link unless the
  program copies those constants to RAM. A panic aborts without a message.
- A library that casts numbers to pointers works only where they lie in the RAM of the profile.
- With frames on the hardware stack, internal RAM limits the depth of calls: at most 256 bytes for registers, virtual
  registers, variables and every stack.
- With frames at fixed places, functions that both main and an interrupt call need a rule, in the ADR for R3 with R4.
- `docs/requirements.md` has two chips as examples: the RTL8188E with references and frames in internal RAM, the MS2131
  with both in XDATA.
