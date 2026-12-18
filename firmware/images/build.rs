use t51_image::Image;
use xtcore::Case;

fn main() {
    Image::bin("hook", "harness/hook.c").declare();
    // The harness calls the hook from register bank 1, so DATA starts above the banks.
    Image::bin("hook_shim", "harness/hook_shim.c").hook("rs_hook").data_loc(0x30).declare();
    for case in Case::ALL {
        Image::bin(case.bin(), "harness/xt.c").declare();
    }
}
