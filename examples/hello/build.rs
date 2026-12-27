//! Tells the linker where the profile of the chip is: `mcs51.toml` in this folder.

fn main() {
    println!("cargo::rustc-link-search={}", env!("CARGO_MANIFEST_DIR"));
    println!("cargo::rerun-if-changed=mcs51.toml");
}
