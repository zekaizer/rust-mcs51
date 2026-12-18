//! `t51-ld`: rustc's linker for the `msp430-none-elf` bins of `firmware/`.
//!
//! rustc hands over the fat-LTO module as one LLVM bitcode object (`-Clinker-plugin-lto`) and
//! the bin's `--t51-image=` argument (crate `t51-image`). The Intel HEX image goes to rustc's
//! `-o`, which cargo uplifts to `target/msp430-none-elf/<profile>/<bin>`. Intermediates stay in
//! `<out>.t51/`.
//!
//! Accepted argv (ld flavor, the rustc of firmware/rust-toolchain.toml); anything else is an error:
//!   `<file>.o`                    exactly one, LLVM bitcode
//!   `libcompiler_builtins-*.rlib` ignored: native msp430 code outside LTO; t51 has its own helpers
//!   `-Bstatic` `-Bdynamic` `--strip-debug` `-plugin-opt=*` `-L <dir>`   ignored
//!   `-o <path>`                   exactly one
//!   `--t51-image=<spec>`          exactly one

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use t51_image::{ImageSpec, LINK_ARG_PREFIX};

const T51: &str = env!("T51_EXE");
const T51_LLVM: &str = env!("T51_LLVM_VERSION");
// Embedded so that changing them rebuilds t51-ld, and firmware build scripts, which watch
// t51-ld, relink every image.
const RT51_BC: &[u8] = include_bytes!("../../../rt/rt51.bc");
const T51_H: &[u8] = include_bytes!("../../include/t51.h");
const SDCC: [&str; 3] = ["-mmcs51", "--model-large", "--std-c11"];

#[derive(Debug, PartialEq)]
struct Link {
    module: PathBuf,
    out: PathBuf,
    spec: ImageSpec,
}

