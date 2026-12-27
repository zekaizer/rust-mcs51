# C and assembly from SDCC

`mcs51-ld` links object files (`.rel`) and libraries of SDCC 4.5.0 together with Rust. It reads them, writes an ELF file
for each one into the folder `<output>.sdcc/`, and passes those to `ld.lld`. ADR 0006 has the reasons.

`extern "C"` is the calling convention of SDCC. C and Rust call each other with it, also through pointers:

```c
extern unsigned int checksum(const unsigned char *data, unsigned char length);  /* in Rust */
__xdata volatile unsigned char ready;
void show(unsigned int value, unsigned char digits) { /* ... */ }
```

```rust
unsafe extern "C" {
    fn show(value: u16, digits: u8);
    static mut ready: u8;
}
#[unsafe(no_mangle)]
extern "C" fn checksum(data: *const u8, length: u8) -> u16 { /* ... */ }
```

## Pass the files

From a build script, in the crate of the program or in one that it depends on:

```rust
println!("cargo::rustc-link-arg=part.rel");          // an object, only in the crate of the program
println!("cargo::rustc-link-lib=static=part");       // libpart.a, made with sdar; becomes a part of the crate
println!("cargo::rustc-link-search=/usr/share/sdcc/lib/small");
println!("cargo::rustc-link-lib=long");              // liblong.lib, stays where it is
```

`-l NAME` finds `libNAME.a`, `NAME.lib` or `libNAME.lib` in the folders of `-L`. The linker looks at the contents of a
file, not at its name.

A project in C changes only its last step. The program is linked by `mcs51-ld`, which is in `lib/rustlib/<host>/bin` of
the toolchain, with a Rust crate of the type `staticlib`:

```
sdcc -mmcs51 -c main.c
cargo build --release
mcs51-ld -o prog.elf -L . main.rel libpart.a -L /usr/share/sdcc/lib/small -l mcs51 -l long
```

One of the folders after `-L` has the profile `mcs51.toml`. The results are those of every link: `prog.hex`, `prog.bin`,
`prog.map` and `prog.size`.

The libraries of SDCC are never added on their own. A program needs

- `mcs51` for calls through pointers and for handlers in C that call functions,
- `libint`, `liblong`, `liblonglong` and `libfloat` for arithmetic,
- `libsdcc` for the C library.

All objects must have the same memory model, small or large.

## Names

SDCC puts `_` before every name of C. Rust does the same with

- each function that is `extern "C"`, `"C-unwind"` or `"system"`,
- each `static` that has a name of its own: with `#[no_mangle]` or `#[export_name]`, or in an `extern` block,

so both sides write the name of C, in `#[link_name]` and `#[export_name]` too. Two kinds of names stay as they are:

- Functions with the convention of Rust, such as `unsafe extern "Rust" { fn swap(); }`. Use this form for assembly that
  has names without `_`.
- Names that begin with `\x01`, a mark that is not part of the name: `#[link_name = "\x01__start"]`.

`compiler_builtins` and `core` keep their names and the convention of LLVM. So `memcpy` in an `extern "C"` block is the
one of the C library, `_memcpy`, and does not get in the way of the one that the compiler calls. The latter, from the
runtime library of this toolchain, is behind functions of `core` such as `copy_nonoverlapping` and `CStr::from_ptr`.

## Types

| Rust | C |
|---|---|
| `u8`, `i8`, `u16`, `i16`, `u32`, `i32`, `u64`, `i64` | `unsigned char`, `signed char`, `unsigned int`, `int`, `unsigned long`, `long`, `unsigned long long`, `long long` |
| `bool` | `_Bool`, not `__bit` |
| `f32` | `float`, and `double`, which is the same type in SDCC |
| `*const T`, `*mut T`, `&T`, `&mut T`, `Option<&T>` | `T *` without the name of a memory, as a parameter or result |
| `mcs51::ffi::XdataPtr<T>`, `CodePtr<T>` | `__xdata T *`, `__code T *` |
| `mcs51::ffi::IdataPtr<T>`, `PdataPtr<T>` | `__idata T *` and `__data T *`, `__pdata T *` |
| `mcs51::ffi::GenericPtr<T>` | `T *` in a structure, an array or behind another pointer |
| `extern "C" fn(u8)`, `Option<extern "C" fn(u8)>` | `void (*)(unsigned char)` |
| `extern "C" fn(u8, u8)` | `void (*)(unsigned char, unsigned char) __reentrant` |

