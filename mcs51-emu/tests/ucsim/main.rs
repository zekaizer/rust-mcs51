//! Compares the emulator with ucsim, instruction by instruction and program by program.
//!
//! `cargo test` does a few seconds of it, always from the same seed. More, from other seeds:
//!
//! ```text
//! cargo test --release -p mcs51-emu --test ucsim -- --seed 7 --instructions 1000000 --programs 5000
//! ```
//!
//! A failure names the first instruction after which the machines differ. That does not say which one is right: look
//! into the manual. If it is the emulator, it needs a fix and a test. If it is ucsim, it needs an entry in `known.rs`.
//!
//! What this cannot find is a mistake that both make. One is known: by the manual (3-25), the requests of a machine cycle
//! are polled in the next one, so a request from the last cycle of an instruction waits for one more instruction. Both
//! machines enter the handler at once.

mod compare;
mod instructions;
mod known;
mod programs;
mod random;
mod s51;
mod state;

use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, thread};

use compare::Comparison;
use programs::Program;
use random::Random;
use s51::{End, Levels};

/// Runs of ucsim at the same time.
const THREADS: usize = 3;
/// Failures after which a test stops.
const ENOUGH: usize = 3;

struct Options {
    seed: u64,
    instructions: usize,
    programs: usize,
    /// Parts of the names of the tests to run, as for any other test. All if there are none.
    filters: Vec<String>,
}

fn options() -> Result<Options, String> {
    let mut options = Options { seed: 1, instructions: 20_000, programs: 100, filters: Vec::new() };
    let mut arguments = env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut number = || {
            let value = arguments.next().ok_or(format!("{argument} needs a number"))?;
            value.parse::<u64>().map_err(|error| format!("{argument} {value}: {error}"))
        };
        match argument.as_str() {
            "--seed" => options.seed = number()?,
            "--instructions" => options.instructions = number()? as usize,
            "--programs" => options.programs = number()? as usize,
            // `cargo test -- ARGUMENTS` gives these to every test.
            "--nocapture" | "--show-output" | "--quiet" | "-q" => {}
            _ if argument.starts_with('-') => return Err(format!("unknown argument {argument}")),
            _ => options.filters.push(argument),
        }
    }
    Ok(options)
}

fn main() -> ExitCode {
    match options().and_then(compare) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the tests. False if one of them failed.
fn compare(options: Options) -> Result<bool, String> {
    let Some(version) = s51::version()? else {
        println!("test ucsim ... ignored, there is no s51");
        return Ok(true);
    };
    println!("comparing with ucsim {version}, seed {}", options.seed);

    let Options { seed, instructions, programs, filters } = options;
    let test = |name: &str, count, job: &(dyn Fn(usize) -> Result<(), String> + Sync)| {
        let chosen = filters.is_empty() || filters.iter().any(|filter| name.contains(filter));
        !chosen || run(name, count, job)
    };
    let random = |number: usize| Random::new(seed << 32 | number as u64);
    let batches = instructions.div_ceil(instructions::CASES);
    let results = [
        test("known_differences", known::CASES.len(), &|number| known::CASES[number].check()),
        test("instructions", batches, &|number| compare_instructions(&mut random(number))),
        test("programs", programs, &|number| compare_program(&mut random(number))),
    ];
    Ok(!results.contains(&false))
}

fn compare_instructions(random: &mut Random) -> Result<(), String> {
    let batch = instructions::batch(random);
    let comparison = Comparison::new(&batch.image, random.next() as u32, levels(random));
    if comparison.run(batch.end)?.is_same() {
        return Ok(());
    }
    Err(comparison.first_difference(batch.end)?.to_string())
}

/// Something outside that pulls some pins low.
fn levels(random: &mut Random) -> Levels {
    let mut levels = std::array::from_fn(|_| random.byte() | random.byte());
    // ucsim keeps a fall of T2EX for later, and takes the high byte of an address for `movx` from the pins of P2.
    levels[1] |= 0x02;
    levels[2] = 0xff;
    levels
}

fn compare_program(random: &mut Random) -> Result<(), String> {
    let program = Program::random(random);
    let seed = random.next() as u32;
    let levels = levels(random);
    let end = End::Clock(1_000 + random.below(60_000) as u64);
    if Comparison::new(&program.image(), seed, levels).run(end)?.is_same() {
        return Ok(());
    }
    let differs = |program: &Program| {
        Comparison::new(&program.image(), seed, levels).run(end).is_ok_and(|outcome| !outcome.is_same())
    };
    let program = program.reduce(differs);
    let image = program.image();
    let comparison = Comparison::new(&image, seed, levels);
    let (first, last) = program.extent();
    Err(format!("{}\n{}", comparison.first_difference(end)?, comparison.listing(first, last)?))
}

/// Does `job` for the numbers below `count` and reports. False if one of them failed.
fn run(name: &str, count: usize, job: &(dyn Fn(usize) -> Result<(), String> + Sync)) -> bool {
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    if number >= count || failures.lock().unwrap().len() >= ENOUGH {
                        break;
                    }
                    if let Err(failure) = job(number) {
                        failures.lock().unwrap().push(format!("{name} {number}: {failure}"));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    println!("test {name} ... {} ({count})", if failures.is_empty() { "ok" } else { "FAILED" });
    for failure in &failures {
        println!("{failure}");
    }
    failures.is_empty()
}
