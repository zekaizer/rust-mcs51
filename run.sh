#!/bin/sh
# Rust no_std -> LLVM IR (msp430 target) -> t51 -> 8051 asm -> sdas/sdld -> ucsim
# Needs: Rust 1.97 + rust-src, LLVM 22 or 23 dev install ($LLVM), sdcc + ucsim
set -e
LLVM=${LLVM:-/usr/lib/llvm-22}
cd "$(dirname "$0")"
ROOT=$(pwd)
(cd rs && touch src/lib.rs && RUSTC_BOOTSTRAP=1 cargo rustc --release -q -- --emit=llvm-ir="$ROOT/build.ll")
LC=$LLVM/bin/llvm-config
$LLVM/bin/clang++ -O1 -std=c++17 $($LC --cxxflags) t51/t51.cpp -o t51/t51 $($LC --ldflags --libs --system-libs)
mkdir -p out && cd out
../t51/t51 ../build.ll > rs51.asm
sdas8051 -plosgff rs51.asm
CF="-mmcs51 --model-large --std-c11"
sdcc $CF -c ../harness/main.c -o main.rel
sdcc $CF main.rel rs51.rel -o main.ihx
HALT=$(grep -E " _halt\b" main.map | awk '{print $2}' | tail -c 5)
printf "break 0x%s\nrun\ndump xram 0x7c00 0x7c08\nquit\n" "$HALT" | s51 -t 8052 main.ihx | grep -E "^0x7c0"
echo "expected: 05 ef a2 a1 af c3 8b 98 08"
