# 7. Code that runs at the same time

Date: 2026-12-26

## Status

Accepted. Covers R3, R4 and R7. `docs/contexts.md` describes the interface.

## Context

Interrupt handlers work (`docs/interrupts.md`), and with `ram = "xdata"` the backend keeps the fixed places of their
locals apart from those of main. It knows no other code that runs at the same time: tasks that take turns, each with a
stack of its own, and functions called by an interrupt whose entry is assembly. It takes both for a part of main, and
their results are wrong without a message (`task-shared-function.ll` and `interrupt-assembly.c` in `corpus/cases/abi`).
The stack of a task is not checked either.

What the choices cost, with 24 virtual registers and `ram = "xdata"`:

| | Code | Internal RAM |
|---|---|---|
| Handler that changes no register, entry and exit | 1 byte, 6 cycles | 2 bytes of stack |
| Handler that calls something the backend cannot see through | 61 to 69 bytes, 66 to 74 cycles | 17 to 19 bytes of stack |
| The same with a register bank of its own (computed) | 5 to 13 bytes less, but a second copy of all it calls, as code names R0 to R7 by address | 8 bytes at a fixed place |
| Function with a buffer, called by main and a handler: locals on the stack | 202 bytes | 14 bytes of stack more in each |
| The same: a copy for each, locals in XDATA (computed) | 400 bytes | |
| Two jobs that wait for a timer and the serial port: state machines | 490 bytes | 18 bytes of stack |
| The same: two stacks | 718 bytes | 62 bytes of stack |
| The same: `async`, on one stack | 959 to 1138 bytes | 24 to 48 bytes of stack |

## Decision

- **Contexts.** Main, each handler and each task is a context. A static that holds the address of its first function
  names it: in `.mcs51.vector.N` a handler, as today, in `.mcs51.interrupt.NAME` a function that a foreign interrupt
  entry calls, in `.mcs51.task.NAME` a task.
- **Locals.** A handler can start at any instruction of main, of a task and of any other handler. Tasks change places
  only where one gives up the processor. A function that can be alive in two contexts at once has its locals on the
  hardware stack. All others have fixed places that nothing else alive at the same time uses. Functions are not copied
  for this.
- **Registers.** Handlers stay in register bank 0 and save on the stack what they change.
- **Shared data.** `critical-section` protects everything larger than a byte and restores `EA`. For bytes the target
  gets `AtomicU8`, `AtomicI8` and `AtomicBool` with `load` and `store` only, one instruction each.
- **Tasks.** The crate `mcs51` gives the start of a task and the switch, not a scheduler. The switch exchanges SP and
  nothing else; the compiler saves what the task still needs. Stacks do not move, so references to locals stay valid.
  The switch is `unsafe` because it must not happen in a critical section. `async` stays possible and needs nothing from
  us.
- **Stack.** `mcs51-ld` computes the depth of each task, adds the handlers to each, and places the stacks behind the
  variables. The profile names a task (`[tasks.NAME]` with `range` or `size`) only if its stack has a fixed place or an
  unknown depth. A budget for every task in the profile would put the program into the crate of the chip.
- **Priorities.** `[interrupts] priorities` says what the chip has. SFRs are written by direct address only, so the
  linker sees whether the image sets a priority. If it does not, and nothing else starts the image, the deepest handler
  alone counts.

## Consequences

- A function that becomes shared can stop linking: its locals move to internal RAM, and a `dyn` call that gets pointers
  to them and to XDATA has no single memory. The message names both.
- Each stack needs room for the handlers. Where internal RAM is short, state machines or `async` are the way.
- The names of the sections and of the switch become an interface for C and assembly.
- Handlers of the same priority do not share places for locals, although they could. That costs XDATA only.
- Crates that need `fetch_add` or `compare_exchange` do not compile.
- Some chips take an interrupt even one instruction after `EA` is cleared, for example the C8051F12x. The crate of such
  a chip turns off the feature `critical-section` of `mcs51` and implements it itself.
