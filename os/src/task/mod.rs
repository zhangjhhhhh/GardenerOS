mod context;

use alloc::vec::Vec;
use core::{
    arch::global_asm,
    cell::{Cell, RefCell},
};
use lazy_static::lazy_static;

use crate::{
    loader,
    mm::{self, UserSpace},
    trap::TrapContext,
};

pub use context::TaskContext;
global_asm!(include_str!("switch.S"));

extern "C" {
    fn __switch(current_sp: *mut usize, next_sp: *const usize);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskStatus {
    Ready,
    Running,
    Exited,
}

struct TaskControlBlock {
    saved_sp: Cell<usize>,
    status: Cell<TaskStatus>,
    space: RefCell<Option<UserSpace>>,
}

struct TaskManager {
    tasks: Vec<TaskControlBlock>,
    current: Cell<usize>,
    free_frames_before_apps: usize,
}

// Task state is accessed on one hart with interrupts disabled in kernel mode.
unsafe impl Sync for TaskManager {}

lazy_static! {
    static ref TASK_MANAGER: TaskManager = {
        let stacks: Vec<_> = (0..loader::num_apps()).map(mm::map_kernel_stack).collect();
        let free_frames_before_apps = mm::available_frames();
        let mut entry_frames = Vec::new();
        let tasks = stacks
            .into_iter()
            .enumerate()
            .map(|(id, stack_top)| {
                let (space, saved_sp, entry) = loader::load_app(id, stack_top);
                let frame = space.entry_ppn(entry);
                assert!(!entry_frames.contains(&frame), "Apps share an entry frame");
                entry_frames.push(frame);
                TaskControlBlock {
                    saved_sp: Cell::new(saved_sp),
                    status: Cell::new(TaskStatus::Ready),
                    space: RefCell::new(Some(space)),
                }
            })
            .collect();
        println!("address_space_test passed! (distinct user entry frames)");
        TaskManager {
            tasks,
            current: Cell::new(0),
            free_frames_before_apps,
        }
    };
}

impl TaskManager {
    fn current_task(&self) -> &TaskControlBlock {
        &self.tasks[self.current.get()]
    }

    fn run_first(&self) -> ! {
        let first = &self.tasks[0];
        first.status.set(TaskStatus::Running);
        let mut boot_sp = 0;
        unsafe { __switch(&mut boot_sp, first.saved_sp.as_ptr()) };
        unreachable!("The boot task is never scheduled again");
    }

    fn schedule(&self, status: TaskStatus) {
        let current = self.current.get();
        self.tasks[current].status.set(status);
        let count = self.tasks.len();
        let next = (1..=count)
            .map(|offset| (current + offset) % count)
            .find(|&id| self.tasks[id].status.get() == TaskStatus::Ready)
            .unwrap_or_else(|| {
                assert_eq!(mm::available_frames(), self.free_frames_before_apps);
                println!("frame_reclaim_test passed! (all user address spaces reclaimed)");
                panic!("All applications completed!");
            });
        self.tasks[next].status.set(TaskStatus::Running);
        self.current.set(next);

        if next != current {
            unsafe {
                __switch(
                    self.tasks[current].saved_sp.as_ptr(),
                    self.tasks[next].saved_sp.as_ptr(),
                );
            }
        }
    }
}

pub fn init() {
    lazy_static::initialize(&TASK_MANAGER);
}

pub fn with_current_space<T>(f: impl FnOnce(&UserSpace) -> T) -> T {
    let space = TASK_MANAGER.current_task().space.borrow();
    f(space
        .as_ref()
        .expect("The current task must own an address space"))
}

pub fn current_trap_cx() -> *mut TrapContext {
    with_current_space(|space| space.trap_ppn().address().0 as *mut TrapContext)
}

pub fn run_first_task() -> ! {
    TASK_MANAGER.run_first()
}

pub fn suspend_current_and_run_next() {
    TASK_MANAGER.schedule(TaskStatus::Ready);
}

pub fn exit_current_and_run_next() -> ! {
    // The trampoline has already installed the kernel page table and switched to the kernel stack.
    drop(TASK_MANAGER.current_task().space.borrow_mut().take());
    TASK_MANAGER.schedule(TaskStatus::Exited);
    unreachable!("An exited task was resumed");
}
