#![no_std]
#![no_main]

mod power;

#[no_mangle]
fn main() -> i32 {
    power::run(7)
}
