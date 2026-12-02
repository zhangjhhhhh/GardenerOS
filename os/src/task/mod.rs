mod context;

use core::arch::global_asm;
use core::cell::Cell;

use lazy_static::lazy_static;

use crate::config::MAX_APP_NUM;
use crate::loader;

pub use context::TaskContext;

global_asm!(include_str!("switch.S"));

extern "C" {
    fn __switch(current_sp: *mut usize, next_sp: *const usize);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskStatus {
    UnInit,
    Ready,
    Running,
    Exited,
}

struct TaskControlBlock {
    saved_sp: Cell<usize>,
    status: Cell<TaskStatus>,
}

struct TaskManager {
    tasks: [TaskControlBlock; MAX_APP_NUM],
    count: usize,
    current: Cell<usize>,
}

// The scheduler runs on a single hart without nested kernel traps.
unsafe impl Sync for TaskManager {}

lazy_static! {
    static ref TASK_MANAGER: TaskManager = {
        let count = loader::num_apps();
        let tasks = core::array::from_fn(|app_id| {
            let (saved_sp, status) = if app_id < count {
                (loader::init_app_context(app_id), TaskStatus::Ready)
            } else {
                (0, TaskStatus::UnInit)
            };
            TaskControlBlock {
                saved_sp: Cell::new(saved_sp),
                status: Cell::new(status),
            }
        });
        TaskManager {
            tasks,
            count,
            current: Cell::new(0),
        }
    };
}

impl TaskManager {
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

        let next = (1..=self.count)
            .map(|offset| (current + offset) % self.count)
            .find(|&id| self.tasks[id].status.get() == TaskStatus::Ready)
            .expect("All applications completed!");
        self.tasks[next].status.set(TaskStatus::Running);
        self.current.set(next);

        // If this task is the only runnable one, its kernel stack is already active.
        if next != current {
            unsafe {
                __switch(
                    self.tasks[current].saved_sp.as_ptr(),
                    self.tasks[next].saved_sp.as_ptr(),
                )
            };
        }
    }
}

pub fn run_first_task() -> ! {
    TASK_MANAGER.run_first()
}

pub fn suspend_current_and_run_next() {
    TASK_MANAGER.schedule(TaskStatus::Ready);
}

pub fn exit_current_and_run_next() -> ! {
    TASK_MANAGER.schedule(TaskStatus::Exited);
    unreachable!("An exited application was resumed");
}
