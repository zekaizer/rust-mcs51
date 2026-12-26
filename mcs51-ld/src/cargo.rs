//! Copies of the output files beside the program that cargo shows to its user.
//!
//! cargo has the program linked at `<profile>/build/<package>/<hash>/out/<crate>.elf`, with one hash for each set of
//! features and options. Then it makes a hard link to it, `<profile>/<name>.elf` or `<profile>/examples/<name>.elf`.
//! When a hash is up to date, cargo only makes the hard link and links nothing. The copies would then belong to another
//! program than the ELF file beside them. So the ELF files of all other hashes go when one is linked: cargo finds
//! them missing and links them again when it needs them.

use std::path::Path;
use std::{env, fs, io};

pub fn copy_to_profile_directory<const N: usize>(output: &Path, extensions: [&str; N]) -> io::Result<()> {
    let Ok(name) = env::var("CARGO_BIN_NAME") else {
        return Ok(()); // Not a build by cargo.
    };
    let mut ancestors = output.ancestors().skip(3);
    let (Some(package), Some(profile)) = (ancestors.next(), ancestors.nth(1)) else {
        return Ok(());
    };
    // With `build.build-dir`, `profile` is not in the target directory and this lock file is missing.
    if !profile.join(".cargo-artifact-lock").exists() {
        eprintln!("note: the image is in {}", output.parent().unwrap_or(output).display());
        return Ok(());
    }

    for hash in fs::read_dir(package)? {
        let other = hash?.path().join("out").join(output.file_name().unwrap_or_default());
        if other != output && other.with_extension("hex").exists() && other.exists() {
            fs::remove_file(other)?;
        }
    }
    let directory = if is_example() { profile.join("examples") } else { profile.to_path_buf() };
    for extension in extensions {
        fs::copy(output.with_extension(extension), directory.join(format!("{name}.{extension}")))?;
    }
    Ok(())
}

/// cargo tells bins and examples apart only by the path of the source file, which `bin/rustc` of our toolchain passes
/// on.
fn is_example() -> bool {
    let (Ok(source), Ok(package)) = (env::var("MCS51_CRATE_ROOT"), env::var("CARGO_MANIFEST_DIR")) else {
        return false;
    };
    let source = env::current_dir().unwrap_or_default().join(source);
    source.strip_prefix(package).is_ok_and(|p| p.starts_with("examples"))
}