A function with a convention other than that of SDCC, such as one that C51 of Keil has compiled, is no `extern "C"`
function. `mcs51::ffi::Registers` calls it at its address, with each argument in the register that you name.

These are errors, with the name of the function and the reason: a structure, union or array by value, variable
arguments, `f64`, `u128`, and a parameter that is a `__bit` in C. Pass a pointer to the structure.

**Pointers.** `T *` has 3 bytes in SDCC, the last of which names the memory. A pointer has 2 bytes in Rust. The compiler
adds the byte in a call and removes it:

- Rust gives C the pointer to a variable or to a constant, and C reads it from the right memory.
- C must give Rust a pointer to the memory that references have, `ram` in the profile, because the pointer in Rust does
  not say which one it is. With any other the program stops where Rust gets the pointer. Copy a string in CODE to RAM
  first. The same holds for a call in Rust through an `extern "C" fn` pointer. The null pointer of C is that of Rust.
- Only parameters and results are converted. A `T *` inside of a structure, or behind another pointer, has 3 bytes there
  and is a `GenericPtr<T>` in Rust.
- A pointer that names its memory, such as `__xdata char *`, is another type, of 1 or 2 bytes. The crate `mcs51` has
  types for them in its module `ffi`. They are made from pointers and references of Rust; the program does not link if
  one leads to another memory. The handles `Xdata`, `Idata` and `Code` convert to them, but are no types for C.

**Enums.** `#[repr(C)]` is that of SDCC: one byte if the values fit, with a sign only if one of them is negative, or
else two. A value above 32767 does not compile, because it is an `isize` in Rust. SDCC takes those up to 65535 in two
bytes, unless one is negative, and any other in four: use `#[repr(u16)]`, `#[repr(u32)]` or `#[repr(i32)]`.

**Variables.** A `static` in an `extern` block has to be in the memory that references have, `ram` in the profile. The
program does not link if C has it in another one:

```text
error: static '_counter' is in XDATA, but its declaration means internal RAM
```

For such a variable, call a function in C that returns its address, an `XdataPtr<T>` for example.

## Where the arguments are

The first argument and the result are in registers. The others are in the variables `_f_PARM_2`, `_f_PARM_3` and so on,
or on the stack for a function that is `__reentrant`. The linker finds out which from the object files, so Rust does not
say it:

- If C defines `f`, the object defines the variables too. Without them, they are on the stack.
- If Rust defines `f` and C calls it, the object refers to the variables, and the linker makes them, in internal RAM for
  the small memory model and in XDATA for the large one.

So the declaration in C has to say `__reentrant` where the definition does, and only there. `--stack-auto` says it for
all functions, so objects with and without it can share only those that say it themselves or have one parameter at most.
`--int-long-reent` says it for the functions of arithmetic. Both need the libraries of SDCC in its folders
`*-stack-auto`.

SDCC does not compare the declarations of two files, but the linker does so for the place of the arguments:

- C passes arguments on the stack, and the function takes them from variables. No object file says so, but the machine
  code shows it: the caller pushes bytes before the call and drops them after it. This is an error.
- C passes arguments in variables, and the function takes them from the stack or has fewer. This is an error, as the
  symbol `_f_PARM_2` is missing.
- C calls the function, but does neither. This is a warning, as the function may not need what it does not get: the
  declaration is `f()`, or is `__reentrant` and has only a `__bit` behind the first parameter.

SDCC has no calls through pointers with more than one argument unless the type is `__reentrant`. Rust does the same:
there, all arguments but the first are on the stack. Never take the address of a C function that has more parameters and
is not `__reentrant` in C. SDCC lets a `__reentrant` pointer have it. The linker warns, even if the program only compares
the address, but not for a `static` function. Rust can take such an address, and the compiler then makes a second
entrance for the function.

