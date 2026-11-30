#![no_std]
#![no_main]

#[macro_use]
extern crate user_lib;

const N: usize = 10;

#[no_mangle]
fn main() -> i32 {
    println!("[myapp] Hello from my own application!");

    let mut a: u64 = 0;
    let mut b: u64 = 1;
    print!("[myapp] fibonacci:");
    for _ in 0..N {
        print!(" {}", a);
        let t = a + b;
        a = b;
        b = t;
    }
    println!("");

    let mut sum: u64 = 0;
    for i in 1..=100u64 {
        sum += i;
    }
    println!("[myapp] 1 + 2 + ... + 100 = {}", sum);
    println!("[myapp] Test myapp OK!");
    0
}
