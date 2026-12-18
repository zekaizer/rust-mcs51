//! Builds `firmware/` once per test process, with the t51-ld this `cargo test` built.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// Intel HEX image of firmware bin `bin`. Panics with cargo's output if the build failed.
pub fn get(bin: &str) -> PathBuf {
    static BUILT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let dir = BUILT.get_or_init(build).as_ref().unwrap_or_else(|e| panic!("{e}"));
    let image = dir.join(bin);
    assert!(image.is_file(), "no firmware image {}", image.display());
    image
}

/// The nested cargo must not inherit the outer one's environment: rustup's RUSTUP_TOOLCHAIN
/// outranks firmware/rust-toolchain.toml, and RUSTFLAGS, CARGO_TARGET_DIR or CARGO_PROFILE_*
/// would change the build. `cargo` is the rustup proxy from PATH, not `$CARGO`, for the same
/// reason. Its own target dir keeps it apart from a manual build in firmware/target.
fn build() -> Result<PathBuf, String> {
    let target_dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("firmware");
    let mut cargo = Command::new("cargo");
    for (key, _) in std::env::vars_os() {
        let key = key.to_string_lossy();
        if (key.starts_with("CARGO") || key.starts_with("RUST")) && key != "CARGO_HOME" && key != "RUSTUP_HOME" {
            cargo.env_remove(&*key);
        }
    }
    let out = cargo
        .current_dir(firmware_dir())
        .env("RUSTC_BOOTSTRAP", "1")
        .env("CARGO_TARGET_MSP430_NONE_ELF_LINKER", env!("CARGO_BIN_EXE_t51-ld"))
        .args(["build", "--release", "--target-dir"])
        .arg(&target_dir)
        .output()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        return Err(format!("firmware build failed:\n{}", String::from_utf8_lossy(&out.stderr)));
    }
    Ok(target_dir.join("msp430-none-elf/release"))
}

pub fn firmware_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../firmware")
}