A function in Rust with such variables is not reentrant for C: C code that a handler runs and C code that `main` runs
must not both call it. The link fails if they do, see "Contexts". Direct calls in Rust do not use the variables.

## What becomes of each area

| Area | Section | Place |
|---|---|---|
| `CSEG`, `HOME`, own areas in CODE | `.text.MODULE.AREA` | with the code of Rust |
| `CONST` | `.mcs51.code.rodata.*` | with the code |
| `GSINIT` | `.mcs51.start.init.*` | in the startup code, after memory is cleared and copied, before `main` |
| `DSEG`, own areas in internal RAM | `.mcs51.data1.bss.*` | internal RAM below 0x80 |
| `OSEG` | `.mcs51.data1.bss.MODULE.OSEG.N` | the same, at one place for all objects if possible |
| `ISEG` | `.mcs51.data2.bss.*` | internal RAM |
| `BSEG` | `.mcs51.bit.bss.*` | bits of 0x20 to 0x2f. Sizes and addresses count bits |
| `XSEG`, own areas in XDATA | `.mcs51.xdata.bss.*` | XDATA |
| `XISEG` with the values of `XINIT` | `.mcs51.xdata.init.*` | XDATA, copied by the startup code |
| absolute areas in CODE | `.mcs51.code.at.*` | their address |
| absolute areas in RAM, `REG_BANK_n`, `BIT_BANK` | none | reserved, see below |

`SSEG` and the startup code of SDCC are left out: the profile and the startup code of this toolchain take their place.
SDCC puts the vectors into the object with `main`. Each handler there becomes a section `.mcs51.vector.N`, like one of
the compiler.

### OSEG

SDCC puts the parameters and locals of a function that calls no other into `OSEG`, and `sdld` puts the `OSEG` of all
objects at one place. This linker does so too if it is safe. If not, each object has bytes of its own. There is nothing
between the two. The objects cannot share the bytes in these cases:

- Two contexts can run functions of two objects at the same time (see Contexts).
- A function overwrites what another one still needs. SDCC does not look into inline assembly, so a function that calls
  others there has its variables in `OSEG` all the same. The linker follows the values through the machine code.
- The linker does not know all calls: the depth of a stack is not known, or a handler lets others in before it ends.

`prog.size` says what became of it:

```
OSEG: 21 bytes, which 3 objects share. Apart they would take 37
```

```
OSEG: 37 bytes for 3 objects. They could share 21, but two contexts can run _one and _three at the same time
  program: _main -> _one
  interrupt 1: _timer -> _three
```

The second case is an error only if the internal RAM is too small, and then the message has the reason too. Compile one
of the functions as `__reentrant` or with `#pragma nooverlay`, or protect it.

The functions of one object share their bytes in the `.rel` file already, and the linker cannot change that. Inline
assembly that calls a function of the same object needs `#pragma nooverlay`. The linker does not notice if it is missing.

## Internal RAM

The linker keeps these bytes free of other variables, if an object in the program needs them:

- register banks 1 to 3. The profile must leave them to variables, and `[iram] registers` must be elsewhere;
- variables with an initial value at a fixed address (`__data __at`);
- one byte that all objects share for bits in registers, and the bytes for bit variables behind it. They are next to
  each other, as high as possible in 0x20 to 0x2f.

`prog.size` counts them as `banks, bits, fixed`.

## Stack

The link computes the depth of the stack for C as it does for Rust, `--stack-auto` included. Two things differ:

- Nothing in an object of SDCC says what a call through a pointer reaches. The linker takes each function whose address
  the program uses, whatever its parameters are. Of those in Rust it takes the ones that C can call: `extern "C"`, or
  without parameters and result. So the report can show more than the program uses. If one of these functions makes such
  a call itself, that is a recursion, and an error that names the call.
- If code goes to an address that it has read from a variable, the linker takes that for such a call. In C only `longjmp`
  returns this way, and it is an error, as it also moves the stack pointer.

What the linker cannot follow is an error that says where. `[stack] size` in the profile replaces the computation.

## Contexts

A function in C that is not `__reentrant` has its parameters after the first one, and locals, at fixed places. The link
fails if a context (`docs/contexts.md`) can interrupt it there and runs it as well, or runs another function of the same
object that has its own at the same place in `OSEG`:

