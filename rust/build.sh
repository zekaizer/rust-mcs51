#!/bin/bash
# usage: rust/build.sh [FOLDER]
# Makes the toolchain in FOLDER (default: toolchain/ in this repository). Afterwards: rustup toolchain link mcs51 FOLDER
#
# An unmodified rustc and cargo of the pinned version, with these parts of ours:
#   lib/rustlib/<host>/codegen-backends/   the codegen backend (rust/backend)
#   lib/rustlib/<host>/bin/mcs51-ld        the linker that rustc calls (mcs51-ld/)
#   lib/rustlib/mcs51-unknown-none/        target.json, the prebuilt core, startup code, runtime library, our ld.lld
#   lib/rustlib/mcs51-unknown-none/version the version of all this and what it is made of (docs/versions.md)
#   bin/{cargo,rustc,rustdoc,clippy-driver}
#                                          rust/launcher.rs, which starts the programs of the same name in libexec/
#   bin/mcs51-emu                          the emulator that `cargo run` starts (mcs51-emu/)
#   lib/rustlib/src/rust                   the sources of core, with rust/core.patch
#
# Needs llvm/build.sh to have run, the runtime libraries (MCS51_RT, default rt/mcs51/libmcs51rt.a), clang++, curl and
# patch. The first run downloads about 260 MB to rust/dl.
set -euo pipefail
rust=$(cd "$(dirname "$0")" && pwd); repo=$(dirname "$rust")
. "$rust/pin.sh"
here=$repo/llvm; . "$here/pin.sh"
rt=$(realpath "${MCS51_RT:-$repo/rt/mcs51/libmcs51rt.a}")
target=mcs51-unknown-none
die() { echo "rust/build.sh: $*" >&2; exit 1; }

for f in "$rt" "${rt%.a}"-{16,8}.a; do [ -e "$f" ] || die "there is no runtime library $f"; done
for f in ld.lld llvm-ar llvm-as llvm-mc; do [ -x "$BUILD/bin/$f" ] || die "there is no $BUILD/bin/$f: run llvm/build.sh"; done

out=${1:-$repo/toolchain}
mkdir -p "$out"; out=$(cd "$out" && pwd)
# The folder is replaced as a whole, so it must be empty or a toolchain that this script made.
[ -z "$(ls -A "$out")" ] || [ -e "$out/lib/rustlib/$target/target.json" ] || die "$out has other files in it"

dl=$rust/dl; stage=$rust/stage/$RUST_VERSION
mkdir -p "$dl"
cd "$dl"
while read -r hash file; do
  [ -n "$file" ] || continue
  [ -e "$file" ] || { curl -fsSL -o "$file.part" "$RUST_URL/$file"; mv "$file.part" "$file"; }
  echo "$hash  $file" | sha256sum --quiet -c || die "$dl/$file is damaged: remove it and start again"
done <<< "$RUST_ARCHIVES"

# stage/rust: what the toolchain consists of. stage/rustc-dev: the libraries of rustc, only to build the backend.
if [ ! -e "$stage/complete" ]; then
  mkdir -p "$stage/rust" "$stage/rustc-dev"
  while read -r _ file; do
    [ -n "$file" ] || continue
    to=$stage/rust; case $file in rustc-dev-*) to=$stage/rustc-dev;; esac
    # The archives hold <name>/<component>/<files to install>.
    tar -xJf "$dl/$file" -C "$to" --strip-components=2 --exclude='*/*/manifest.in' --wildcards '*/*/*'
  done <<< "$RUST_ARCHIVES"
  touch "$stage/complete"
fi
found=$("$stage/rust/bin/rustc" -vV)
case $found in *"rustc $RUST_VERSION ($RUST_COMMIT "*) ;; *) die "expected rustc $RUST_VERSION ($RUST_COMMIT), got: $found";; esac

work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
hostlib=lib/rustlib/$RUST_HOST; ourlib=lib/rustlib/$target
layout=$(sed -n 's/.*"data-layout": "\(.*\)".*/\1/p' "$rust/target.json")

echo "== codegen backend"
# The headers of our LLVM serve for the LLVM of rustc: it is the same minor version, and the fork changes only headers
# that target.cpp does not use. One setting changes the classes themselves; rustc's LLVM is built without it.
mkdir -p "$work/include/llvm/Config"
sed 's/\(define LLVM_ENABLE_ABI_BREAKING_CHECKS\) 1/\1 0/' "$BUILD/include/llvm/Config/abi-breaking.h" \
  > "$work/include/llvm/Config/abi-breaking.h"
clang++ -c -O2 -std=c++17 -fPIC -fno-rtti -fno-exceptions -Wall -Werror -DNDEBUG "-DMCS51_DATA_LAYOUT=\"$layout\"" \
  -I"$work/include" -isystem "$SRC/llvm/include" -isystem "$BUILD/include" -isystem "$SRC/llvm/lib/Target/MCS51" \
  "$rust/backend/target.cpp" -o "$work/target.o"
