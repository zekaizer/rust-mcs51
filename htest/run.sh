#!/bin/bash
# usage: htest/run.sh file.c  -> clang(msp430)->t51 vs host gcc oracle
LLVM=${LLVM:-/usr/lib/llvm-22}
F=$1; D=$(cd "$(dirname "$0")" && pwd); B=$(basename $F .c); W=$D/w/$B; rm -rf $W; mkdir -p $W
CF="-mmcs51 --model-large --std-c11"
gcc -O1 -ffp-contract=off -fno-builtin-fmod -fno-builtin-fmodf -lm -DHOST $D/$F -o $W/host -lm && X=$($W/host) || { echo "$B HOST-FAIL"; exit; }
cd $W
$LLVM/bin/clang --target=msp430-none-elf -Oz -ffreestanding -I$D -S -emit-llvm $D/$F -o t.ll 2>clang.log || { echo "$B CLANG-FAIL $(head -3 clang.log)"; exit; }
$D/../target/debug/t51 $EXTRA t.ll > t.asm 2>t51.log || { echo "$B T51-REJECT: $(head -c 200 t51.log)"; exit; }
sdas8051 -plosgff t.asm > as.log 2>&1 || { echo "$B ASM: $(head -3 as.log)"; exit; }
sdcc $CF -DT51 -c $D/../ctest/main.c -o m.rel >/dev/null 2>&1
sdcc $CF $LDX m.rel t.rel -o t.ihx > ld.log 2>&1 || { echo "$B LINK: $(head -3 ld.log)"; exit; }
h=$(grep -E " _halt\b" t.map | awk '{print $2}')
T=$(printf "break 0x${h: -4}\nrun\ndump xram 0x7c00 0x7cff\nquit\n" | timeout 300 s51 -t 8052 t.ihx 2>&1 | grep -E "^0x7c" | cut -c 29-51 | tr -s ' \n' ' ')
n=${#X}; T=$(echo $T | cut -c1-$n)
rom=$(grep -E "ROM/EPROM/FLASH" t.mem | awk '{print $4}')
if [ "$T" == "$X" ]; then echo "$B PASS  ROM=${rom}B"; else echo "$B FAIL"; echo "  exp $X"; echo "  t51 $T"; fi
