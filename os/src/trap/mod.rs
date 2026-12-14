mod context;

use core::arch::{asm, global_asm};
use riscv::register::{
    mtvec::TrapMode,
    scause::{self, Exception, Interrupt, Trap},
    sie, stval, stvec,
};

use crate::{
    config::{TRAMPOLINE, TRAP_CONTEXT},
    syscall::syscall,
    task::{
        current_trap_cx, exit_current_and_run_next, suspend_current_and_run_next,
        with_current_space,
    },
    timer::set_next_trigger,
};

pub use context::TrapContext;
global_asm!(include_str!("trap.S"));

extern "C" {
    fn __restore();
    static strampoline: u8;
}

pub fn init() {
    unsafe { stvec::write(trap_from_kernel as *const () as usize, TrapMode::Direct) };
}

pub fn enable_timer_interrupt() {
    unsafe { sie::set_stimer() };
}

extern "C" fn trap_from_kernel() -> ! {
    panic!(
        "Trap in kernel: {:?}, stval={:#x}",
        scause::read().cause(),
        stval::read()
    );
}

pub extern "C" fn trap_handler() -> ! {
    init();
    let cause = scause::read().cause();
    match cause {
        Trap::Exception(Exception::UserEnvCall) => {
            let cx = unsafe { &mut *current_trap_cx() };
            cx.sepc += 4;
            let id = cx.x[17];
            let args = [cx.x[10], cx.x[11], cx.x[12]];
            // The syscall may yield, so obtain the resumed task's context again for its result.
            let result = syscall(id, args);
            unsafe { (*current_trap_cx()).x[10] = result as usize };
        }
        Trap::Exception(
            Exception::IllegalInstruction
            | Exception::InstructionFault
            | Exception::InstructionPageFault
            | Exception::LoadFault
            | Exception::LoadPageFault
            | Exception::StoreFault
            | Exception::StorePageFault,
        ) => {
            let pc = unsafe { (*current_trap_cx()).sepc };
            println!(
                "[kernel] {:?}: stval={:#x}, sepc={:#x}. Terminating application.",
                cause,
                stval::read(),
                pc
            );
            exit_current_and_run_next();
        }
        Trap::Interrupt(Interrupt::SupervisorTimer) => {
            set_next_trigger();
            suspend_current_and_run_next();
        }
        _ => panic!(
            "Unsupported user trap {:?}, stval={:#x}",
            cause,
            stval::read()
        ),
    }
    trap_return()
}

pub extern "C" fn trap_return() -> ! {
    let restore =
        TRAMPOLINE + (__restore as *const () as usize - core::ptr::addr_of!(strampoline) as usize);
    let token = with_current_space(|space| space.token());
    unsafe {
        stvec::write(TRAMPOLINE, TrapMode::Direct);
        asm!(
            "fence.i",
            "jr {restore}",
            restore = in(reg) restore,
            in("a0") TRAP_CONTEXT,
            in("a1") token,
            options(noreturn)
        )
    }
}
