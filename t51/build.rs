//! Compiles t51.cpp against the LLVM install named by $LLVM (default /usr/lib/llvm-23).
use std::{env, path::PathBuf, process::Command};

fn llvm_config(llvm: &str, args: &[&str]) -> Vec<String> {
    let out = Command::new(format!("{llvm}/bin/llvm-config"))
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("{llvm}/bin/llvm-config: {e}"));
    assert!(out.status.success(), "llvm-config {args:?} failed");
    String::from_utf8(out.stdout).unwrap().split_whitespace().map(str::to_owned).collect()
}

fn main() {
    println!("cargo:rerun-if-env-changed=LLVM");
    println!("cargo:rerun-if-changed=t51.cpp");
    let llvm = env::var("LLVM").unwrap_or_else(|_| "/usr/lib/llvm-23".into());
    let exe = PathBuf::from(env::var("OUT_DIR").unwrap()).join("t51");
    let status = Command::new(format!("{llvm}/bin/clang++"))
        .args(["-O1", "-std=c++17"])
        .args(llvm_config(&llvm, &["--cxxflags"]))
        .arg("t51.cpp")
        .arg("-o")
        .arg(&exe)
        .args(llvm_config(&llvm, &["--ldflags", "--libs", "--system-libs"]))
        .status()
        .unwrap_or_else(|e| panic!("{llvm}/bin/clang++: {e}"));
    assert!(status.success(), "compiling t51.cpp failed");
    println!("cargo:rustc-env=T51_EXE={}", exe.display());
    println!("cargo:rustc-env=T51_LLVM_VERSION={}", llvm_config(&llvm, &["--version"])[0]);
}
