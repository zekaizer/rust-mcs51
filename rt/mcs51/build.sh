#!/bin/bash
# usage: rt/mcs51/build.sh
# Builds rt/mcs51/libmcs51rt.a, the functions that compiled code calls for what the 8051 has no instructions for:
# multiplication, division and shifts of wide integers, f32, memcpy and so on. Needs llvm/build.sh to have run.
#
# The source is part of our LLVM (llvm/lib/Target/MCS51/mcs51-runtime.c), because both share calling conventions that no
# other compiler knows. For this reason the library belongs to one build of the compiler: run this again after each.
#
# libmcs51rt-16.a and libmcs51rt-8.a are the same for programs with fewer virtual registers than 24. The linker says where
# they are, with the symbol __mcs51_registers.
#
# The machine code is for either memory of a plain pointer; the compiler refuses to make it from a function that follows
# one. The string functions do, so they are bitcode, which ld.lld compiles with the program and its -mcs51-ram.
# The linker takes single functions from the library, so they do not share code: a program that uses one would get the
# shared code as well.
set -euo pipefail
rt=$(cd "$(dirname "$0")" && pwd); here=$rt/../../llvm; . "$here/pin.sh"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
clang=("$BUILD/bin/clang" -target mcs51 -Oz -ffreestanding -fno-builtin)
"${clang[@]}" -emit-llvm -c "$SRC/llvm/lib/Target/MCS51/mcs51-strings.c" -o "$work/strings.bc"
for count in 24 16 8; do
  name=libmcs51rt; [ $count = 24 ] || name=$name-$count
  "${clang[@]}" -ffunction-sections -fdata-sections -mllvm -enable-machine-outliner=never \
    -mllvm -mcs51-registers=$count -mllvm -mcs51-relocatable-registers -DMCS51_RELOCATABLE_REGISTERS \
    -c "$SRC/llvm/lib/Target/MCS51/mcs51-runtime.c" -o "$work/runtime.o"
  "$BUILD/bin/llvm-ar" rcsD "$work/$name.a" "$work/runtime.o" "$work/strings.bc"
  mv "$work/$name.a" "$rt/$name.a"
done
