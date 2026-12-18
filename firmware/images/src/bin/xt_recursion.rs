#![no_std]
#![no_main]

#[no_mangle]
pub extern "C" fn run_tests() {
    images::xt::run(xtcore::Case::Recursion)
}
