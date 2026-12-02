    .altmacro
    .macro SAVE_S n
        sd s\n, (\n+1)*8(sp)
    .endm
    .macro LOAD_S n
        ld s\n, (\n+1)*8(sp)
    .endm

    .section .text
    .globl __switch
    .align 2
__switch:
    # a0: address of the outgoing saved sp, a1: address of the incoming saved sp
    addi sp, sp, -13*8
    sd ra, 0(sp)
    .set n, 0
    .rept 12
        SAVE_S %n
        .set n, n+1
    .endr
    sd sp, 0(a0)

    ld sp, 0(a1)
    ld ra, 0(sp)
    .set n, 0
    .rept 12
        LOAD_S %n
        .set n, n+1
    .endr
    addi sp, sp, 13*8
    ret
