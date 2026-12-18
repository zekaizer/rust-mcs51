#!/bin/bash
# usage: fuzz.sh SEED_FROM SEED_TO   -> one line per seed, failures kept in fail/
LLVM=${LLVM:-/usr/lib/llvm-23}
D=$(cd "$(dirname "$0")" && pwd); CF="-mmcs51 --model-large --std-c11"
sim() { local h=$(grep -E " _halt\b" $1.map | awk '{print $2}'); printf "break 0x${h: -4}\nrun\ndump xram 0x7c00 0x7c2f\nquit\n" | timeout 20 s51 -t 8052 $1.ihx 2>&1 | grep -E "^0x7c" | cut -c 29-51 | tr -s ' \n' ' '; }
mkdir -p $D/fail $D/w; sdcc $CF -c $D/../ctest/main.c -o $D/w/ref_m.rel >/dev/null 2>&1; sdcc $CF -DT51 -c $D/../ctest/main.c -o $D/w/m.rel >/dev/null 2>&1
for s in $(seq $1 $2); do
  W=$D/w/$s; mkdir -p $W; cd $W; python3 $D/gen.py $s > f.c
  st=""
  refok=1
  sdcc $CF -c f.c -o ref_t.rel >ref.log 2>&1 && sdcc $CF ../ref_m.rel ref_t.rel -o ref.ihx >>ref.log 2>&1 || refok=0
  if [ -z "$st" ]; then
    $LLVM/bin/clang --target=msp430-none-elf -Oz -ffreestanding -S -emit-llvm f.c -o t.ll 2>clang.log || st="CLANG"
  fi
  if [ -z "$st" ]; then
    $D/../target/debug/t51 $EXTRA t.ll > t.asm 2>t51.log || st="T51: $(head -c 120 t51.log | tr '\n' ' ')"
  fi
  if [ -z "$st" ]; then
    sdas8051 -plosgff t.asm >as.log 2>&1 || st="ASM: $(head -c 120 as.log | tr '\n' ' ')"
  fi
  if [ -z "$st" ]; then
    sdcc $CF ../m.rel t.rel -o t.ihx >ld.log 2>&1 || st="LINK: $(head -c 100 ld.log| tr '\n' ' ')"
  fi
  if [ -z "$st" ]; then
    X=$(python3 $D/gen.py $s --expect); n=${#X}
    T=$(sim t); T=${T:0:$n}
    if [ "$T" == "$X" ]; then st=PASS; else st="T51-WRONG"; fi
    if [ $refok == 1 ]; then R=$(sim ref); R=${R:0:$n}; [ "$R" != "$X" ] && st="$st (sdcc-wrong)"
    else R="(sdcc build failed)"; st="$st (sdcc-build-fail)"; fi
    printf "exp %s\nt51 %s\nref %s\n" "$X" "$T" "$R" > cmp.txt
  fi
  echo "seed $s $st"
  if [ "$st" != PASS ]; then cp -r $W $D/fail/; fi
  cd $D; rm -rf $W
done
