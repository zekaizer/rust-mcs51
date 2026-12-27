# Code that runs at the same time

Main, each interrupt handler and each task is a context (ADR 0007). The compiler and the linker have to know them all: a
context that they do not know loses its locals to others, and its stack is not checked. The crate `mcs51` writes the
forms below. C and assembly can write them too.

## Naming a context

A static that holds the address of the first function of the context, in a section that says what it is:

| Section | First function |
|---|---|
| `.mcs51.vector.N` | the handler of interrupt N, see `docs/interrupts.md` |
| `.mcs51.interrupt.NAME` | an ordinary function that an interrupt entry in assembly or outside of the image calls |
| `.mcs51.task.NAME` | the function that a task begins with. It never returns |

- NAME has letters, digits and underscores. A program has one task of a name.
- The static is not data: the program cannot read it or take its address. It needs `#[used]`.
- A function in `.mcs51.interrupt.NAME` stays in the image even if nothing there calls it.

## Records in `.mcs51.calls`

The compiler tells the linker in the section `.mcs51.calls`, which is not part of the image. A record is an address, two
bytes with the low one first, and a text that ends with a zero. Besides `function` and `call`, which describe calls
through pointers, there are:

| Text | The address is that of |
|---|---|
| `task NAME` | the first function of a task |
| `interrupt NAME` | a function named in `.mcs51.interrupt.NAME` |
| `switch N` | a function that puts another value into SP and returns on the stack of another task. N bytes of the old stack are in use at that moment, the return address included |
| `locals N WHY` | a function that has N bytes of locals on the stack because it can be active more than once: it calls itself, or two contexts reach it. WHY says it for a reader |

Assembly writes the record itself: `.section .mcs51.calls; .short swap; .asciz "switch 2"`.

Locals have fixed places in XDATA if `ram = "xdata"`, and only those of functions with the record `locals` need internal
RAM. `prog.size` lists them, the largest first:

```
locals on the stack:   4  app::mix, as interrupt 'tick' and main both reach it
```

## Giving up the processor

`u8 __mcs51_task_switch(u8 sp)` in the runtime library puts `sp` into SP and returns there. On the other stack the same
call returns the old SP, so whoever goes on can store it for the one that stopped. Everything else that a function may
change is lost. A new task begins with that value as well.

The compiler takes a call for a point where other tasks run if it is this one, or if it goes to a function that is
neither in the program nor in the runtime library. At every other point only interrupts can come.

A handler must not switch, as it runs on the stack of what it interrupts: the link fails if one gets to a function with
the record `switch N`, and `[interrupts] protected` does not change this. If the linker cannot follow a handler to its
end and the profile gives the sizes of the stacks, it warns that the handler may do so.

## Functions in C

Those of SDCC can have parameters and locals at fixed places. The link fails if two contexts can use the same ones at the
same time, see `docs/sdcc.md`.

## Stacks

`mcs51-ld` computes the bytes that each task needs, handlers included, and places the stacks behind the variables, that
of main behind them. Their places are the symbols `__mcs51_task_NAME_stack_start` and `__mcs51_task_NAME_stack_end`, with
the meaning of `__mcs51_stack_start` and `__mcs51_stack_end`. The first two bytes hold the address where the task begins.
Rust declares these symbols, like the function above, in an `unsafe extern "Rust"` block: names in `extern "C"` get a `_`
in front.

```toml
[tasks.blink]
range = [0x80, 0x9f]    # a fixed place, or
size = 32               # a size, if the depth is not known
```
