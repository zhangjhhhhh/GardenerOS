use core::arch::asm;
use core::cell::UnsafeCell;

use crate::config::{
    APP_BASE_ADDRESS, APP_SIZE_LIMIT, KERNEL_STACK_SIZE, MAX_APP_NUM, USER_STACK_SIZE,
};
use crate::task::TaskContext;
use crate::trap::TrapContext;

#[repr(align(4096))]
struct Stack<const SIZE: usize>(UnsafeCell<[u8; SIZE]>);

// Each stack belongs to one task on a single hart, with no nested interrupts.
unsafe impl<const SIZE: usize> Sync for Stack<SIZE> {}

impl<const SIZE: usize> Stack<SIZE> {
    const fn new() -> Self {
        Self(UnsafeCell::new([0; SIZE]))
    }

    fn top(&self) -> *mut u8 {
        self.0.get().cast::<u8>().wrapping_add(SIZE)
    }
}

static KERNEL_STACKS: [Stack<KERNEL_STACK_SIZE>; MAX_APP_NUM] =
    [const { Stack::new() }; MAX_APP_NUM];
static USER_STACKS: [Stack<USER_STACK_SIZE>; MAX_APP_NUM] = [const { Stack::new() }; MAX_APP_NUM];

extern "C" {
    static _num_app: usize;
    static ekernel: u8;
}

fn app_base(app_id: usize) -> usize {
    APP_BASE_ADDRESS + app_id * APP_SIZE_LIMIT
}

pub fn num_apps() -> usize {
    let count = unsafe { core::ptr::addr_of!(_num_app).read_volatile() };
    assert!(
        (1..=MAX_APP_NUM).contains(&count),
        "Invalid application count"
    );
    count
}

pub fn load_apps() {
    let count = num_apps();
    let kernel_end = core::ptr::addr_of!(ekernel) as usize;
    assert!(
        kernel_end <= APP_BASE_ADDRESS,
        "Kernel overlaps application slots"
    );

    let bounds =
        unsafe { core::slice::from_raw_parts(core::ptr::addr_of!(_num_app).add(1), count + 1) };
    for (app_id, pair) in bounds.windows(2).enumerate() {
        let [start, end] = [pair[0], pair[1]];
        assert!(
            start < end && end <= kernel_end,
            "Invalid embedded application"
        );
        let size = end - start;
        assert!(size <= APP_SIZE_LIMIT, "Application exceeds its slot");

        let base = app_base(app_id);
        unsafe {
            core::ptr::write_bytes(base as *mut u8, 0, APP_SIZE_LIMIT);
            core::ptr::copy_nonoverlapping(start as *const u8, base as *mut u8, size);
        }
        println!(
            "[kernel] app_{} loaded at {:#x}, {} bytes",
            app_id, base, size
        );
    }
    // Synchronize instruction fetch with the copies before entering any app.
    unsafe { asm!("fence.i") };
}

pub fn init_app_context(app_id: usize) -> usize {
    let user_sp = USER_STACKS[app_id].top() as usize;
    let kernel_top = KERNEL_STACKS[app_id].top();
    unsafe {
        let trap = kernel_top.cast::<TrapContext>().sub(1);
        trap.write(TrapContext::app_init_context(app_base(app_id), user_sp));
        let task = trap.cast::<TaskContext>().sub(1);
        task.write(TaskContext::goto_restore());
        task as usize
    }
}
