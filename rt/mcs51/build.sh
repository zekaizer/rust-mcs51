#!/bin/bash
# usage: rt/mcs51/build.sh
# Builds rt/mcs51/libmcs51rt.a, the functions that compiled code calls for what the 8051 has no instructions for:
# multiplication, division and shifts of wide integers, f32, memcpy and so on. Needs llvm/build.sh to have run.
#
# The source is part of our LLVM (llvm/lib/Target/MCS51/mcs51-runtime.c), because both share calling conventions that no
# other compiler knows. For this reason the library belongs to one build of the compiler: run this again after each.
set -euo pipefail
rt=$(cd "$(dirname "$0")" && pwd); here=$rt/../../llvm; . "$here/pin.sh"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
"$BUILD/bin/clang" -target mcs51 -Oz -ffreestanding -fno-builtin -ffunction-sections -fdata-sections \
  -c "$SRC/llvm/lib/Target/MCS51/mcs51-runtime.c" -o "$work/runtime.o"
"$BUILD/bin/llvm-ar" rcsD "$work/libmcs51rt.a" "$work/runtime.o"
mv "$work/libmcs51rt.a" "$rt/libmcs51rt.a"
