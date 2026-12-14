use core::arch::asm;

#[repr(C)]
pub struct TrapContext {
    pub x: [usize; 32],
    pub sstatus: usize,
    pub sepc: usize,
    pub kernel_satp: usize,
    pub kernel_sp: usize,
    pub trap_handler: usize,
}

impl TrapContext {
    pub fn app_init(
        entry: usize,
        user_sp: usize,
        kernel_satp: usize,
        kernel_sp: usize,
        trap_handler: usize,
    ) -> Self {
        let mut sstatus: usize;
        unsafe { asm!("csrr {}, sstatus", out(reg) sstatus) };
        // Clear SPP and SIE: sret enters U-mode and the kernel runs without nested interrupts.
        sstatus &= !((1 << 8) | (1 << 1));
        let mut x = [0; 32];
        x[2] = user_sp;
        Self {
            x,
            sstatus,
            sepc: entry,
            kernel_satp,
            kernel_sp,
            trap_handler,
        }
    }
}
