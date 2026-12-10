use crate::{pnp, utils};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const Y_TITLE_ID: u64 = 0x0004000000055e00;
const Y_BEFORE_UPDATE: u32 = 0x106714;
const Y_BOOT_SEED_CALL: u32 = 0x1083d4;
const Y_SAVE_SEED_CALL: u32 = 0x1d4084;
const Y_SEED_TIME_CALL: u32 = 0x10da38;
const Y_OS_TIME_CALL: u32 = 0x146f84;
// First unconditional call after each seed function has returned from MT init.
const Y_AFTER_BOOT_SEED: u32 = 0x1083e8;
const Y_AFTER_SAVE_SEED: u32 = 0x1d4090;
const Y_TINYMT_CALL: u32 = 0x11e880;
const Y_TINYMT_INIT: usize = 0x125554;
#[cfg(target_os = "horizon")]
extern "C" {
    fn enable_y_logic_pause();
    fn y_before_update(frame: u32) -> bool;
}

const Y_HOOK_SIGNATURE: &[(u32, u32)] = &[
    (0x106710, 0xe59a0020), // main loop head
    (Y_BEFORE_UPDATE, 0xeb002e7b), // bl 0x112108, before input
    (0x106754, 0xe59a0010),
    (0x10675c, 0xeb004e08), // unconditional MT draw, even if rendering is skipped
    (0x1068f0, 0xeaffff86), // back to the loop head
    (Y_BOOT_SEED_CALL, 0xeb001594),
    (Y_SAVE_SEED_CALL, 0xebfce668),
    (0x10da2c, 0xe92d4ff1), // push {r0,r4-r11,lr}
    (0x10da30, 0xe24dd010), // sub sp,sp,#16
    (Y_SEED_TIME_CALL, 0xeb00e54e),
    (0x146f78, 0xe92d4030), // push {r4,r5,lr}
    (0x146f7c, 0xe24dd014), // sub sp,sp,#20
    (Y_OS_TIME_CALL, 0xebff4a83),
    (0x10db0c, 0xea005e79), // tail call MT init
    (0x1254f8, 0xe1a00000), // MT init nop used by upstream seed tracking
    (Y_AFTER_BOOT_SEED, 0xeb006a1c),
    (Y_AFTER_SAVE_SEED, 0xeb081119),
    (Y_TINYMT_CALL, 0xeb001b33),
];

static Y_SEED_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
// Odd while a seed call is in flight. Even values identify completed MT tables.
static Y_MT_GENERATION: AtomicU32 = AtomicU32::new(0);
static Y_TINYMT_GENERATION: AtomicU32 = AtomicU32::new(0);

static TINYMT_SEED: AtomicU32 = AtomicU32::new(0);

pub fn tinymt_seed() -> u32 {
    TINYMT_SEED.load(Ordering::Relaxed)
}

fn init_tinymt_hook(regs: &[u32], _stack_pointer: *mut u32) {
    if regs[0] == 0x8c52808 || regs[0] == 0x8c59e04 {
        TINYMT_SEED.store(regs[1], Ordering::Relaxed);
    }
}

pub fn init_xy() {
    let use_y_seed_hook = pnp::title_id() == Y_TITLE_ID
        && Y_HOOK_SIGNATURE
            .iter()
            .all(|&(address, word)| pnp::is_memory_mapped(address) && pnp::read::<u32>(address) == word);

    utils::hook_gen6_mt_seed(0x1254f8);
    if use_y_seed_hook {
        utils::hook_game_branch_seed_regs! {
            game_name = xy,
            normal = y_tinymt_init_target = Y_TINYMT_CALL,
            before_update = before_update_hook = Y_BEFORE_UPDATE,
            after_seed_one = after_initial_seed_hook = Y_AFTER_BOOT_SEED,
            after_seed_two = after_save_seed_hook = Y_AFTER_SAVE_SEED,
            skip = os_time_hook = Y_OS_TIME_CALL,
        }
        Y_SEED_HOOK_INSTALLED.store(true, Ordering::Release);
        #[cfg(target_os = "horizon")]
        unsafe {
            enable_y_logic_pause();
        }
    } else {
        utils::hook_game_branch! {
            game_name = xy,
            init_tinymt_hook = 0x11e880,
        }
    }
}

