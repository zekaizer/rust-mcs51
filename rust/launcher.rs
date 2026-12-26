//! `rustc`, `rustdoc`, `clippy-driver` and `cargo` in the folder `bin` of the toolchain.
//!
//! The programs themselves are in `libexec`, unmodified. The compilers find the target in our folder, but read a target
//! file only with `-Zunstable-options`, and a stable rustc accepts that only with `RUSTC_BOOTSTRAP=1`. This adds both
//! when the target is ours, and an option that keeps the place of the toolchain out of images, so that nobody has to
//! configure it. Build scripts and procedural macros run on the host and see a plain stable compiler.
//!
//! cargo gets the folder `bin` at the end of its search path, where it finds the runner `mcs51-emu`.

use std::os::unix::process::CommandExt;
use std::process::Command;
use std::{env, process};

const TARGET: &str = "mcs51-unknown-none";

fn main() {
    let this = env::current_exe().expect("the path of this program");
    let (Some(name), Some(toolchain)) = (this.file_name(), this.ancestors().nth(2)) else {
        unreachable!("this program is a file in the folder `bin` of the toolchain");
    };
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let ours = args.iter().any(|a| *a == *format!("--target={TARGET}"))
        || args.windows(2).any(|a| a[0] == "--target" && a[1] == TARGET);

    let path = toolchain.join("libexec").join(name);
    let mut program = Command::new(&path);
    program.args(&args);
    if name == "cargo" {
        // rustup does not put the folder there. At the end it hides nothing: rustup and the user keep their tools.
        let path = env::var_os("PATH");
        let folders = path.iter().flat_map(env::split_paths).chain([toolchain.join("bin")]);
        program.env("PATH", env::join_paths(folders).expect("a folder of a toolchain has no colon in its path"));
    } else if ours {
        program.arg("-Zunstable-options").env("RUSTC_BOOTSTRAP", "1");
        // Code inlined from `core` keeps the path `/rustc/<commit>`. rustc would replace it with the place of this
        // toolchain, and a panic message would carry that into the image.
        program.arg("-Ztranslate-remapped-path-to-local-path=no");
        // Our linker puts the images of examples where cargo puts the examples.
        if let Some(root) = args.iter().find(|a| a.to_str().is_some_and(|a| a.ends_with(".rs"))) {
            program.env("MCS51_CRATE_ROOT", root);
        }
    }
    let error = program.exec();
    eprintln!("error: cannot run {}: {error}", path.display());
    process::exit(1);
}
