use alloc::vec::Vec;

use super::address::{PhysAddr, PhysPageNum};
use crate::{
    config::{MEMORY_END, PAGE_SIZE},
    sync::UPSafeCell,
};

struct FrameAllocator {
    first: usize,
    next: usize,
    end: usize,
    recycled: Vec<PhysPageNum>,
}

static ALLOCATOR: UPSafeCell<FrameAllocator> = UPSafeCell::new(FrameAllocator {
    first: 0,
    next: 0,
    end: 0,
    recycled: Vec::new(),
});

pub struct FrameTracker {
    pub ppn: PhysPageNum,
}

impl Drop for FrameTracker {
    fn drop(&mut self) {
        let mut allocator = ALLOCATOR.exclusive_access();
        assert!((allocator.first..allocator.next).contains(&self.ppn.0));
        assert!(!allocator.recycled.contains(&self.ppn));
        allocator.recycled.push(self.ppn);
    }
}

pub fn init(kernel_end: usize) {
    let start = PhysAddr(kernel_end).ceil().0;
    let end = PhysAddr(MEMORY_END).floor().0;
    assert!(start < end, "No memory left for physical frames");
    let mut allocator = ALLOCATOR.exclusive_access();
    allocator.first = start;
    allocator.next = start;
    allocator.end = end;
}

pub fn alloc() -> Option<FrameTracker> {
    let ppn = {
        let mut allocator = ALLOCATOR.exclusive_access();
        if let Some(ppn) = allocator.recycled.pop() {
            ppn
        } else if allocator.next < allocator.end {
            let ppn = PhysPageNum(allocator.next);
            allocator.next += 1;
            ppn
        } else {
            return None;
        }
    };
    unsafe { (ppn.address().0 as *mut u8).write_bytes(0, PAGE_SIZE) };
    Some(FrameTracker { ppn })
}

pub fn available() -> usize {
    let allocator = ALLOCATOR.exclusive_access();
    allocator.end - allocator.next + allocator.recycled.len()
}

pub fn test() {
    let free = available();
    let a = alloc().unwrap();
    let b = alloc().unwrap();
    assert_ne!(a.ppn, b.ppn);
    let address = a.ppn.address().0 as *mut u8;
    unsafe { address.write_volatile(123) };
    let ppn = a.ppn;
    drop(a);
    let c = alloc().unwrap();
    assert_eq!(c.ppn, ppn);
    assert_eq!(unsafe { address.read_volatile() }, 0);
    drop(b);
    drop(c);
    assert_eq!(available(), free);
    println!("frame_allocator_test passed!");
}
