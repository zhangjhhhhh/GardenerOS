#![no_std]
#![no_main]

use user_lib::{println, write, yield_};

const PAGE_SIZE: usize = 4096;
const MESSAGE: &[u8] = b"cross-page write OK!\n";

#[repr(align(4096))]
struct TwoPages([u8; PAGE_SIZE * 2]);

static mut PAGES: TwoPages = TwoPages([0; PAGE_SIZE * 2]);

#[no_mangle]
fn main() -> i32 {
    let first = unsafe { core::ptr::addr_of_mut!(PAGES.0) }.cast::<u8>();
    let start = unsafe { first.add(PAGE_SIZE - 6) };
    let check = unsafe { core::slice::from_raw_parts(start, MESSAGE.len()) };
    assert!(check.iter().all(|&byte| byte == 0));
    println!("user BSS zero-fill OK!");

    unsafe { core::ptr::copy_nonoverlapping(MESSAGE.as_ptr(), start, MESSAGE.len()) };
    yield_();
    let buffer = unsafe { core::slice::from_raw_parts(start, MESSAGE.len()) };
    assert_eq!(buffer, MESSAGE);
    assert_eq!(write(1, buffer), MESSAGE.len() as isize);
    println!("Test memory OK!");
    0
}
