#!/bin/bash
# usage: xt/run.sh CASE  -> Rust case built for 8051 via t51 vs host oracle
C=$1; D=$(cd "$(dirname "$0")" && pwd); W=$D/w/$C; rm -rf $W; mkdir -p $W
CF="-mmcs51 --model-large --std-c11"
(cd $D/xt51 && touch src/lib.rs && rm -f target/msp430-none-elf/release/deps/xt51-*.ll && XT_CASE=$C RUSTC_BOOTSTRAP=1 cargo rustc --release -q -- --emit=llvm-ir) || { echo "case $C RUST-FAIL"; exit; }
cp $D/xt51/target/msp430-none-elf/release/deps/xt51-*.ll $W/t.ll
cd $W
X=$($D/xthost/target/release/xthost $C); n=${#X}
$D/../t51/t51 $EXTRA t.ll > t.asm 2>t51.log || { echo "case $C T51-REJECT: $(head -c 200 t51.log)"; exit; }
sdas8051 -plosgff t.asm > as.log 2>&1 || { echo "case $C ASM: $(head -3 as.log)"; exit; }
sdcc $CF -DT51 -c $D/../ctest/main.c -o m.rel >/dev/null 2>&1
sdcc $CF $LDX m.rel t.rel -o t.ihx > ld.log 2>&1 || { echo "case $C LINK: $(head -3 ld.log)"; exit; }
h=$(grep -E " _halt\b" t.map | awk '{print $2}')
T=$(printf "break 0x${h: -4}\nrun\ndump xram 0x7c00 0x7cff\nquit\n" | timeout 60 s51 -t 8052 t.ihx 2>&1 | grep -E "^0x7c" | cut -c 29-51 | tr -s ' \n' ' ')
T=$(echo $T | cut -c1-$n)
rom=$(grep -E "ROM/EPROM/FLASH" t.mem | awk '{print $4}')
if [ "$T" == "$X" ]; then echo "case $C PASS  ROM=${rom}B  $(head -1 t.asm | cut -c 21-)"; else echo "case $C FAIL"; echo "  exp $X"; echo "  t51 $T"; fi
