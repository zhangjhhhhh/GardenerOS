use alloc::vec::Vec;
use bitflags::bitflags;

use super::address::{PhysPageNum, VirtAddr, VirtPageNum};
use super::frame_allocator::{self, FrameTracker};

bitflags! {
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct PteFlags: usize {
        const V = 1 << 0;
        const R = 1 << 1;
        const W = 1 << 2;
        const X = 1 << 3;
        const U = 1 << 4;
        const A = 1 << 6;
        const D = 1 << 7;
    }
}

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct PageTableEntry(usize);

impl PageTableEntry {
    fn new(ppn: PhysPageNum, flags: PteFlags) -> Self {
        Self((ppn.0 << 10) | flags.bits())
    }

    fn slot(table: PhysPageNum, index: usize) -> *mut Self {
        unsafe { (table.address().0 as *mut Self).add(index) }
    }

    pub fn ppn(self) -> PhysPageNum {
        PhysPageNum((self.0 >> 10) & ((1usize << 44) - 1))
    }

    pub fn flags(self) -> PteFlags {
        PteFlags::from_bits_truncate(self.0 & 0xff)
    }

    fn is_leaf(self) -> bool {
        self.flags()
            .intersects(PteFlags::R | PteFlags::W | PteFlags::X)
    }
}

pub struct PageTable {
    root: PhysPageNum,
    frames: Vec<FrameTracker>,
}

impl PageTable {
    pub fn new() -> Self {
        let root = frame_allocator::alloc().expect("No frame for page-table root");
        Self {
            root: root.ppn,
            frames: alloc::vec![root],
        }
    }

    pub fn token(&self) -> usize {
        // satp.MODE=8 selects Sv39; all tasks use ASID 0 with a TLB flush.
        (8usize << 60) | self.root.0
    }

    pub fn map(&mut self, vpn: VirtPageNum, ppn: PhysPageNum, permissions: PteFlags) {
        let [l2, l1, l0] = vpn.indexes();
        let mut table = self.root;
        for index in [l2, l1] {
            let slot = PageTableEntry::slot(table, index);
            let mut entry = unsafe { slot.read() };
            if !entry.flags().contains(PteFlags::V) {
                let frame = frame_allocator::alloc().expect("No frame for page table");
                entry = PageTableEntry::new(frame.ppn, PteFlags::V);
                unsafe { slot.write(entry) };
                self.frames.push(frame);
            }
            assert!(!entry.is_leaf());
            table = entry.ppn();
        }
        let slot = PageTableEntry::slot(table, l0);
        assert!(
            !unsafe { slot.read() }.flags().contains(PteFlags::V),
            "Duplicate virtual page"
        );
        let ad = PteFlags::A
            | if permissions.contains(PteFlags::W) {
                PteFlags::D
            } else {
                PteFlags::empty()
            };
        unsafe { slot.write(PageTableEntry::new(ppn, permissions | PteFlags::V | ad)) };
    }

    pub fn translate(&self, va: VirtAddr) -> Option<PageTableEntry> {
        let [l2, l1, l0] = va.floor().indexes();
        let mut table = self.root;
        for index in [l2, l1] {
            let entry = unsafe { PageTableEntry::slot(table, index).read() };
            if !entry.flags().contains(PteFlags::V) || entry.is_leaf() {
                return None;
            }
            table = entry.ppn();
        }
        let entry = unsafe { PageTableEntry::slot(table, l0).read() };
        (entry.flags().contains(PteFlags::V) && entry.is_leaf()).then_some(entry)
    }
}
