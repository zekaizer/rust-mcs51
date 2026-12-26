#!/bin/bash
# usage: build.sh [ninja targets...]
# Fetches the pinned LLVM into llvm/src, applies llvm/patches on the branch `mcs51-rust` and builds into llvm/build.
# A source tree that has the branch already is built as it is.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); . "$here/pin.sh"
if [ ! -e "$SRC/.git" ]; then git clone --depth 1 --branch "$LLVM_TAG" "$LLVM_URL" "$SRC"; fi
if ! git -C "$SRC" rev-parse -q --verify mcs51-rust > /dev/null; then
  case $(git -C "$SRC" rev-parse HEAD) in "$LLVM_COMMIT"*) ;; *) echo "$SRC is not at $LLVM_TAG ($LLVM_COMMIT)" >&2; exit 1;; esac
  git -C "$SRC" switch -c mcs51-rust
  for p in "$here"/patches/*.patch; do [ -e "$p" ] && git -C "$SRC" am --quiet "$p"; done
fi
if [ ! -e "$BUILD/build.ninja" ]; then
  # Assertions stay on: a backend that is still being corrected must stop, not write a wrong image.
  cmake -G Ninja -S "$SRC/llvm" -B "$BUILD" -DCMAKE_BUILD_TYPE=Release -DLLVM_ENABLE_ASSERTIONS=ON \
    -DLLVM_TARGETS_TO_BUILD="X86;MCS51" -DLLVM_ENABLE_PROJECTS="clang;lld" -DLLVM_LINK_LLVM_DYLIB=ON \
    -DLLVM_VERSION_SUFFIX=-mcs51 -DCLANG_ENABLE_STATIC_ANALYZER=OFF
fi
targets=("$@"); [ $# -gt 0 ] || targets=(llc lld clang opt FileCheck count not llvm-ar llvm-as llvm-dis llvm-dwarfdump llvm-link llvm-mc llvm-nm llvm-objcopy llvm-objdump llvm-readobj llvm-size llvm-symbolizer)
ninja -C "$BUILD" "${targets[@]}"