```
error: two contexts can run _add at the same time, but its parameters or locals have a fixed place
  program: _main -> _add
  interrupt 1: _timer -> _add
```

Compile the function as `__reentrant`, or call it only while interrupts are off, from before the first parameter is
written until it returns, and say so in the profile:

```toml
[interrupts]
protected = ["_add"]    # the names of the symbols; what only these functions call counts as protected too
```

- The same holds for a function in Rust that C code in both contexts calls, if it has more than one parameter. Declare it
  as `__reentrant` in C, or use `protected`. Such a function has read its arguments before it does anything else, so
  tasks may share it, and wait in it.
- Handlers interrupt the program and the tasks, and other handlers if the program sets priorities. Tasks take turns, so
  between them only the functions count from which a task can go on to another. There `protected` changes nothing.
- A function that is `__reentrant` finds its locals on the stack through `_bp`, and a switch does not keep that. So the
  link fails if two tasks can switch in functions of C that have changed `_bp`. Main counts as a task. Switch outside of
  such a function. One task may do it, and all may in functions that need no `_bp`.
- This holds for the libraries of SDCC too. Those in its folders `*-stack-auto` are for objects compiled with
  `--stack-auto`.
- The linker does not know when interrupts are on. A function that `main` calls before it turns them on, and a handler
  later, is an error until it is `protected`.
- An object does not name `static` functions. The message gives the address of one instead, and `protected` cannot name
  it: leave out `static`.
- Nor does it name `static` variables. The linker takes one for a local if the function always writes it before it reads
  it, or passes its address on. If two contexts may really do that, use `protected`, or declare the variable outside of
  the function without `static`.
- What the linker cannot follow for the depth of the stack, it cannot check here either. If the profile gives the size
  of that stack, the program links with a warning that names the context.

The link also fails if a handler in C gets to Rust, as it does not save the virtual registers. Write such a handler in
Rust and call the C code from there. `protected` does not change this.

## Fixed addresses in CODE and XDATA

The linker does not move other things out of the way. Leave a hole in the profile:

```toml
[code]
ranges = [[0x0000, 0x07ff], [0x0803, 0x1fff]]   # for __code __at(0x0800) char version[3]
```

An overlap is an error.

## Errors

An object that needs something else is an error with the file and the line, such as
`part.rel:13: the area PSEG (1 bytes) is not supported`. For a member of a library it is one only if the program uses the
member. Not supported are

- variables in PDATA, and with them `--model-medium`;
- `--model-huge` and `--xstack`;
- parts of the startup code, `GSINIT0` to `GSINIT5`, and a function `__sdcc_external_startup`;
- areas of your own with `OVR`, and absolute areas in bits or PDATA;
- bits of a variable in assembly (`name[0]`) that has no fixed address.

`[startup] copy = false` or `clear = false` in the profile rejects C variables as it does those of Rust.

## What the linker does not check

Nothing warns about these things, as an object file does not say them.

- **Variables without an initial value at a fixed address.** The file has only a number, as for a register. Leave a hole
  for them in `[iram]` or `[xdata]`. The startup code does not clear them. In Rust, use a handle such as
  `Xdata::new(0x8000)`: a `static` in an `extern` block would be the byte of internal RAM at that address with
  `ram = "idata"`, and is an error with `ram = "xdata"`.
- **The types.** The declarations on both sides have to agree. `__using` on a function that is no handler is one of the
  things that do not fit: it looks for its first argument in the registers of another bank.
- **The memory of a variable of Rust.** C has to declare a `static mut` as `extern __xdata` with `ram = "xdata"`, and as
  `extern __idata` or `extern __data` with `ram = "idata"`. With another memory C uses the wrong one.
- **Calls in assembly.** Assembly has to pass the arguments where the function takes them from.
- **The interrupt of a handler** in an object without `main`. Add the vector in an assembly file for `sdas8051`: an area
  `.mcs51.vector.N` becomes the section of that name.

  ```
  .globl _timer
  .area .mcs51.vector.1 (CODE)
  ljmp _timer
  ```
