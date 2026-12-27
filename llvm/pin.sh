# The LLVM this toolchain is built from. Sourced by the scripts in this folder.
LLVM_URL=https://github.com/devbis/llvm-mcs51
LLVM_TAG=23.1.6-mcs51-20261120
LLVM_COMMIT=5bbf242e0
SRC=${MCS51_LLVM_SRC:-$here/src}
BUILD=${MCS51_LLVM_BUILD:-$here/build}
