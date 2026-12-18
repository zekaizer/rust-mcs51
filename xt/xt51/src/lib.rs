#![no_std]
const IN: *const u8 = 0x7D00 as *const u8;
const OUT: *mut u8 = 0x7C00 as *mut u8;
const CASE: u8 = parse(env!("XT_CASE"));
const fn parse(s: &str) -> u8 {
    let b = s.as_bytes();
    let mut v = 0u8;
    let mut k = 0;
    while k < b.len() { v = v * 10 + (b[k] - b'0'); k += 1; }
    v
}
static mut POS: usize = 0;

#[no_mangle]
pub extern "C" fn run_tests() {
    let mut inp = [0u8; 16];
    for k in 0..16 { inp[k] = unsafe { core::ptr::read_volatile(IN.add(k)) }; }
    let mut out = [0u8; 64];
    let n = xtcore::run_case(CASE, &inp, &mut out);
    unsafe {
        for k in 0..n { core::ptr::write_volatile(OUT.add(POS + k), out[k]); }
        POS += n;
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
