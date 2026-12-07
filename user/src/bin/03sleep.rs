#![no_std]
#![no_main]

use user_lib::{get_time, println, yield_};

#[no_mangle]
fn main() -> i32 {
    const WAIT_MS: isize = 3_000;
    let start = get_time();
    let mut elapsed = 0;
    while elapsed < WAIT_MS {
        yield_();
        elapsed = get_time() - start;
    }
    println!("Test sleep OK! elapsed = {} ms", elapsed);
    0
}
