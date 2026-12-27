# Interrupts

rustc knows no interrupt functions for this target: `extern "interrupt"` and `asm!` do not compile (ADR 0002). The
compiler back end takes handlers from data instead. `#[mcs51::interrupt]` writes this form; nobody else has to.

## Form

A static in the section `.mcs51.vector.N` that holds the address of the handler of interrupt N:

```rust
extern "C" fn tick() { /* ... */ }

#[used]
#[unsafe(link_section = ".mcs51.vector.1")]
static VECTOR: extern "C" fn() = tick;
```

- N is a decimal number from 0 to 31. Timer 0 is 1.
- The handler takes nothing and returns nothing.
- The static is not data: the program cannot read it or take its address.
- `#[used]` is necessary. LTO and `--gc-sections` keep the static, the handler and what the handler calls.
- With `#[unsafe(export_name = "...")]` a second handler for the same interrupt is a duplicate symbol.

C has the same form: `__attribute__((section(".mcs51.vector.1"), used)) static void (*const vector)(void) = tick;`

## Result

The static becomes `ljmp` to the handler. A handler that nothing else uses becomes the interrupt function itself.
Another one stays an ordinary function, and a new function `__mcs51_interrupt_N` calls it.

An interrupt function ends with `RETI`. It saves on the stack what it or the functions it calls change: A, B, DPTR, PSW,
R0 to R7 and the virtual registers, each only if it changes. A call that the compiler cannot see through, such as one
through a pointer or to another object file, counts as a change of everything that a function may change. With one
codegen unit or LTO that is rare.

Handlers run in register bank 0 like all other code. A second bank would save the pushes of R0 to R7; it is not
supported.

## Linker script

`mcs51-ld` places the vectors as `[interrupts]` in `mcs51.toml` says. A linker script of your own needs a slot for each
interrupt in use, on most chips at 3 + 8 * N:

```
.vector1 0x000b : { KEEP(*(.mcs51.vector.1)) }
```

The link fails when a handler has no slot, or when there are two for one interrupt.

The stack needs room for handlers on top of the deepest place of the program. `mcs51-ld` computes it: for each handler 2
bytes for the return address, the saved registers and what it calls. A handler interrupts only one of a lower priority,
and after a reset all have the same. So the deepest handler alone counts, unless the image has an instruction that writes
to a register for priorities (`[interrupts] priority_registers`). Then the deepest handlers count, one for each priority
that the chip has (`[interrupts] priorities`).

They also do when the linker cannot be sure: the profile does not name the registers or lists functions outside of the
image, code outside of the image starts it or calls a function in `.mcs51.interrupt.NAME`, or a part of the program has
no known depth. A handler that executes `reti` in a function it calls and then goes on counts in addition to these,
once. The report `name.size` says how many count and why.

## What the program must do

- Data that a handler shares with other code needs a critical section, except for single bytes: volatile ones, or
  `AtomicU8`, `AtomicI8` and `AtomicBool`. Those have `load` and `store` only, one instruction each. An access to more
  than one byte, or a change such as `fetch_add`, is more than one instruction.
- A volatile read, a change and a volatile write of a special function register stay three steps, because an instruction
  such as `inc P1` reads the latch and not the pins. The crate has functions for the single instruction.

`corpus/run.py --interrupts` runs the cases of the corpus with a handler after every instruction.
