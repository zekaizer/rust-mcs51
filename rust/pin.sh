# The rustc this toolchain is made of. Sourced by the scripts in this folder.
#
# A stable release rather than a nightly: it stays on static.rust-lang.org, gets fixes of its own, and its LLVM (23.1.5)
# is close below ours. Its LLVM must not be newer than ours (llvm/pin.sh): `ld.lld` could not read the bitcode.
RUST_VERSION=1.100.1
RUST_DATE=2026-11-27
RUST_COMMIT=20ddd0171
RUST_HOST=x86_64-unknown-linux-gnu
RUST_URL=https://static.rust-lang.org/dist/$RUST_DATE

# SHA-256 of each archive, from channel-rust-$RUST_VERSION.toml. The toolchain gets all but rustc-dev, which only the
# codegen backend is built with.
RUST_ARCHIVES="
e8e8f0a79da23a7526aea34f2da59e96ea8f51e4ef5e5a3831f71f41e63a495e  rustc-$RUST_VERSION-$RUST_HOST.tar.xz
f0a81f7ea2e3238e85fadb3b9f5bc03111ed368697a04dd350567f6ed836d638  cargo-$RUST_VERSION-$RUST_HOST.tar.xz
27c6ff8ce7d6a968dc98c74e0c214a92a1e7b61d7c2b027189040bc649a4bdc1  rust-std-$RUST_VERSION-$RUST_HOST.tar.xz
7fa2b6310c255785f6567c5745b38a7c75070703f777d0c8c53a867019b31128  rust-src-$RUST_VERSION.tar.xz
b52b5e99cefde12a46f861c39f335a4fc441e5c56bddf1f4884536ebf29a6fd7  clippy-$RUST_VERSION-$RUST_HOST.tar.xz
26c96dbf9253c9be9c340233d91ca9e385095335fd8a97a2698373e188620461  rustfmt-$RUST_VERSION-$RUST_HOST.tar.xz
eda675e63abe4ad453af4342d9df1d06de52acf63d6d0f783632f5ddde7da068  rustc-dev-$RUST_VERSION-$RUST_HOST.tar.xz
"
