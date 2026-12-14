use alloc::{boxed::Box, vec::Vec};
use buddy_system_allocator::LockedHeap;
use core::alloc::Layout;

use crate::config::KERNEL_HEAP_SIZE;

#[global_allocator]
static HEAP_ALLOCATOR: LockedHeap = LockedHeap::empty();

#[repr(align(4096))]
struct HeapSpace([u8; KERNEL_HEAP_SIZE]);

static mut HEAP_SPACE: HeapSpace = HeapSpace([0; KERNEL_HEAP_SIZE]);

pub fn init() {
    let start = unsafe { core::ptr::addr_of_mut!(HEAP_SPACE.0) } as usize;
    unsafe { HEAP_ALLOCATOR.lock().init(start, KERNEL_HEAP_SIZE) };
}

#[alloc_error_handler]
fn handle_alloc_error(layout: Layout) -> ! {
    panic!("Heap allocation failed: {:?}", layout);
}

pub fn test() {
    let start = core::ptr::addr_of!(HEAP_SPACE) as usize;
    let range = start..start + KERNEL_HEAP_SIZE;
    let boxed = Box::new(5usize);
    assert_eq!(*boxed, 5);
    assert!(range.contains(&(boxed.as_ref() as *const usize as usize)));
    drop(boxed);

    let mut values = Vec::new();
    for i in 0..500 {
        values.push(i);
    }
    assert!(values.iter().copied().eq(0..500));
    assert!(range.contains(&(values.as_ptr() as usize)));
    println!("heap_test passed!");
}
