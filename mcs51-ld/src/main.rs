//! The linker that rustc calls for the target `mcs51-unknown-none`.
//!
//! rustc passes the crates of the program. This adds what every program for an 8051 needs: a linker script made from
//! the profile of the chip, the startup code and the runtime library. Our `ld.lld` then generates the machine code and
//! links it. Beside `name.elf` come `name.hex`, `name.bin`, `name.map` and `name.size`, a report of the memory in use.
//!
//! The profile is the file `mcs51.toml` in one of the directories that rustc passes with `-L`. A build script adds such
//! a directory with `cargo::rustc-link-search`, in the crate of the program or in any crate it depends on. Without a
//! profile the program is for the plain 8052 of `default.toml`.

mod cargo;
mod elf;
mod image;
mod map;
mod profile;
mod report;
mod script;
mod stack;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use elf::Elf;
use map::Names;
use profile::{Profile, Ram};
use report::Usage;
use stack::{Context, Need};

const PROFILE: &str = "mcs51.toml";

fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let result = match &args[..] {
        [option, elf, directories @ ..] if option == "--stack" => print_stack(Path::new(elf), directories),
        _ => link(args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn link(args: Vec<String>) -> Result<(), String> {
    if let Some(file) = args.iter().find(|a| a.starts_with('@')) {
        return Err(format!("arguments in a file ({file}) are not supported"));
    }
    let output = PathBuf::from(values(&args, "-o").next().ok_or("rustc passed no output file (-o)")?);
    let (profile, origin) = find_profile(values(&args, "-L"))?;
    let part = |extension| output.with_extension(extension);

    let ram = match profile.ram {
        Ram::Xdata => "-mcs51-ram=xdata",
        Ram::Idata => "-mcs51-ram=idata",
    };
    let registers = profile.iram.registers;
    // The library for 24 has no number in its name.
    let runtime = match registers.count {
        24 => "libmcs51rt.a".into(),
        count => format!("libmcs51rt-{count}.a"),
    };
    let root = target_root()?;
    let mut lld = Command::new(root.join("llvm/bin/ld.lld"));
    // Symbols say where calls through pointers go. The image has none of them anyway.
    lld.args(args.iter().map(|arg| if arg == "--strip-all" { "--strip-debug" } else { arg }))
        .args(["-m", "elf32-mcs51", "--gc-sections"])
        // What a plain reference means and where locals live.
        .args(["-mllvm", ram])
        .args(["-mllvm", &format!("-mcs51-first-register={}", registers.first)])
        .args(["-mllvm", &format!("-mcs51-registers={}", registers.count)])
        .arg("-T")
        .arg(part("ld"))
        .arg(format!("-Map={}", part("map").display()))
        .args(["startup.o", &runtime].map(|f| root.join("lib/self-contained").join(f)))
        .stdout(Stdio::inherit());
    if profile.code.ranges.len() > 1 || profile.xdata().len() > 1 || profile.iram_for_variables().len() > 1 {
        // What does not fit in one range goes to the next.
        lld.arg("--enable-non-contiguous-regions");
    }

    // Only the linked program shows whether a step of the startup code has something to do. If one has not, link again
    // without it.
    let mut startup = script::startup(&profile);
    let elf = loop {
        write(&part("ld"), script::generate(&profile, &origin, &startup))?;
        let result = lld.output().map_err(|e| format!("{}: {e}", lld.get_program().display()))?;
        let messages = String::from_utf8_lossy(&result.stderr);
        eprint!("{messages}");
        if !result.status.success() {
            return Err(what_does_not_fit(&messages, &part("map"))
                .unwrap_or_else(|| format!("ld.lld failed ({})", result.status)));
        }
        let elf = Elf::parse(&read(&output)?).ok_or("ld.lld wrote a file that is not a 32-bit ELF file")?;
        let all = startup.len();
        startup.retain(|step| step.is_needed(&elf));
        if startup.len() == all {
            break elf;
        }
    };

    let outputs = finish(&profile, &elf, &output);
    if outputs.is_err() {
        // An ELF file that breaks a rule of the profile must not be taken for a good one.
        fs::remove_file(&output).map_err(|e| format!("{}: {e}", output.display()))?;
    }
    outputs?;
    cargo::copy_to_profile_directory(&output, ["hex", "bin", "map", "size"])
        .map_err(|e| format!("cannot copy the output files: {e}"))
}

/// What the report says about the stack, for a program that is linked already. The map must be beside it. As for a link,
/// `-L` names the directory of the profile.
fn print_stack(file: &Path, directories: &[String]) -> Result<(), String> {
    let (profile, _) = find_profile(values(directories, "-L"))?;
    let elf = Elf::parse(&read(file)?).ok_or("this is not a 32-bit ELF file")?;
    let need = Need::of(&elf, &names(file)?, &profile)?;
    let mut unknown = Vec::new();
    for (context, bytes) in need.stacks() {
        match bytes {
            Ok(bytes) => println!("the {context} needs {bytes} bytes of stack"),
            Err(reason) if *context == Context::Program => unknown.push(reason.into()),
            Err(reason) => unknown.push(format!("{context}: {reason}")),
        }
    }
    print!("{}", need.chains(|_| true));
    if unknown.is_empty() { Ok(()) } else { Err(unknown.join("\nerror: ")) }
}

/// The names of the functions in the program `file`.
fn names(file: &Path) -> Result<Names, String> {
    Ok(Names::parse(&String::from_utf8_lossy(&read(&file.with_extension("map"))?)))
}

/// `ld.lld` names only the section and the region. This names the variables behind them.
fn what_does_not_fit(messages: &str, map: &Path) -> Option<String> {
    let (_, memory) = [("XDATA", "XDATA"), ("IRAM", "internal RAM")]
        .into_iter()
        .find(|(region, _)| messages.contains(&format!("will not fit in region '{region}")))?;
    let map = fs::read_to_string(map).ok()?;
    let largest = map::variables(&map, memory).into_iter().take(5);
    let largest = largest.map(|(name, size)| format!("{name} {size}")).collect::<Vec<_>>().join(", ");
    Some(format!("the variables do not fit in the {memory} of the profile. The largest, in bytes: {largest}"))
}

/// Checks the linked program and writes the files made from it.
fn finish(profile: &Profile, elf: &Elf, output: &Path) -> Result<(), String> {
    if let Some(s) = elf.sections.iter().find(|s| !script::has_place_for(&s.name)) {
        return Err(format!("the profile gives no place to the section {} ({} bytes)", s.name, s.size));
    }
    let usage = Usage::of(elf, profile, Need::of(elf, &names(output)?, profile)?);
    let problems = usage.over_budget(profile).into_iter().chain(usage.stack_problem(profile)).collect::<Vec<_>>();
    if !problems.is_empty() {
        return Err(problems.join("\nerror: "));
    }
    write(&output.with_extension("hex"), image::hex(&elf.code))?;
    write(&output.with_extension("bin"), image::binary(&elf.code, profile.code.ranges[0].start))?;
    write(&output.with_extension("size"), usage.text(profile))
}

/// The profile and what to call it in messages.
fn find_profile<'a>(directories: impl Iterator<Item = &'a str>) -> Result<(Profile, String), String> {
    let mut files = BTreeSet::new();
    for directory in directories {
        let file = Path::new(directory).join(PROFILE);
        if file.exists() {
            files.insert(file.canonicalize().map_err(|e| format!("{}: {e}", file.display()))?);
        }
    }
    let Some(file) = files.pop_first() else {
        return Ok((Profile::default(), "the default profile".into()));
    };
    if let Some(other) = files.first() {
        return Err(format!("the program has two profiles: {} and {}", file.display(), other.display()));
    }
    let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let profile = Profile::parse(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok((profile, file.display().to_string()))
}

/// The values of `option`, in the forms `-o value` and `-ovalue`.
fn values<'a>(args: &'a [String], option: &'a str) -> impl Iterator<Item = &'a str> {
    args.iter().enumerate().filter_map(move |(i, arg)| match arg.strip_prefix(option)? {
        "" => args.get(i + 1).map(String::as_str),
        value => Some(value),
    })
}

/// The folder of the target in the toolchain: this program is `lib/rustlib/<host>/bin/mcs51-ld`.
fn target_root() -> Result<PathBuf, String> {
    let program = env::current_exe().map_err(|e| format!("cannot find the toolchain: {e}"))?;
    let rustlib = program.ancestors().nth(3).ok_or("mcs51-ld is not in a toolchain")?;
    Ok(rustlib.join("mcs51-unknown-none"))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), String> {
    fs::write(path, contents).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_have_their_value_in_the_same_or_in_the_next_argument() {
        let args = ["-L", "a", "-o", "out.elf", "-Lb", "x.o"].map(String::from);
        assert_eq!(values(&args, "-L").collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(values(&args, "-o").collect::<Vec<_>>(), ["out.elf"]);
    }
}
