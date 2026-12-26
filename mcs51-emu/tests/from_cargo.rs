//! `Image::from_cargo` with a program for the computer, which every toolchain can build. It finds the file and then
//! rejects it. `rust/test.py` has the good case.

use std::path::Path;
use std::{fs, io, thread};

use mcs51_emu::Image;
use mcs51_emu::image::{Error, ParseError};

#[test]
fn finds_the_program_that_cargo_builds() -> io::Result<()> {
    let package = Path::new(env!("CARGO_TARGET_TMPDIR")).join(r#"with "quotes""#);
    fs::create_dir_all(package.join("src"))?;
    fs::write(package.join("Cargo.toml"), "[package]\nname = \"app\"\nedition = \"2024\"\n[workspace]\n")?;
    fs::write(package.join("src/main.rs"), "fn main() {}")?;
    fs::write(package.join("build.rs"), "fn main() {}")?;

    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| match Image::from_cargo(&package, "app") {
                Err(Error::Parse { path, source: ParseError::OtherProcessor { .. } }) => assert!(path.is_file()),
                other => panic!("{other:?}"),
            });
        }
    });
    Ok(())
}

#[test]
fn names_the_program_that_cargo_does_not_build() {
    let error = Image::from_cargo("no/such/folder", "app").unwrap_err();
    assert_eq!(error.to_string(), "cargo does not build app");
    assert!(matches!(error, Error::Cargo { source, .. } if source.kind() == io::ErrorKind::NotFound));
}
