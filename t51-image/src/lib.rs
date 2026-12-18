//! Per-image configuration shared by firmware build scripts and `t51-ld`.
//!
//! A firmware package's `build.rs` declares which C harness, t51 hooks and DATA start each bin
//! target links with:
//!
//! ```ignore
//! t51_image::Image::bin("hook_shim", "harness/hook_shim.c").hook("rs_hook").data_loc(0x30).declare();
//! ```
//!
//! The declaration reaches `t51-ld` as one `--t51-image=` link argument. Its encoder
//! ([`ImageSpec::to_link_arg`]) and decoder ([`ImageSpec::from_link_arg`]) live only here.

use std::fmt;
use std::path::{Path, PathBuf};

pub const LINK_ARG_PREFIX: &str = "--t51-image=";

/// Everything `t51-ld` needs besides the bitcode module.
///
/// `harness` is absolute, UTF-8 and free of `;`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSpec {
    harness: PathBuf,
    hooks: Vec<CIdent>,
    data_loc: Option<DataLoc>,
}

/// A C identifier: t51 `-hook=NAME` exports `_NAME_entry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CIdent(String);

/// SDCC `--data-loc`: first DATA address, above register bank 0 and below the SFRs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataLoc(u8);

#[derive(Debug, PartialEq, Eq)]
pub enum SpecError {
    NotImageArg(String),
    MissingHarness,
    DuplicateHarness,
    DuplicateDataLoc,
    RelativeHarness(PathBuf),
    NonUtf8Harness(PathBuf),
    SeparatorInHarness(PathBuf),
    NotCIdent(String),
    BadDataLoc(String),
    DataLocOutOfRange(u8),
    UnknownField(String),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpecError::NotImageArg(a) => write!(f, "{a:?} does not start with {LINK_ARG_PREFIX}"),
            SpecError::MissingHarness => write!(f, "no harness= field"),
            SpecError::DuplicateHarness => write!(f, "harness= given twice"),
            SpecError::DuplicateDataLoc => write!(f, "data-loc= given twice"),
            SpecError::RelativeHarness(p) => write!(f, "harness {} is not absolute", p.display()),
            SpecError::NonUtf8Harness(p) => write!(f, "harness {} is not UTF-8", p.display()),
            SpecError::SeparatorInHarness(p) => write!(f, "harness {} contains ';'", p.display()),
            SpecError::NotCIdent(s) => write!(f, "hook {s:?} is not a C identifier"),
            SpecError::BadDataLoc(s) => write!(f, "data-loc {s:?} is not 0x followed by two hex digits"),
            SpecError::DataLocOutOfRange(a) => write!(f, "data-loc {a:#04x} is outside 0x08..=0x7f"),
            SpecError::UnknownField(s) => write!(f, "unknown field {s:?}"),
        }
    }
}

impl std::error::Error for SpecError {}

