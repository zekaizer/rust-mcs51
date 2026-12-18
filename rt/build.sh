#!/bin/sh
# Build the t51 soft-float runtime (compiler-rt builtins + sat/fmod helpers) as msp430 IR.
# usage: rt/build.sh /path/to/compiler-rt/lib/builtins
set -e
LLVM=${LLVM:-/usr/lib/llvm-23}
B=$1; cd "$(dirname "$0")"
python3 sat.py > sat.c
FILES="addsf3 adddf3 subsf3 subdf3 mulsf3 muldf3 divsf3 divdf3 comparesf2 comparedf2 fixsfsi fixsfdi fixdfsi fixdfdi fixunssfsi fixunssfdi fixunsdfsi fixunsdfdi floatsisf floatsidf floatdisf floatdidf floatunsisf floatunsidf floatundisf floatundidf extendsfdf2 truncdfsf2 fp_mode"
for f in $FILES; do $LLVM/bin/clang --target=msp430-none-elf -Oz -ffreestanding -fno-builtin -I$B -c -emit-llvm $B/$f.c -o $f.bc; done
for f in sat fmod libm; do $LLVM/bin/clang --target=msp430-none-elf -Oz -ffreestanding -fno-builtin -c -emit-llvm $f.c -o $f.bc; done
rm -f rt51.bc; $LLVM/bin/llvm-link *.bc -o rt51.bc.tmp && mv rt51.bc.tmp rt51.bc
