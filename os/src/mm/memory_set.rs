use alloc::vec::Vec;
use core::arch::asm;
use lazy_static::lazy_static;
use xmas_elf::{program, ElfFile};

use super::address::{PhysAddr, PhysPageNum, VirtAddr};
use super::frame_allocator::{self, FrameTracker};
use super::page_table::{PageTable, PteFlags};
use crate::{
    config::{KERNEL_STACK_SIZE, MEMORY_END, PAGE_SIZE, TRAMPOLINE, TRAP_CONTEXT, USER_STACK_SIZE},
    sync::UPSafeCell,
};

const USER_LIMIT: usize = 1 << 38;

extern "C" {
    static stext: u8;
    static etext: u8;
    static srodata: u8;
    static erodata: u8;
    static sdata: u8;
    static edata: u8;
    static sbss_with_stack: u8;
    static ekernel: u8;
    static strampoline: u8;
}

pub fn kernel_end() -> usize {
    core::ptr::addr_of!(ekernel) as usize
}

fn map_trampoline(table: &mut PageTable) {
    let trampoline = PhysAddr(core::ptr::addr_of!(strampoline) as usize);
    table.map(
        VirtAddr(TRAMPOLINE).floor(),
        trampoline.floor(),
        PteFlags::R | PteFlags::X,
    );
}

fn new_kernel() -> PageTable {
    let mut table = PageTable::new();
    map_trampoline(&mut table);
    let sections = [
        (
            core::ptr::addr_of!(stext) as usize,
            core::ptr::addr_of!(etext) as usize,
            PteFlags::R | PteFlags::X,
        ),
        (
            core::ptr::addr_of!(srodata) as usize,
            core::ptr::addr_of!(erodata) as usize,
            PteFlags::R,
        ),
        (
            core::ptr::addr_of!(sdata) as usize,
            core::ptr::addr_of!(edata) as usize,
            PteFlags::R | PteFlags::W,
        ),
        (
            core::ptr::addr_of!(sbss_with_stack) as usize,
            MEMORY_END,
            PteFlags::R | PteFlags::W,
        ),
    ];
    for (start, end, permissions) in sections {
        assert_eq!(start % PAGE_SIZE, 0);
        assert_eq!(end % PAGE_SIZE, 0);
        for address in (start..end).step_by(PAGE_SIZE) {
            table.map(
                VirtAddr(address).floor(),
                PhysAddr(address).floor(),
                permissions,
            );
        }
    }
    table
}

struct KernelSpace {
    table: PageTable,
    stack_frames: Vec<FrameTracker>,
}

lazy_static! {
    static ref KERNEL_SPACE: UPSafeCell<KernelSpace> = UPSafeCell::new(KernelSpace {
        table: new_kernel(),
        stack_frames: Vec::new(),
    });
}

pub fn kernel_token() -> usize {
    KERNEL_SPACE.exclusive_access().table.token()
}

pub fn map_kernel_stack(id: usize) -> usize {
    let top = TRAMPOLINE - id * (KERNEL_STACK_SIZE + PAGE_SIZE);
    let bottom = top - KERNEL_STACK_SIZE;
    let mut space = KERNEL_SPACE.exclusive_access();
    for address in (bottom..top).step_by(PAGE_SIZE) {
        let frame = frame_allocator::alloc().expect("No frame for kernel stack");
        space.table.map(
            VirtAddr(address).floor(),
            frame.ppn,
            PteFlags::R | PteFlags::W,
        );
        space.stack_frames.push(frame);
    }
    assert!(space
        .table
        .translate(VirtAddr(bottom - PAGE_SIZE))
        .is_none());
    unsafe { asm!("sfence.vma") };
    top
}

pub fn activate_kernel() {
    unsafe { asm!("csrw satp, {token}", "sfence.vma", token = in(reg) kernel_token()) };
}

pub fn remap_test() {
    let mask = PteFlags::R | PteFlags::W | PteFlags::X | PteFlags::U;
    let examples = [
        (
            core::ptr::addr_of!(stext) as usize,
            PteFlags::R | PteFlags::X,
        ),
        (core::ptr::addr_of!(srodata) as usize, PteFlags::R),
        (
            core::ptr::addr_of!(sdata) as usize,
            PteFlags::R | PteFlags::W,
        ),
        (
            core::ptr::addr_of!(sbss_with_stack) as usize,
            PteFlags::R | PteFlags::W,
        ),
    ];
    for (address, flags) in examples {
        let entry = KERNEL_SPACE
            .exclusive_access()
            .table
            .translate(VirtAddr(address))
            .unwrap();
        assert_eq!(entry.ppn(), PhysAddr(address).floor());
        assert_eq!(entry.flags() & mask, flags);
    }
    println!("remap_test passed! (Sv39 kernel mapping)");
}

pub struct UserSpace {
    table: PageTable,
    frames: Vec<FrameTracker>,
}