fn main() -> ExitCode {
    let args: Result<Vec<String>, _> = std::env::args_os().skip(1).map(|a| a.into_string()).collect();
    let result = match args {
        Ok(args) => parse(&args).and_then(|link| link.run()),
        Err(a) => Err(format!("non-UTF-8 argument {a:?}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let bin = std::env::var("CARGO_BIN_NAME").unwrap_or_default();
            eprintln!("t51-ld: {bin}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse(args: &[String]) -> Result<Link, String> {
    let link = || {
        let (mut modules, mut out, mut spec) = (Vec::new(), None, None);
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "-o" if out.is_some() => return Err("-o given twice".into()),
                "-o" => out = Some(PathBuf::from(it.next().ok_or("-o without a path")?)),
                "-L" => {
                    it.next();
                }
                "-Bstatic" | "-Bdynamic" | "--strip-debug" => {}
                _ if a.starts_with("-plugin-opt=") => {}
                _ if a.starts_with(LINK_ARG_PREFIX) && spec.is_some() => {
                    return Err(format!("{LINK_ARG_PREFIX} given twice: one Image::bin per bin in build.rs"));
                }
                _ if a.starts_with(LINK_ARG_PREFIX) => {
                    spec = Some(ImageSpec::from_link_arg(a).map_err(|e| format!("{a}: {e}"))?);
                }
                _ if a.ends_with(".rlib") => {
                    let name = Path::new(a).file_name().and_then(|n| n.to_str()).unwrap_or(a);
                    if !name.starts_with("libcompiler_builtins-") {
                        return Err(format!("{name} was not merged by LTO: the profile needs lto = \"fat\""));
                    }
                }
                _ if a.ends_with(".o") => modules.push(PathBuf::from(a)),
                _ => return Err(format!("unexpected argument {a:?}")),
            }
        }
        let out = out.ok_or("no -o")?;
        let spec = spec.ok_or_else(|| {
            format!("no {LINK_ARG_PREFIX}: declare this bin in its package build.rs with t51_image::Image::bin")
        })?;
        let [module] = <[PathBuf; 1]>::try_from(modules).map_err(|m| {
            format!(
                "expected one bitcode object, got {}: the profile needs lto = \"fat\" and codegen-units = 1",
                m.len()
            )
        })?;
        Ok(Link { module, out, spec })
    };
    link().map_err(|why: String| format!("{why}\n  argv: {}", args.join(" ")))
}

impl Link {
    /// Recreates the work directory and replaces `out` by rename, so a relink always starts clean.
    fn run(&self) -> Result<(), String> {
        ensure_bitcode(&self.module)?;
        let mut work = self.out.clone().into_os_string();
        work.push(".t51");
        let work = PathBuf::from(work);
        if work.exists() {
            fs::remove_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
        }
        let include = work.join("include");
        fs::create_dir_all(&include).map_err(|e| format!("{}: {e}", include.display()))?;
        write(&work.join("rt51.bc"), RT51_BC)?;
        write(&include.join("t51.h"), T51_H)?;

        let mut t51 = Command::new(T51);
        t51.args(self.spec.hooks().map(|h| format!("-hook={h}")))
            .arg(format!("-rt={}", work.join("rt51.bc").display()))
            .arg(&self.module);
        let t51 = output(&mut t51)?;
        write(&work.join("t51.log"), &t51.stderr)?;
        if !t51.status.success() {
            return Err(format!(
                "t51 failed:\n{}\nt51 is built against LLVM {T51_LLVM} and reads bitcode from that LLVM or \
                 older; firmware/rust-toolchain.toml pins the rustc that writes it",
                String::from_utf8_lossy(&t51.stderr)
            ));
        }
        write(&work.join("rs51.asm"), &t51.stdout)?;

        tool(Command::new("sdas8051").current_dir(&work).args(["-plosgff", "rs51.asm"]))?;
        tool(
            Command::new("sdcc")
                .current_dir(&work)
                .args(SDCC)
                .arg("-Iinclude")
                .arg("-c")
                .arg(self.spec.harness())
                .args(["-o", "harness.rel"]),
        )?;
        let mut link = Command::new("sdcc");
        link.current_dir(&work).args(SDCC);
        if let Some(addr) = self.spec.data_loc() {
            link.arg("--data-loc").arg(format!("{addr:#04x}"));
        }
        tool(link.args(["harness.rel", "rs51.rel", "-o", "image.ihx"]))?;

        let mut tmp = self.out.clone().into_os_string();
        tmp.push(".tmp");
        fs::copy(work.join("image.ihx"), &tmp).map_err(|e| format!("{}: {e}", work.join("image.ihx").display()))?;
        fs::rename(&tmp, &self.out).map_err(|e| format!("{}: {e}", self.out.display()))
    }
}

/// Raw bitcode (`BC C0 DE`) or the bitcode wrapper (`0B17C0DE` little-endian).
fn ensure_bitcode(module: &Path) -> Result<(), String> {
    let bytes = fs::read(module).map_err(|e| format!("{}: {e}", module.display()))?;
    match bytes.get(..4) {
        Some([0x42, 0x43, 0xc0, 0xde] | [0xde, 0xc0, 0x17, 0x0b]) => Ok(()),
        _ => Err(format!(
            "{} is not LLVM bitcode: rustc ran without -Clinker-plugin-lto (RUSTFLAGS replaces the \
             rustflags of firmware/.cargo/config.toml)",
            module.display()
        )),
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn output(cmd: &mut Command) -> Result<std::process::Output, String> {
    cmd.output().map_err(|e| format!("cannot run {:?}: {e}", cmd.get_program()))
}

/// Runs `cmd`; on failure the error holds the command line and its output.
fn tool(cmd: &mut Command) -> Result<(), String> {
    let o = output(cmd)?;
    if o.status.success() {
        return Ok(());
    }
    Err(format!(
        "{cmd:?} failed ({})\n{}{}",
        o.status,
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FW: &str = "/fw/target/msp430-none-elf/debug/deps";

    fn argv(object: &str, tail: &[&str]) -> Vec<String> {
        let mut v = vec![
            format!("{FW}/{object}"),
            "-Bstatic".into(),
            format!("{FW}/libcompiler_builtins-dc05605589a94b1e.rlib"),
            "-L".into(),
            format!("{FW}/rustczrKkX5/raw-dylibs"),
            "-Bdynamic".into(),
            "-plugin-opt=O2".into(),
            "-plugin-opt=mcpu=generic".into(),
            "-o".into(),
            format!("{FW}/hook_shim-7fc0c260c1d4ab4f"),
            "--strip-debug".into(),
        ];
        v.extend(tail.iter().map(|s| s.to_string()));
        v
    }

    const OBJ: &str = "hook_shim-7fc0c260c1d4ab4f.hook-654f61a149d0b8c2.5a8j7zuusi18tacfsi03cdjza.1x7d7jy.rcgu.o.1t9l08v.rcgu.o";
    const SPEC: &str = "--t51-image=harness=/fw/images/harness/hook_shim.c;hook=rs_hook;data-loc=0x30";

    #[test]
    fn parses_rustc_argv() {
        let link = parse(&argv(OBJ, &[SPEC])).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            link,
            Link {
                module: format!("{FW}/{OBJ}").into(),
                out: format!("{FW}/hook_shim-7fc0c260c1d4ab4f").into(),
                spec: ImageSpec::from_link_arg(SPEC).unwrap(),
            }
        );
    }

    fn rejects(args: &[String], needle: &str) {
        match parse(args) {
            Ok(link) => panic!("accepted {link:?}"),
            Err(e) => assert!(e.contains(needle), "{needle:?} not in: {e}"),
        }
    }

    #[test]
    fn rejects_unknown_argument_naming_it() {
        rejects(&argv(OBJ, &[SPEC, "--gc-sections"]), "\"--gc-sections\"");
        rejects(&argv(OBJ, &["-Wl,-Bstatic", SPEC]), "\"-Wl,-Bstatic\"");
    }

    #[test]
    fn rejects_unmerged_crates() {
        rejects(&argv(OBJ, &[SPEC, "/fw/deps/a.rcgu.o"]), "lto = \"fat\"");
        rejects(&argv(OBJ, &[SPEC, "/fw/deps/libcore-1234.rlib"]), "libcore-1234.rlib");
    }

    #[test]
    fn rejects_missing_or_repeated_spec() {
        rejects(&argv(OBJ, &[]), "build.rs");
        rejects(&argv(OBJ, &[SPEC, SPEC]), "twice");
        rejects(&argv(OBJ, &["--t51-image=harness=rel.c"]), "not absolute");
    }

    #[test]
    fn accepts_only_bitcode_modules() {
        let dir = std::env::temp_dir().join(format!("t51-ld-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let module = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            fs::write(&path, bytes).unwrap();
            ensure_bitcode(&path)
        };
        assert_eq!(module("raw.o", &[0x42, 0x43, 0xc0, 0xde, 0x35, 0x14]), Ok(()));
        assert_eq!(module("wrapped.o", &[0xde, 0xc0, 0x17, 0x0b, 0, 0]), Ok(()));
        let native = module("native.o", b"\x7fELF\x01\x01\x01");
        assert!(native.as_ref().is_err_and(|e| e.contains("-Clinker-plugin-lto")), "{native:?}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_missing_output() {
        let mut a = argv(OBJ, &[SPEC]);
        a.retain(|x| x != "-o" && !x.ends_with("7fc0c260c1d4ab4f"));
        rejects(&a, "-o");
        rejects(&argv(OBJ, &[SPEC, "-o"]), "-o");
    }
}
