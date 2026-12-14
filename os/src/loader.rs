use core::slice;

use crate::{
    mm::{self, UserSpace},
    task::TaskContext,
    trap::{self, TrapContext},
};

extern "C" {
    static _num_app: usize;
}

pub fn num_apps() -> usize {
    let count = unsafe { core::ptr::addr_of!(_num_app).read() };
    assert!(count > 0, "No user applications found");
    count
}

fn app_data(id: usize) -> &'static [u8] {
    assert!(id < num_apps());
    let bounds = unsafe { core::ptr::addr_of!(_num_app).add(1 + 2 * id) };
    let (start, end) = unsafe { (bounds.read(), bounds.add(1).read()) };
    assert!(end > start);
    unsafe { slice::from_raw_parts(start as *const u8, end - start) }
}

pub fn load_app(id: usize, kernel_sp: usize) -> (UserSpace, usize, usize) {
    let (space, user_sp, entry) = UserSpace::from_elf(app_data(id));
    let trap_pa = space.trap_ppn().address().0;
    let initial = TrapContext::app_init(
        entry,
        user_sp,
        mm::kernel_token(),
        kernel_sp,
        trap::trap_handler as *const () as usize,
    );
    let context = (kernel_sp as *mut TaskContext).wrapping_sub(1);
    unsafe {
        (trap_pa as *mut TrapContext).write(initial);
        context.write(TaskContext::goto_trap_return());
    }
    println!(
        "[kernel] app_{} entry = {:#x}, satp = {:#x}",
        id,
        entry,
        space.token()
    );
    (space, context as usize, entry)
}
