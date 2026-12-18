//! Firmware images (firmware/images, linked by t51-ld) run in ucsim and are checked against
//! requirements or the host oracle `xtcore::run_case`.

mod images;
mod sim;

use std::collections::BTreeSet;

use xtcore::map::{INBUF, MAILBOX};
use xtcore::Case;

const HOOK_INPUT: [u8; 16] = [
    0x3C, 0xC3, 0xF9, 0xD6, 0x00, 0x80, 0x19, 0x0C, 0x05, 0x0D, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC,
];
/// rs_hook of HOOK_INPUT: sum16 (2 bytes), classify x2, mix32 (4 bytes), lut.
const HOOK_MAILBOX: [u8; 9] = [0x05, 0xef, 0xa2, 0xa1, 0xaf, 0xc3, 0x8b, 0x98, 0x08];
/// harness/hook_shim.c stores B, R2..R7, DPH, DPL, PSW, A, SP after, SP before here.
const SHIM_RECORD: u16 = 0x7E00;

const HOOK_BINS: [&str; 2] = ["hook", "hook_shim"];

#[test]
fn hook() {
    let x = sim::run(&images::get("hook"), &[(INBUF, &HOOK_INPUT)]);
    assert_eq!(x.read(MAILBOX, 9), HOOK_MAILBOX);
}

/// rs_hook through `_rs_hook_entry` from register bank 1 with DATA at 0x30: same result, and
/// every caller register, PSW (bank 1, carry) and SP survive.
#[test]
fn hook_shim() {
    let x = sim::run(&images::get("hook_shim"), &[(INBUF, &HOOK_INPUT)]);
    assert_eq!(x.read(MAILBOX, 9), HOOK_MAILBOX);
    let r = x.read(SHIM_RECORD, 13);
    assert_eq!(r[..11], [0x5b, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x12, 0x34, 0x88, 0xa5]);
    assert_eq!(r[11], r[12], "SP after the hook != SP before");
}

/// Each xt image runs its case on two inputs in one run (harness/xt.c): the first at INBUF,
/// the second at INBUF + 16. The mailbox holds both outputs back to back.
#[test]
fn xt() {
    for case in Case::ALL {
        let image = images::get(case.bin());
        for (a, b) in input_pairs() {
            let x = sim::run(&image, &[(INBUF, &a), (INBUF + 16, &b)]);
            let want = [oracle(case, &a), oracle(case, &b)].concat();
            assert_eq!(x.read(MAILBOX, want.len()), want, "{case:?} on {a:02x?}, {b:02x?}");
        }
    }
}

fn oracle(case: Case, input: &[u8; 16]) -> Vec<u8> {
    let mut out = [0u8; 64];
    let n = xtcore::run_case(case, input, &mut out);
    out[..n].to_vec()
}

/// The pair ctest/main.c uses, then pairs from a fixed-seed LCG.
fn input_pairs() -> Vec<([u8; 16], [u8; 16])> {
    const VA: [u8; 16] = [0xF0, 0x05, 0x34, 0x92, 0xA7, 0x3B, 0x78, 0x56, 0x34, 0x12, 0x07, 0x00, 0x1D, 0x0B, 0x05, 0x02];
    const VB: [u8; 16] = [0x7F, 0x80, 0xFF, 0xFF, 0x00, 0x80, 0x01, 0x00, 0x00, 0x80, 0xFD, 0xFF, 0x21, 0x03, 0xFA, 0x09];
    let mut state: u64 = 0x5eed_8051;
    let mut vector = || {
        [0u8; 16].map(|_| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 56) as u8
        })
    };
    let mut pairs = vec![(VA, VB)];
    for _ in 0..6 {
        pairs.push((vector(), vector()));
    }
    pairs
}

#[test]
fn every_firmware_bin_has_a_test() {
    let bins: BTreeSet<String> = std::fs::read_dir(images::firmware_dir().join("images/src/bin"))
        .unwrap()
        .map(|e| e.unwrap().path().file_stem().unwrap().to_str().unwrap().to_owned())
        .collect();
    let tested: BTreeSet<String> =
        HOOK_BINS.iter().copied().chain(Case::ALL.iter().map(|c| c.bin())).map(String::from).collect();
    assert_eq!(bins, tested);
}