impl UserSpace {
    pub fn from_elf(data: &[u8]) -> (Self, usize, usize) {
        let elf = ElfFile::new(data).expect("Invalid user ELF");
        let mut space = Self {
            table: PageTable::new(),
            frames: Vec::new(),
        };
        map_trampoline(&mut space.table);
        let mut image_end = 0;
        for segment in elf.program_iter() {
            if segment.get_type() != Ok(program::Type::Load) || segment.mem_size() == 0 {
                continue;
            }
            let start = segment.virtual_addr() as usize;
            let end = start
                .checked_add(segment.mem_size() as usize)
                .expect("Segment overflow");
            assert!(end <= USER_LIMIT && segment.file_size() <= segment.mem_size());
            let permissions = segment.flags();
            let mut flags = PteFlags::U;
            if permissions.is_read() {
                flags |= PteFlags::R;
            }
            if permissions.is_write() {
                flags |= PteFlags::R | PteFlags::W;
            }
            if permissions.is_execute() {
                flags |= PteFlags::X;
            }
            assert!(flags.intersects(PteFlags::R | PteFlags::X));
            space.map_framed(start, end, flags);
            let offset = segment.offset() as usize;
            let file_end = offset
                .checked_add(segment.file_size() as usize)
                .expect("ELF offset overflow");
            let bytes = &data[offset..file_end];
            for (physical, offset, length) in space.mapped_chunks(start, bytes.len()).unwrap() {
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        bytes.as_ptr().add(offset),
                        physical as *mut u8,
                        length,
                    )
                };
            }
            image_end = image_end.max(end);
        }
        let guard = image_end.next_multiple_of(PAGE_SIZE);
        let stack_bottom = guard.checked_add(PAGE_SIZE).expect("Stack overflow");
        let stack_top = stack_bottom
            .checked_add(USER_STACK_SIZE)
            .expect("Stack overflow");
        assert!(stack_top <= USER_LIMIT);
        space.map_framed(
            stack_bottom,
            stack_top,
            PteFlags::R | PteFlags::W | PteFlags::U,
        );
        space.map_framed(TRAP_CONTEXT, TRAMPOLINE, PteFlags::R | PteFlags::W);

        let entry = elf.header.pt2.entry_point() as usize;
        assert!(entry < USER_LIMIT);
        assert!(space
            .table
            .translate(VirtAddr(entry))
            .unwrap()
            .flags()
            .contains(PteFlags::U | PteFlags::X));
        assert!(space.table.translate(VirtAddr(guard)).is_none());
        (space, stack_top, entry)
    }

    fn map_framed(&mut self, start: usize, end: usize, flags: PteFlags) {
        let first = start / PAGE_SIZE;
        let end = end.div_ceil(PAGE_SIZE);
        for number in first..end {
            let frame = frame_allocator::alloc().expect("No frames for address space");
            self.table
                .map(VirtAddr(number * PAGE_SIZE).floor(), frame.ppn, flags);
            self.frames.push(frame);
        }
    }

    fn mapped_chunks(
        &self,
        address: usize,
        length: usize,
    ) -> Option<impl Iterator<Item = (usize, usize, usize)> + '_> {
        let end = address.checked_add(length)?;
        if end > USER_LIMIT {
            return None;
        }
        let mut cursor = address;
        let chunks = core::iter::from_fn(move || {
            if cursor >= end {
                return None;
            }
            let va = VirtAddr(cursor);
            let count = (PAGE_SIZE - va.offset()).min(end - cursor);
            let offset = cursor - address;
            cursor += count;
            Some((va, offset, count))
        });
        Some(chunks.map(|(va, offset, count)| {
            let entry = self
                .table
                .translate(va)
                .expect("Page must be mapped by caller");
            (entry.ppn().address().0 + va.offset(), offset, count)
        }))
    }

    pub fn read_buffer(
        &self,
        address: usize,
        length: usize,
    ) -> Option<impl Iterator<Item = &[u8]> + '_> {
        let end = address.checked_add(length)?;
        if end > USER_LIMIT {
            return None;
        }
        if length != 0 {
            for page in address / PAGE_SIZE..end.div_ceil(PAGE_SIZE) {
                let entry = self.table.translate(VirtAddr(page * PAGE_SIZE))?;
                if !entry.flags().contains(PteFlags::U | PteFlags::R) {
                    return None;
                }
            }
        }
        Some(
            self.mapped_chunks(address, length)?
                .map(|(physical, _, count)| {
                    // These frames are owned by this address space. The user task is suspended in the syscall.
                    unsafe { core::slice::from_raw_parts(physical as *const u8, count) }
                }),
        )
    }

    pub fn token(&self) -> usize {
        self.table.token()
    }

    pub fn trap_ppn(&self) -> PhysPageNum {
        self.table.translate(VirtAddr(TRAP_CONTEXT)).unwrap().ppn()
    }

    pub fn entry_ppn(&self, entry: usize) -> PhysPageNum {
        self.table.translate(VirtAddr(entry)).unwrap().ppn()
    }
}
