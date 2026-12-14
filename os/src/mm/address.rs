use crate::config::PAGE_SIZE;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct PhysAddr(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct VirtAddr(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct PhysPageNum(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct VirtPageNum(pub usize);

impl PhysAddr {
    pub fn floor(self) -> PhysPageNum {
        PhysPageNum(self.0 / PAGE_SIZE)
    }

    pub fn ceil(self) -> PhysPageNum {
        PhysPageNum(self.0.div_ceil(PAGE_SIZE))
    }
}

impl PhysPageNum {
    pub fn address(self) -> PhysAddr {
        PhysAddr(self.0 * PAGE_SIZE)
    }
}

impl VirtAddr {
    pub fn floor(self) -> VirtPageNum {
        VirtPageNum(self.0 / PAGE_SIZE)
    }

    pub fn offset(self) -> usize {
        self.0 % PAGE_SIZE
    }
}

impl VirtPageNum {
    pub fn indexes(self) -> [usize; 3] {
        [
            (self.0 >> 18) & 0x1ff,
            (self.0 >> 9) & 0x1ff,
            self.0 & 0x1ff,
        ]
    }
}
