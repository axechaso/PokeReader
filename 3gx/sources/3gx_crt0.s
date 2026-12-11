@---------------------------------------------------------------------------------
@ 3DS processor selection
@---------------------------------------------------------------------------------
    .cpu mpcore
@---------------------------------------------------------------------------------

@---------------------------------------------------------------------------------
    .section ".crt0"
    .global _start, __service_ptr
@---------------------------------------------------------------------------------
    .align 4
    .arm
@---------------------------------------------------------------------------------
_start:
@---------------------------------------------------------------------------------
    b startup
__service_ptr:
    .word 0 @ Pointer to service handle override list -- necessary to use some of ctrulib functions
startup:
    @ The loader can enter with SP = 4 mod 8. Give C and Rust an AAPCS32
    @ stack while retaining the loader's exact frame and return address.
    push    {r4, lr}
    mov     r4, sp
    bic     sp, sp, #7

    @ Clear the BSS section
    ldr     r0, =__bss_start__
    ldr     r1, =__bss_end__
    sub     r1, r1, r0
    bl      ClearMem

    @ Jump to plugin init code
    ldr     r0, [r4, #8]    @ original [sp], before push and alignment
    bl      main

    @ Jump back to plugin loader hook
    mov     sp, r4
    pop     {r4, pc}

@---------------------------------------------------------------------------------
@ Clear memory to 0x00 if length != 0
@  r0 = Start Address
@  r1 = Length
@---------------------------------------------------------------------------------
ClearMem:
@---------------------------------------------------------------------------------
    mov     r2, #3     @ Round down to nearest word boundary
    add     r1, r1, r2 @ Shouldnt be needed
    bics    r1, r1, r2 @ Clear 2 LSB (and set Z)
    bxeq    lr         @ Quit if copy size is 0

    mov     r2, #0
ClrLoop:
    stmia   r0!, {r2}
    subs    r1, r1, #4
    bne     ClrLoop

    bx      lr