fn before_update_hook() {
    // Do not hold the clock/trace lock while a user waits for input.
    #[cfg(target_os = "horizon")]
    let confirm = unsafe { y_before_update(crate::time_lock::y_seed_frame()) };
    #[cfg(not(target_os = "horizon"))]
    let confirm = false;
    crate::time_lock::advance_y_seed_frame(confirm);
}

pub fn y_seed_hook_installed() -> bool {
    Y_SEED_HOOK_INSTALLED.load(Ordering::Acquire)
}

pub fn y_mt_generation() -> u32 {
    Y_MT_GENERATION.load(Ordering::Acquire)
}

pub fn y_tinymt_generation() -> u32 {
    Y_TINYMT_GENERATION.load(Ordering::Acquire)
}

fn y_tinymt_init_target(regs: &[u32], original: u32) -> u32 {
    if regs[0] == 0x08c52808 {
        init_y_tinymt as u32
    } else {
        original
    }
}

unsafe extern "C" fn init_y_tinymt(table: u32, seed: u32) {
    // Still call the original game initializer, then publish the complete table.
    Y_TINYMT_GENERATION.fetch_or(1, Ordering::AcqRel);
    TINYMT_SEED.store(seed, Ordering::Relaxed);
    let init: unsafe extern "C" fn(u32, u32) = core::mem::transmute(Y_TINYMT_INIT);
    init(table, seed);
    Y_TINYMT_GENERATION.fetch_add(1, Ordering::Release);
}

fn complete_mt_init() {
    if y_mt_generation() & 1 != 0 {
        Y_MT_GENERATION.fetch_add(1, Ordering::Release);
    }
}

fn after_initial_seed_hook(_regs: &[u32], _stack_pointer: *mut u32) {
    complete_mt_init();
}

fn after_save_seed_hook(_regs: &[u32], _stack_pointer: *mut u32) {
    complete_mt_init();
}

unsafe fn is_boot_seed_call(stack_pointer: *const u32) -> Option<bool> {
    // At 0x146F84 the game stacks 32 bytes in 0x146F78. Its caller's LR is
    // at SP+28. Only the verified seed function stacks the next 56 bytes.
    if stack_pointer.add(7).read() != Y_SEED_TIME_CALL + 4 {
        return None;
    }
    match stack_pointer.add(21).read() {
        caller if caller == Y_BOOT_SEED_CALL + 4 => Some(true),
        caller if caller == Y_SAVE_SEED_CALL + 4 => Some(false),
        _ => None,
    }
}

fn os_time_hook(regs: &mut [u32], stack_pointer: *mut u32) -> bool {
    let Some(is_boot) = (unsafe { is_boot_seed_call(stack_pointer) }) else {
        return false;
    };
    Y_MT_GENERATION.fetch_or(1, Ordering::AcqRel);
    crate::time_lock::override_y_os_time_call(regs, is_boot)
}

pub fn init_oras() {
    utils::hook_gen6_mt_seed(0x125ec8);
    utils::hook_game_branch! {
        game_name = oras,
        init_tinymt_hook = 0x1122fc,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_both_frames_before_treating_a_time_read_as_a_seed_read() {
        let mut stack = [0; 22];
        stack[21] = Y_BOOT_SEED_CALL + 4;
        assert_eq!(unsafe { is_boot_seed_call(stack.as_ptr()) }, None);
        stack[7] = Y_SEED_TIME_CALL + 4;
        assert_eq!(unsafe { is_boot_seed_call(stack.as_ptr()) }, Some(true));
        stack[21] = Y_SAVE_SEED_CALL + 4;
        assert_eq!(unsafe { is_boot_seed_call(stack.as_ptr()) }, Some(false));
        stack[21] = 0;
        assert_eq!(unsafe { is_boot_seed_call(stack.as_ptr()) }, None);
    }
}
