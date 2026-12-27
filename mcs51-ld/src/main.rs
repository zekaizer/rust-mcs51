//! The linker that rustc calls for the target `mcs51-unknown-none`.
//!
//! rustc passes the crates of the program. This adds what every program for an 8051 needs: a linker script made from
//! the profile of the chip, the startup code and the runtime library. Our `ld.lld` then generates the machine code and
//! links it. Beside `name.elf` come `name.hex`, `name.bin`, `name.map` and `name.size`, a report of the memory in use.
//!
//! The profile is the file `mcs51.toml` in one of the directories that rustc passes with `-L`. A build script adds such
//! a directory with `cargo::rustc-link-search`, in the crate of the program or in any crate it depends on. Without a
//! profile the program is for the plain 8052 of `default.toml`.
//!
//! Object files and libraries of SDCC can be among the files, see `docs/sdcc.md`.

mod cargo;
mod elf;
mod image;
mod map;
mod profile;
mod report;
mod script;
mod sdcc;
mod stack;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use elf::Elf;
use map::Names;
use profile::{Address, Profile, Ram};
use report::{Overlay, Usage};
use script::Step;
use sdcc::{FIXED_CODE, Layout, Objects, Places, Wish};
use stack::{Context, Need};

const PROFILE: &str = "mcs51.toml";

fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let result = match &args[..] {
        [option, elf, directories @ ..] if option == "--stack" => print_stack(Path::new(elf), directories),
        [option] if option == "--version" => {
            println!("mcs51-ld {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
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

fn link(mut args: Vec<String>) -> Result<(), String> {
    if let Some(file) = args.iter().find(|a| a.starts_with('@')) {
        return Err(format!("arguments in a file ({file}) are not supported"));
    }
    let output = PathBuf::from(values(&args, "-o").next().ok_or("rustc passed no output file (-o)")?);
    let (mut profile, origin) = find_profile(values(&args, "-L"))?;
    let objects = Objects::convert(&mut args, &output.with_extension("sdcc"))?;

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
    let command = |profile: &Profile| {
        let mut lld = Command::new(root.join("llvm/bin/ld.lld"));
        // Symbols say where calls through pointers go. The image has none of them anyway.
        lld.args(args.iter().map(|arg| if arg == "--strip-all" { "--strip-debug" } else { arg }))
            .args(["-m", "elf32-mcs51", "--gc-sections"])
            // What a plain reference means and where locals live.
            .args(["-mllvm", ram])
            .args(["-mllvm", &format!("-mcs51-first-register={}", registers.first)])
            .args(["-mllvm", &format!("-mcs51-registers={}", registers.count)])
            .arg("-T")
            .arg(output.with_extension("ld"))
            .arg(format!("-Map={}", output.with_extension("map").display()))
            .args(["startup.o", &runtime].map(|f| root.join("lib/self-contained").join(f)))
            .stdout(Stdio::inherit());
        if profile.code.ranges.len() > 1 || profile.xdata().len() > 1 || profile.iram_for_variables().len() > 1 {
            // What does not fit in one range goes to the next.
            lld.arg("--enable-non-contiguous-regions");
        }
        lld
    };
    let outputs = run_linker(&mut profile, &origin, &output, &objects, command)
        .and_then(|(elf, need, overlay)| finish(&profile, &elf, need, overlay, &output));
    if outputs.is_err() && output.exists() {
        // An ELF file that breaks a rule of the profile must not be taken for a good one.
        fs::remove_file(&output).map_err(|e| format!("{}: {e}", output.display()))?;
    }
    outputs?;
    cargo::copy_to_profile_directory(&output, ["hex", "bin", "map", "size"])
        .map_err(|e| format!("cannot copy the output files: {e}"))
}

/// Runs `ld.lld`, which `command` makes, until the linker script fits the program. Only the linked program shows which
/// steps of the startup code have something to do, which tasks there are and how much stack each of them needs, which
/// bytes its `objects` reserve in `profile`, and whether they can share some.
fn run_linker(
    profile: &mut Profile,
    origin: &str,
    output: &Path,
    objects: &Objects,
    command: impl Fn(&Profile) -> Command,
) -> Result<(Elf, Need, Overlay), String> {
    let (given, mut places) = (profile.clone(), Places::default());
    let mut startup = script::startup(profile);
    let mut tasks = BTreeMap::new();
    let mut is_first = true;
    // The program that says what `places` has to have.
    let mut linked = None;
    // Objects share bytes until there is a reason against it, or no place is left.
    let (mut wish, mut reason) = (Wish { place: Some(0), taken: Vec::new() }, None);
    loop {
        write(&output.with_extension("ld"), script::generate(profile, origin, &startup, &tasks, objects, &places))?;
        let mut lld = command(profile);
        if is_first {
            // The program may use the symbols for the stacks of its tasks. The next link has them, and rejects the
            // program if it still misses a symbol.
            lld.arg("--warn-unresolved-symbols");
        }
        let result = lld.output().map_err(|e| format!("{}: {e}", lld.get_program().display()))?;
        let messages = String::from_utf8_lossy(&result.stderr);
        if !result.status.success() {
            let lacks_room = messages.contains("region 'IRAM") || messages.contains("internal RAM");
            if let Some(elf) = linked.as_ref().filter(|_| lacks_room && places.shared().is_some()) {
                wish.place = wish.place.map(|place| place + 1);
                places = objects.places(elf, &given, &wish)?;
                startup = reserve(profile, &places);
                continue;
            }
            eprint!("{messages}");
            let problem = what_does_not_fit(&messages, &output.with_extension("map"))
                .or_else(|| sdcc::missing_variables(&messages))
                .unwrap_or_else(|| format!("ld.lld failed ({})", result.status));
            let note = match &linked {
                Some(elf) if lacks_room => Overlay::of(elf, objects, &places, reason)?.note(),
                _ => String::new(),
            };
            return Err(problem + &note);
        }
        let elf = Elf::parse(&read(output)?).ok_or("ld.lld wrote a file that is not a 32-bit ELF file")?;
        let warnings = objects.check(&elf, &given)?;
        if linked.is_none() {
            wish.taken = script::taken(profile, &elf);
        }
        let needed = objects.places(&elf, &given, &wish)?;
        if needed != places {
            places = needed;
            startup = reserve(profile, &places);
            linked = Some(elf);
            continue;
        }
        let mut need = Need::of(&elf, &names(output, profile)?, profile, &objects.layout(&elf, &places)?)?;
        need.warnings.extend(warnings);

        let all = startup.len();
        startup.retain(|step| step.is_needed(&elf));
        let misses_symbols = is_first && messages.contains("undefined symbol: ");
        is_first = false;
        let overlay = Overlay::of(&elf, objects, &places, reason.clone())?;
        let has_grown = grow_stacks(&mut tasks, &need, &elf, profile).map_err(|problem| problem + &overlay.note())?;
        if has_grown || startup.len() != all || misses_symbols {
            continue;
        }
        if places.shared().is_some() && need.unshared.is_some() {
            (wish.place, reason) = (None, need.unshared.take());
            places = objects.places(&elf, &given, &wish)?;
            startup = reserve(profile, &places);
            linked = Some(elf);
            continue;
        }
        eprint!("{messages}");
        return Ok((elf, need, overlay));
    }
}

/// Keeps the variables away from the `places`, and gives the steps of the startup code for what is left.
fn reserve(profile: &mut Profile, places: &Places) -> Vec<Step> {
    profile.reserved = places.reserved.clone();
    script::startup(profile)
}

/// Gives the stack of each task the bytes that it needs in this program, or those of the profile. False if it has them
/// already. No stack gets smaller, so this comes to an end even if a place changes what the program does.
fn grow_stacks(tasks: &mut BTreeMap<String, u32>, need: &Need, elf: &Elf, profile: &Profile) -> Result<bool, String> {
    let mut has_grown = false;
    for (context, bytes) in need.stacks() {
        let Context::Task(name) = context else { continue };
        let claim = profile.tasks.get(name).and_then(|task| task.size);
        // `finish` rejects the program if nobody knows how much it is.
        let bytes = claim.map_or(bytes.unwrap_or(0), u32::from);
        if tasks.get(name).is_none_or(|size| bytes > *size) {
            tasks.insert(name.clone(), bytes);
            has_grown = true;
        }
    }

    let placed = tasks.iter().filter(|(name, _)| profile.task_range(name).is_none());
    let room = script::room_for_stacks(profile, elf);
    if placed.clone().map(|(_, size)| size).sum::<u32>() > room.end - room.start {
        let sizes = placed.map(|(name, size)| format!("{name} {size}")).collect::<Vec<_>>().join(", ");
        return Err(format!(
            "the stacks of the tasks do not fit in the internal RAM that the variables leave, {}. Their bytes: {sizes}\n{}",
            report::internal(room),
            need.chains(|context| *context != Context::Program).trim_end()
        ));
    }
    Ok(has_grown)
}

/// What the report says about the stack, for a program that is linked already. The map must be beside it. As for a link,
/// `-L` names the directory of the profile.
fn print_stack(file: &Path, directories: &[String]) -> Result<(), String> {
    let (profile, _) = find_profile(values(directories, "-L"))?;
    let elf = Elf::parse(&read(file)?).ok_or("this is not a 32-bit ELF file")?;
    let need = Need::of(&elf, &names(file, &profile)?, &profile, &Layout::default())?;
    let mut unknown = Vec::new();
    for (context, bytes) in need.stacks() {
        match bytes {
            Ok(bytes) => {
                // corpus/run.py reads the line of the program to its end.
                let place = script::stack(&profile, &elf, context).filter(|_| *context != Context::Program);
                let place = place.map_or(String::new(), |place| format!(" and has {}", report::internal(place)));
                println!("the {context} needs {bytes} bytes of stack{place}");
            }
            Err(reason) if *context == Context::Program => unknown.push(reason.into()),
            Err(reason) => unknown.push(format!("{context}: {reason}")),
        }
    }
    print!("{}", need.chains(|_| true));
    if unknown.is_empty() { Ok(()) } else { Err(unknown.join("\nerror: ")) }
}

/// The names of the functions in the program `file`, and of those that the profile lists outside of it.
fn names(file: &Path, profile: &Profile) -> Result<Names, String> {
    let mut names = Names::parse(&String::from_utf8_lossy(&read(&file.with_extension("map"))?));
    for Address(at) in profile.stack.outside.keys() {
        names.add(*at, format!("{at:#06x} outside of the image"));
    }
    Ok(names)
}

/// `ld.lld` names only the section and the region. This names the variables behind them.
fn what_does_not_fit(messages: &str, map: &Path) -> Option<String> {
    if messages.contains(FIXED_CODE) && messages.contains("overlaps") {
        return Some("an object has CODE at a fixed address. Leave a hole for it in the ranges of [code]".into());
    }
    let (_, memory) = [("XDATA", "XDATA"), ("IRAM", "internal RAM")]
        .into_iter()
        .find(|(region, _)| messages.contains(&format!("will not fit in region '{region}")))?;
    let map = fs::read_to_string(map).ok()?;
    let largest = map::variables(&map, memory).into_iter().take(5);
    let largest = largest.map(|(name, size)| format!("{name} {size}")).collect::<Vec<_>>().join(", ");
    Some(format!("the variables do not fit in the {memory} of the profile. The largest, in bytes: {largest}"))
}

/// Checks the linked program and writes the files made from it.
fn finish(profile: &Profile, elf: &Elf, need: Need, overlay: Overlay, output: &Path) -> Result<(), String> {
    if let Some(s) = elf.sections.iter().find(|s| !script::has_place_for(&s.name)) {
        return Err(format!("the profile gives no place to the section {} ({} bytes)", s.name, s.size));
    }
    let (mut problems, warnings) = (need.conflicts.clone(), need.warnings.clone());
    let usage = Usage::of(elf, profile, need, overlay);
    problems.extend(usage.over_budget(profile).into_iter().chain(usage.stack_problems(profile)));
    if !problems.is_empty() {
        return Err(problems.join("\nerror: "));
    }
    warnings.iter().for_each(|warning| eprintln!("warning: {warning}"));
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