ar rcs "$work/libmcs51target.a" "$work/target.o"
libllvm=$(basename "$(echo "$stage"/rust/lib/libLLVM.so.*)")
backend=librustc_codegen_mcs51-$RUST_VERSION.so
RUSTC_BOOTSTRAP=1 "$stage/rust/bin/rustc" --edition 2024 -O -Dwarnings --crate-type dylib -Cprefer-dynamic \
  --crate-name rustc_codegen_mcs51 "$rust/backend/lib.rs" -o "$work/$backend" --remap-path-prefix "$rust=rust" \
  -L "$stage/rustc-dev/$hostlib/lib" -L "native=$work" -L "native=$stage/rust/lib" \
  -l static:+whole-archive=mcs51target -l "dylib:+verbatim=$libllvm" -l stdc++ -Clink-arg=-Wl,-z,defs

echo "== launcher, linker and emulator"
"$stage/rust/bin/rustc" --edition 2024 -O -Dwarnings "$rust/launcher.rs" -o "$work/launcher" --remap-path-prefix "$rust=rust"
RUSTC=$stage/rust/bin/rustc "$stage/rust/bin/cargo" build --quiet --locked --release --manifest-path "$repo/Cargo.toml" \
  -p mcs51-ld -p mcs51-emu --target-dir "$work/host"
"$BUILD/bin/llvm-mc" -triple=mcs51 -filetype=obj "$repo/mcs51-ld/startup.s" -o "$work/startup.o"

echo "== $out"
rm -rf "$out"
cp -a --reflink=auto "$stage/rust" "$out"
mkdir -p "$out/libexec" "$out/$hostlib/codegen-backends" "$out/$ourlib/lib/self-contained" "$out/$ourlib/llvm/"{bin,lib}
for f in cargo rustc rustdoc clippy-driver; do
  mv "$out/bin/$f" "$out/libexec/$f"
  cp "$work/launcher" "$out/bin/$f"
done
cp "$work/$backend" "$out/$hostlib/codegen-backends/"
cp "$work/host/release/mcs51-ld" "$out/$hostlib/bin/"
cp "$work/host/release/mcs51-emu" "$out/bin/"
cp "$rust/target.json" "$out/$ourlib/"
version=$("$work/host/release/mcs51-ld" --version)
head=$(git -C "$repo" describe --always --dirty --exclude '*' 2> /dev/null || echo "unknown commit")
patches=("$here"/patches/*.patch)
printf '%s\n' "rust-mcs51 ${version#mcs51-ld } ($head)" "${found%%$'\n'*}" "llvm $LLVM_TAG with ${#patches[@]} patches" \
  > "$out/$ourlib/version"
cp "$work/startup.o" "$out/$ourlib/lib/self-contained/"
# What the crate `mcs51` cannot say in Rust. It stays bitcode, so that ld.lld inlines it.
"$BUILD/bin/llvm-as" "$repo/rt/mcs51/intrinsics.ll" -o "$work/intrinsics.bc"
for count in "" -16 -8; do
  cp "${rt%.a}$count.a" "$out/$ourlib/lib/self-contained/libmcs51rt$count.a"
  "$BUILD/bin/llvm-ar" rs "$out/$ourlib/lib/self-contained/libmcs51rt$count.a" "$work/intrinsics.bc"
done
cp -L "$BUILD/bin/ld.lld" "$out/$ourlib/llvm/bin/"
cp -L "$BUILD"/lib/libLLVM.so.*-mcs51 "$out/$ourlib/llvm/lib/"
patch -s -p1 -d "$out/lib/rustlib/src/rust" < "$rust/core.patch"

echo "== core"
# rustc puts the place of the sources into panic messages and debug information. As in every rustc, it becomes a path
# with the commit, which rustc maps back to lib/rustlib/src when it shows an error.
commit=$(sed -n 's/^commit-hash: //p' <<< "$found")
mkdir -p "$work/core/src"
echo '#![no_std]' > "$work/core/src/lib.rs"
cat > "$work/core/Cargo.toml" <<'T'
[package]
name = "prebuild"
version = "0.0.0"
edition = "2024"
[workspace]
[profile.release]
opt-level = "z"
[profile.release.package.compiler_builtins]
# One object for each function, so that a program links only those it calls.
codegen-units = 10000
T
(cd "$work/core"
 RUSTC_BOOTSTRAP=1 RUSTC=$out/bin/rustc CARGO_TARGET_DIR=$work/core/target CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$out/lib/rustlib/src/rust=/rustc/$commit" \
   "$out/bin/cargo" build --quiet --release --offline -Zbuild-std=core --target $target \
   --config 'source.crates-io.replace-with="vendor"' \
   --config "source.vendor.directory=\"$out/lib/rustlib/src/rust/library/vendor\"")
for crate in core compiler_builtins; do
  cp "$work/core/target/$target/release/build/$crate"/*/out/lib$crate-*.rlib "$out/$ourlib/lib/"
done
echo "done: rustup toolchain link mcs51 $out"
