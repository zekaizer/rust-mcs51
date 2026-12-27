# Changelog

## 0.1.0 - unreleased

The first public version. rustc 1.100.1, LLVM 23.1.6-mcs51-20261120 with 162 patches.

### Known limits

- No image has run on a chip yet.
- No `f64`, no recursive linked lists, and most of `core::fmt` is refused.
- A program with recursion or with calls into a ROM must give the size of its stack.

### Sizes

| Program | Bytes | Against SDCC 4.5.0 |
|---|---|---|
| normal | 14,952 | 0.98 |
| reduced | 11,757 | 0.96 |
| reduced, with waking the host | 14,502 | 0.94 |
