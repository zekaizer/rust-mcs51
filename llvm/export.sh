#!/bin/bash
# usage: export.sh -> writes the commits of the branch `mcs51-rust` on top of the pinned commit to llvm/patches
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); . "$here/pin.sh"
git -C "$SRC" diff --quiet HEAD || { echo "$SRC has changes that are not committed" >&2; exit 1; }
old=("$here"/patches/*.patch); [ -e "${old[0]}" ] && rm -- "${old[@]}"
git -C "$SRC" format-patch --quiet --zero-commit --no-signature --no-numbered -o "$here/patches" "$LLVM_COMMIT..mcs51-rust"
ls "$here/patches"
