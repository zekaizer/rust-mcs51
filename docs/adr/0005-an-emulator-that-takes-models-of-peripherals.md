# 5. An emulator that takes models of peripherals

Date: 2026-12-26

## Status

Accepted.

## Context

Firmware is mostly code that talks to peripherals, and those differ from chip to chip. Testing it on the chip each time
needs the board and cannot run with every change. The tests of this repository run in ucsim 0.8.15. It has the timers,
the ports and the serial port of the 8052, which is enough to test a compiler, but not what a chip adds to them.

What exists was checked for a way to add a peripheral:

| | Finding |
|---|---|
| ucsim, breakpoints that change a register | In two short trials one repeated the same event until ucsim aborted, the other took 5 seconds for 48 clocks |
| ucsim, a peripheral of our own | C++ classes compiled into the program: each firmware project would maintain its own ucsim |
| crate `i8051` 0.25.0 | Traits for registers and XDATA. No instruction times, no sleep modes, five fixed interrupts without priorities, and a device cannot change when it is read, as a FIFO does |
| crate `litz-8051` 0.17.0 | One chip, the STC89C52RC with 8 KiB of code. No trait for other peripherals |
| crate `intel_mcs51_cpu` 0.1.1 | GPL-3.0, while the licence of this repository is still open. Not examined further |

Adding what `i8051` lacks would change its step function, its interrupts and its traits, which is most of what it has
besides the table of instructions.

## Decision

- The repository gets an emulator of its own, the Rust library `mcs51-emu`, with a program that runs an image.
- It holds the processor, the peripherals of the 8052 and the trait `Device`. A device answers when the program reads or
  writes a register, lets time pass and asks for interrupts. The peripherals of the 8052 use the same trait.
- The model of a chip lives in the project that has the firmware. No value of one chip is in the emulator.
- What a program can only do by mistake ends the run with an error: executing memory without code, using memory that the
  chip does not have, or whatever a model declares wrong. RAM does not start as zero.
- ucsim stays as the reference. Tests run the same programs on both, and where the two differ, the manual of the MCS-51
  decides.

## Consequences

- A firmware project can test its drivers with `cargo test`, without the chip, and look into the model from the test.
- A model is only as right as what someone has observed on the chip. New peripherals still need the chip once, and so
  does a release.
- Clocks are counted for each instruction from a table. A chip with other timings needs its own table, and waits for a
  slow memory or a shared bus are not modelled.
- `Device` is an interface that other projects build on. A change to it breaks their models.
- We maintain a processor model. The comparison with ucsim has to run whenever it changes.
