#![no_std]
#![no_main]

#[no_mangle]
pub extern "C" fn rs_hook() {
    images::hook::run()
}
