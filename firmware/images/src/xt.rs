//! The xt images: one `xtcore` case per image, run on the input the harness provides.

use xtcore::Case;

const IN: *const u8 = xtcore::map::INBUF as usize as *const u8;
const OUT: *mut u8 = xtcore::map::MAILBOX as usize as *mut u8;

/// MAILBOX write offset across calls. Only rs_init zeroes it (XDATA starts random in ucsim).
static mut POS: usize = 0;

/// Runs `case` on the 16 bytes at INBUF and appends the output to MAILBOX.
pub fn run(case: Case) {
    let mut inp = [0u8; 16];
    for k in 0..16 {
        inp[k] = unsafe { core::ptr::read_volatile(IN.add(k)) };
    }
    let mut out = [0u8; 64];
    let n = xtcore::run_case(case, &inp, &mut out);
    unsafe {
        for k in 0..n {
            core::ptr::write_volatile(OUT.add(POS + k), out[k]);
        }
        POS += n;
    }
}
