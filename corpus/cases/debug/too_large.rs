// A program that does not fit a memory fails to link, and the message names the memory of support/xdata.ld.
// REJECT: --cfg code => will not fit in region 'CODE': overflowed by
// REJECT(xdata): --cfg xdata => will not fit in region 'XRAM': overflowed by
// REJECT(idata): --cfg xdata => an object in internal RAM can have 128
// REJECT: --cfg internal => will not fit in region 'DATA_RAM': overflowed by
#![no_std]
#![no_main]
use io::*;

#[cfg(code)]
static BIG: [u8; 0x7000] = [1; 0x7000];
#[cfg(code)]
static MORE: [u8; 0x7000] = [2; 0x7000];
#[cfg(code)]
#[unsafe(link_section = ".rodata.last")]
static LAST: [u8; 0x7000] = [3; 0x7000];
#[cfg(xdata)]
static mut BIG: [u8; 0x7b00] = [0; 0x7b00];
#[cfg(internal)]
#[unsafe(link_section = ".mcs51.data2.bss")]
static mut BIG: [u8; 128] = [0; 128];
#[cfg(internal)]
#[unsafe(link_section = ".mcs51.data2.bss")]
static mut MORE: [u8; 120] = [0; 120];

#[unsafe(no_mangle)]
pub extern "C" fn run_tests() {
    let i = in16(0) as usize;
    #[cfg(code)]
    put(BIG[i % 0x7000] + MORE[i % 0x7000] + LAST[i % 0x7000]);
    #[cfg(not(code))]
    unsafe { put((&raw const BIG).cast::<u8>().add(i & 0x7f).read_volatile()) }
    #[cfg(internal)]
    unsafe { put((&raw const MORE).cast::<u8>().add(i & 0x3f).read_volatile()) }
}
