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
set -euo pipefail
rt=$(cd "$(dirname "$0")" && pwd); here=$rt/../../llvm; . "$here/pin.sh"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
for count in 24 16 8; do
  name=libmcs51rt; [ $count = 24 ] || name=$name-$count
  "$BUILD/bin/clang" -target mcs51 -Oz -ffreestanding -fno-builtin -ffunction-sections -fdata-sections \
    -mllvm -mcs51-registers=$count -mllvm -mcs51-relocatable-registers -DMCS51_RELOCATABLE_REGISTERS \
    -c "$SRC/llvm/lib/Target/MCS51/mcs51-runtime.c" -o "$work/runtime.o"
  "$BUILD/bin/llvm-ar" rcsD "$work/$name.a" "$work/runtime.o"
  mv "$work/$name.a" "$rt/$name.a"
done
