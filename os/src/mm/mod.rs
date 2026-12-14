mod address;
mod frame_allocator;
mod heap_allocator;
mod memory_set;
mod page_table;

pub use frame_allocator::available as available_frames;
pub use memory_set::{kernel_token, map_kernel_stack, UserSpace};

pub fn init() {
    heap_allocator::init();
    heap_allocator::test();
    frame_allocator::init(memory_set::kernel_end());
    frame_allocator::test();
    memory_set::activate_kernel();
    memory_set::remap_test();
}
