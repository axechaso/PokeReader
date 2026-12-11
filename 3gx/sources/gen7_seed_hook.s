.syntax unified
.arm
.section .text.pokereader_gen7_seed_hook_entry, "ax", %progbits
.balign 4
.global pokereader_gen7_seed_hook_entry
.type pokereader_gen7_seed_hook_entry, %function
pokereader_gen7_seed_hook_entry:
    @ Preserve r0 (the saved register frame) and align SP for the Rust callback.
    push {r4, lr}
    mov r4, sp
    bic sp, sp, #7
    bl pokereader_gen7_seed_dispatch
    mov sp, r4
    pop {r4, pc}
.size pokereader_gen7_seed_hook_entry, . - pokereader_gen7_seed_hook_entry
