mod context;

use core::arch::global_asm;

use riscv::register::{
    mtvec::TrapMode,
    scause::{self, Exception, Interrupt, Trap},
    sie, stval, stvec,
};

use crate::syscall::syscall;
use crate::task::{exit_current_and_run_next, suspend_current_and_run_next};
use crate::timer::set_next_trigger;

pub use context::TrapContext;

global_asm!(include_str!("trap.S"));

pub fn init() {
    extern "C" {
        fn __alltraps();
    }
    unsafe {
        stvec::write(__alltraps as *const () as usize, TrapMode::Direct);
    }
}

#[no_mangle]
pub extern "C" fn trap_handler(cx: &mut TrapContext) {
    let cause = scause::read().cause();
    match cause {
        Trap::Exception(Exception::UserEnvCall) => {
            cx.sepc += 4;
            cx.x[10] = syscall(cx.x[17], [cx.x[10], cx.x[11], cx.x[12]]) as usize;
        }
        Trap::Exception(
            Exception::IllegalInstruction | Exception::StoreFault | Exception::StorePageFault,
        ) => {
            println!(
                "[kernel] {:?}: stval={:#x}, sepc={:#x}. Terminating application.",
                cause,
                stval::read(),
                cx.sepc
            );
            exit_current_and_run_next();
        }
        Trap::Interrupt(Interrupt::SupervisorTimer) => {
            set_next_trigger();
            suspend_current_and_run_next();
        }
        _ => panic!(
            "Unsupported trap {:?}, stval={:#x}, sepc={:#x}",
            cause,
            stval::read(),
            cx.sepc
        ),
    }
}

pub fn enable_timer_interrupt() {
    // Keep SIE clear in the kernel. Timer interrupts can preempt U-mode tasks.
    unsafe { sie::set_stimer() };
}