impl CIdent {
    pub fn new(s: &str) -> Result<CIdent, SpecError> {
        let mut chars = s.chars();
        let head = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        if head && chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            Ok(CIdent(s.into()))
        } else {
            Err(SpecError::NotCIdent(s.into()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl DataLoc {
    pub fn new(addr: u8) -> Result<DataLoc, SpecError> {
        match addr {
            0x08..=0x7f => Ok(DataLoc(addr)),
            _ => Err(SpecError::DataLocOutOfRange(addr)),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl ImageSpec {
    pub fn new(harness: PathBuf, hooks: Vec<CIdent>, data_loc: Option<DataLoc>) -> Result<ImageSpec, SpecError> {
        let Some(text) = harness.to_str() else {
            return Err(SpecError::NonUtf8Harness(harness));
        };
        if text.contains(';') {
            return Err(SpecError::SeparatorInHarness(harness));
        }
        if !harness.is_absolute() {
            return Err(SpecError::RelativeHarness(harness));
        }
        Ok(ImageSpec { harness, hooks, data_loc })
    }

    pub fn harness(&self) -> &Path {
        &self.harness
    }

    pub fn hooks(&self) -> impl Iterator<Item = &str> {
        self.hooks.iter().map(CIdent::as_str)
    }

    pub fn data_loc(&self) -> Option<u8> {
        self.data_loc.map(DataLoc::get)
    }

    /// `--t51-image=harness=PATH[;hook=NAME]*[;data-loc=0xHH]`
    pub fn to_link_arg(&self) -> String {
        let mut arg = format!("{LINK_ARG_PREFIX}harness={}", self.harness.display());
        for hook in self.hooks() {
            arg += &format!(";hook={hook}");
        }
        if let Some(addr) = self.data_loc() {
            arg += &format!(";data-loc={addr:#04x}");
        }
        arg
    }

    /// Inverse of [`to_link_arg`](Self::to_link_arg).
    pub fn from_link_arg(arg: &str) -> Result<ImageSpec, SpecError> {
        let fields = arg.strip_prefix(LINK_ARG_PREFIX).ok_or_else(|| SpecError::NotImageArg(arg.into()))?;
        let (mut harness, mut hooks, mut data_loc) = (None, Vec::new(), None);
        for field in fields.split(';') {
            match field.split_once('=') {
                Some(("harness", path)) if harness.is_none() => harness = Some(PathBuf::from(path)),
                Some(("harness", _)) => return Err(SpecError::DuplicateHarness),
                Some(("hook", name)) => hooks.push(CIdent::new(name)?),
                Some(("data-loc", _)) if data_loc.is_some() => return Err(SpecError::DuplicateDataLoc),
                Some(("data-loc", hex)) => data_loc = Some(DataLoc::new(parse_hex2(hex)?)?),
                _ => return Err(SpecError::UnknownField(field.into())),
            }
        }
        ImageSpec::new(harness.ok_or(SpecError::MissingHarness)?, hooks, data_loc)
    }
}

fn parse_hex2(s: &str) -> Result<u8, SpecError> {
    s.strip_prefix("0x")
        .filter(|h| h.len() == 2)
        .and_then(|h| u8::from_str_radix(h, 16).ok())
        .ok_or_else(|| SpecError::BadDataLoc(s.into()))
}

/// One bin target's declaration in a firmware `build.rs`.
#[must_use = "an Image does nothing until .declare()"]
pub struct Image {
    bin: String,
    harness: PathBuf,
    hooks: Vec<String>,
    data_loc: Option<u8>,
}

impl Image {
    /// Bin target `bin` of this package links with the C file `harness`, relative to the
    /// package root. cargo rejects a `bin` that is not a bin target of the package.
    pub fn bin(bin: &str, harness: &str) -> Image {
        Image { bin: bin.into(), harness: harness.into(), hooks: Vec::new(), data_loc: None }
    }

    /// Exports t51's register-preserving entry `_<function>_entry`.
    pub fn hook(mut self, function: &str) -> Image {
        self.hooks.push(function.into());
        self
    }

    /// Places DATA from `addr` (SDCC `--data-loc`).
    pub fn data_loc(mut self, addr: u8) -> Image {
        self.data_loc = Some(addr);
        self
    }

    /// Prints the cargo directives for this image. Panics with the reason when the declaration
    /// is invalid or `t51-ld` is not there.
    pub fn declare(self) {
        let linker = std::env::var_os("RUSTC_LINKER").map(PathBuf::from).unwrap_or_else(|| {
            panic!("RUSTC_LINKER is unset: run cargo inside firmware/, whose .cargo/config.toml names t51-ld")
        });
        if !linker.is_file() {
            panic!("{} not found: run `cargo build` in the repository root first", linker.display());
        }
        let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
        let harness = manifest_dir.join(&self.harness);
        let spec = (|| {
            let hooks = self.hooks.iter().map(|h| CIdent::new(h)).collect::<Result<_, _>>()?;
            let data_loc = self.data_loc.map(DataLoc::new).transpose()?;
            ImageSpec::new(harness.clone(), hooks, data_loc)
        })()
        .unwrap_or_else(|e| panic!("image {}: {e}", self.bin));
        println!("cargo:rerun-if-changed={}", linker.display());
        println!("cargo:rerun-if-changed={}", harness.parent().expect("harness is a file path").display());
        println!("cargo:rustc-link-arg-bin={}={}", self.bin, spec.to_link_arg());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(arg: &str) -> Result<ImageSpec, SpecError> {
        ImageSpec::from_link_arg(&format!("{LINK_ARG_PREFIX}{arg}"))
    }

    #[test]
    fn harness_only_round_trips() {
        let s = ImageSpec::new("/fw/harness/hook.c".into(), vec![], None).unwrap();
        assert_eq!(s.to_link_arg(), "--t51-image=harness=/fw/harness/hook.c");
        assert_eq!(ImageSpec::from_link_arg(&s.to_link_arg()), Ok(s));
    }

    #[test]
    fn hooks_and_data_loc_round_trip() {
        let hooks = vec![CIdent::new("rs_hook").unwrap(), CIdent::new("_x9").unwrap()];
        let s = ImageSpec::new("/fw/a b/shim.c".into(), hooks, Some(DataLoc::new(0x30).unwrap())).unwrap();
        assert_eq!(s.to_link_arg(), "--t51-image=harness=/fw/a b/shim.c;hook=rs_hook;hook=_x9;data-loc=0x30");
        let back = ImageSpec::from_link_arg(&s.to_link_arg()).unwrap();
        assert_eq!(back.harness(), Path::new("/fw/a b/shim.c"));
        assert_eq!(back.hooks().collect::<Vec<_>>(), ["rs_hook", "_x9"]);
        assert_eq!(back.data_loc(), Some(0x30));
        assert_eq!(back, s);
    }

    #[test]
    fn data_loc_bounds() {
        assert_eq!(DataLoc::new(0x08).map(DataLoc::get), Ok(0x08));
        assert_eq!(DataLoc::new(0x7f).map(DataLoc::get), Ok(0x7f));
        assert_eq!(DataLoc::new(0x07), Err(SpecError::DataLocOutOfRange(0x07)));
        assert_eq!(DataLoc::new(0x80), Err(SpecError::DataLocOutOfRange(0x80)));
    }

    #[test]
    fn rejects_bad_hooks() {
        assert_eq!(CIdent::new("1x"), Err(SpecError::NotCIdent("1x".into())));
        assert_eq!(CIdent::new(""), Err(SpecError::NotCIdent("".into())));
        assert_eq!(CIdent::new("a-b"), Err(SpecError::NotCIdent("a-b".into())));
        assert_eq!(spec("harness=/h.c;hook=a;b"), Err(SpecError::UnknownField("b".into())));
    }

    #[test]
    fn rejects_bad_harness() {
        assert_eq!(
            ImageSpec::new("harness/hook.c".into(), vec![], None),
            Err(SpecError::RelativeHarness("harness/hook.c".into()))
        );
        assert_eq!(ImageSpec::new("/a;b.c".into(), vec![], None), Err(SpecError::SeparatorInHarness("/a;b.c".into())));
        assert_eq!(spec("hook=rs_hook"), Err(SpecError::MissingHarness));
        assert_eq!(spec("harness=/a.c;harness=/b.c"), Err(SpecError::DuplicateHarness));
        assert_eq!(spec("harness=rel.c"), Err(SpecError::RelativeHarness("rel.c".into())));
    }

    #[test]
    fn rejects_bad_data_loc_and_fields() {
        assert_eq!(spec("harness=/h.c;data-loc=0x80"), Err(SpecError::DataLocOutOfRange(0x80)));
        assert_eq!(spec("harness=/h.c;data-loc=48"), Err(SpecError::BadDataLoc("48".into())));
        assert_eq!(spec("harness=/h.c;data-loc=0x100"), Err(SpecError::BadDataLoc("0x100".into())));
        assert_eq!(spec("harness=/h.c;data-loc=0x30;data-loc=0x30"), Err(SpecError::DuplicateDataLoc));
        assert_eq!(spec("harness=/h.c;rt=/rt51.bc"), Err(SpecError::UnknownField("rt=/rt51.bc".into())));
        assert_eq!(
            ImageSpec::from_link_arg("harness=/h.c"),
            Err(SpecError::NotImageArg("harness=/h.c".into()))
        );
    }
}
