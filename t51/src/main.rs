//! `t51` command: runs the code generator build.rs compiled from t51.cpp.
use std::os::unix::process::CommandExt;
use std::process::Command;

fn main() {
    let err = Command::new(env!("T51_EXE")).args(std::env::args_os().skip(1)).exec();
    eprintln!("t51: cannot run {}: {err}", env!("T51_EXE"));
    std::process::exit(127);
}
