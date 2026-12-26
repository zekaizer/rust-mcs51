//! The program `mcs51-emu` as its user sees it.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PROGRAM: &str = env!("CARGO_BIN_EXE_mcs51-emu");

/// Runs the bytes `code` from address 0 on, with more arguments.
fn run(name: &str, code: &[u8], arguments: &[&str]) -> Output {
    let mut record = vec![code.len() as u8, 0, 0, 0];
    record.extend(code);
    record.push(record.iter().fold(0u8, |sum, byte| sum.wrapping_sub(*byte)));
    let digits = record.iter().map(|byte| format!("{byte:02X}")).collect::<String>();
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&file, format!(":{digits}\n:00000001FF\n")).unwrap();
    Command::new(PROGRAM).arg(file).args(arguments).output().unwrap()
}

/// The exit status, stdout and stderr.
fn results(output: &Output) -> (Option<i32>, &str, &str) {
    let text = |bytes| str::from_utf8(bytes).unwrap();
    (output.status.code(), text(&output.stdout), text(&output.stderr))
}

#[test]
fn shows_what_the_serial_port_sends_until_the_program_stops() {
    let output = run(
        "sends.hex",
        &[
            0x75, 0x89, 0x20, // 00: mov TMOD, #0x20
            0x75, 0x8d, 0xfd, // 03: mov TH1, #0xfd
            0x75, 0x98, 0x40, // 06: mov SCON, #0x40
            0xd2, 0x8e, //       09: setb TR1
            0x75, 0x99, b'o', // 0b: mov SBUF, #'o'
            0x30, 0x99, 0xfd, // 0e: jnb TI, .
            0xc2, 0x99, //       11: clr TI
            0x75, 0x99, b'k', // 13: mov SBUF, #'k'
            0x80, 0xfe, //       16: sjmp .
        ],
        &["--time", "1"],
    );
    let (status, sent, messages) = results(&output);
    assert_eq!((status, sent), (Some(0), "ok"), "{messages}");
    assert!(messages.contains("the program stops at 0x0016"), "{messages}");
}

#[test]
fn a_time_limit_ends_a_program_that_never_stops() {
    let output = run("endless.hex", &[0x00, 0x80, 0xfd], &["--time", "0.01"]); // nop; sjmp .-1
    let (status, sent, messages) = results(&output);
    assert_eq!((status, sent), (Some(0), ""), "{messages}");
    assert!(messages.contains("10ms are over, the program is at 0x000"), "{messages}");
}

#[test]
fn a_dump_shows_the_state_at_the_end() {
    let code = [
        0x90, 0x12, 0x34, // 00: mov dptr, #0x1234
        0x74, 0x5a, //       03: mov a, #0x5a
        0xf0, //             05: movx @dptr, a
        0x78, 0xff, //       06: mov r0, #0xff
        0xf6, //             08: mov @r0, a
        0xc0, 0xe0, //       09: push acc
        0xd0, 0xf0, //       0b: pop b
        0x80, 0xfe, //       0d: sjmp .
    ];
    let output = run("dump.hex", &code, &["--dump"]);
    let (status, _, messages) = results(&output);
    assert_eq!(status, Some(0), "{messages}");
    let line = |start: &str| messages.lines().find(|line| line.starts_with(start)).unwrap_or("");
    assert!(line("pc=").starts_with("pc=0x000d a=0x5a b=0x5a dptr=0x1234 sp=0x07 "), "{messages}");
    assert_eq!(line("highest "), "highest sp=0x08", "{messages}");
    assert!(line("iram 0xf0: ").ends_with(" 5a"), "{messages}");
    assert!(line("xdata 0x1230: ").split(' ').nth(2 + 4) == Some("5a"), "{messages}");
    let rows =
        |start: &str| messages.lines().filter(|line| line.starts_with(start) && line.split(' ').count() == 18).count();
    assert_eq!((rows("iram "), rows("xdata ")), (0x10, 0x1000));
}

#[test]
fn a_fault_shows_the_way_to_it() {
    let code = [
        0x12, 0x00, 0x05, // 00: lcall 5
        0x80, 0xfe, //       03: sjmp .
        0x12, 0x01, 0x00, // 05: lcall 0x100
    ];
    let output = run("fault.hex", &code, &[]);
    let (status, _, messages) = results(&output);
    assert_eq!(status, Some(1), "{messages}");
    let lines = messages.lines().collect::<Vec<_>>();
    let expected = ["error: 0x0100: there is no program at 0x0100", "from 0x0005", "from 0x0000"];
    assert_eq!(lines[..3], expected, "{messages}");
    assert!(lines[3].starts_with("pc=0x0100 "), "{messages}");
}

#[test]
fn a_call_that_has_returned_is_not_on_the_way() {
    let code = [
        0x12, 0x00, 0x07, // 00: lcall 7
        0x12, 0x00, 0x08, // 03: lcall 8
        0x00, //             06: nop
        0x22, //             07: ret
        0xa5, //             08: undefined
    ];
    let output = run("returned.hex", &code, &[]);
    let (_, _, messages) = results(&output);
    let expected = ["error: 0x0008: the instruction 0xa5 is not defined", "from 0x0003"];
    assert_eq!(messages.lines().take(2).collect::<Vec<_>>(), expected, "{messages}");
    assert!(messages.lines().nth(2).unwrap().starts_with("pc="), "{messages}");
}

#[test]
fn what_cannot_run_has_a_status_of_its_own() {
    for (arguments, message) in [
        (&["no/such.hex"][..], "error: cannot read no/such.hex: No such file"),
        (&[env!("CARGO_MANIFEST_PATH")], "is not a program for the 8051: neither an ELF file nor an Intel HEX file"),
        (&[], "usage: mcs51-emu FILE"),
        (&["a", "b"], "usage: mcs51-emu FILE"),
        (&["a", "--speed"], "usage: mcs51-emu FILE"),
        (&["a", "--time"], "usage: mcs51-emu FILE"),
        (&["a", "--time", "-1"], "usage: mcs51-emu FILE"),
    ] {
        let output = Command::new(PROGRAM).args(arguments).output().unwrap();
        let (status, _, messages) = results(&output);
        assert_eq!(status, Some(2), "{messages}");
        assert!(messages.contains(message), "{messages}");
    }
    let output = Command::new(PROGRAM).arg("--help").output().unwrap();
    assert!(matches!(results(&output), (Some(0), help, "") if help.starts_with("usage: mcs51-emu FILE")));
}
