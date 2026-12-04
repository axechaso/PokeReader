.syntax unified
.arm
.section .text.pokereader_y_seed_hook_entry, "ax", %progbits
.balign 4
.global pokereader_y_seed_hook_entry
.type pokereader_y_seed_hook_entry, %function
pokereader_y_seed_hook_entry:
    @ r0 points to the game's 15 saved registers. Keep that layout intact
    @ while giving the Rust callback the eight-byte-aligned stack it expects.
    push {r4, lr}
    mov r4, sp
    bic sp, sp, #7
    bl pokereader_y_seed_dispatch
    mov sp, r4
    pop {r4, pc}
.size pokereader_y_seed_hook_entry, . - pokereader_y_seed_hook_entry
