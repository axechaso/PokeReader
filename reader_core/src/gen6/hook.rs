use crate::{pnp, title::LoadedTitle, utils};
use core::{
    mem, slice,
    sync::atomic::{AtomicU32, Ordering},
};

#[cfg(target_os = "horizon")]
extern "C" {
    fn enable_y_logic_pause();
    fn y_before_update(frame: u32, timer_only: bool) -> bool;
    fn y_take_last_a_frame() -> u32;
    fn pokereader_y_seed_hook_entry();
}

#[derive(Clone, Copy)]
struct CallSite {
    address: u32,
    instruction: u32,
}

impl CallSite {
    const fn new(address: u32, instruction: u32) -> Self {
        Self { address, instruction }
    }

    fn matches(self) -> bool {
        matches_word(self.address, self.instruction)
    }

    fn link(self) -> u32 {
        self.address + 4
    }

    fn install(self, trampoline: u32) -> Route {
        Route {
            link: self.link(),
            original: utils::hook_addr(self.address, trampoline),
        }
    }
}

struct SeedProfile {
    before_update: CallSite,
    boot_seed: CallSite,
    save_seed: CallSite,
    seed_time: CallSite,
    os_time: CallSite,
    after_boot_seed: CallSite,
    after_save_seed: CallSite,
    mt_init: u32,
    tinymt_boot: CallSite,
    tinymt_source: CallSite,
    tinymt_time: CallSite,
    tinymt_call: CallSite,
    tinymt_state: u32,
    signature: &'static [(u32, u32)],
}

// X and Y update 5 have the same seed and loop code at these sites.
const XY: SeedProfile = SeedProfile {
    before_update: CallSite::new(0x106714, 0xeb002e7b),
    boot_seed: CallSite::new(0x1083d4, 0xeb001594),
    save_seed: CallSite::new(0x1d4084, 0xebfce668),
    seed_time: CallSite::new(0x10da38, 0xeb00e54e),
    os_time: CallSite::new(0x146f84, 0xebff4a83),
    after_boot_seed: CallSite::new(0x1083e8, 0xeb006a1c),
    after_save_seed: CallSite::new(0x1d4090, 0xeb081119),
    mt_init: 0x1254f8,
    tinymt_boot: CallSite::new(0x1083a4, 0xeb00592f),
    tinymt_source: CallSite::new(0x11e870, 0xeb000005),
    tinymt_time: CallSite::new(0x11e898, 0xeb00a1b6),
    tinymt_call: CallSite::new(0x11e880, 0xeb001b33),
    tinymt_state: 0x08c52808,
    signature: &[
        (0x106710, 0xe59a0020), // main loop head before input
        (0x106754, 0xe59a0010),
        (0x10675c, 0xeb004e08), // MT draw even when presentation is skipped
        (0x1068b4, 0x0affff95), // conditional and unconditional loop back edges
        (0x1068f0, 0xeaffff86),
        (0x10da2c, 0xe92d4ff1), // push {r0,r4-r11,lr}
        (0x10da30, 0xe24dd010), // sub sp,sp,#16
        (0x146f78, 0xe92d4030), // push {r4,r5,lr}
        (0x146f7c, 0xe24dd014), // sub sp,sp,#20
        (0x10db0c, 0xea005e79), // tail call MT init
    ],
};

// ORAS update 7 uses the same stack layout as XY. The first BL after
// returning from the save seed function has a different target in AS.
const OMEGA_RUBY: SeedProfile = SeedProfile {
    before_update: CallSite::new(0x106734, 0xeb002e0b),
    boot_seed: CallSite::new(0x108450, 0xeb001523),
    save_seed: CallSite::new(0x1e7908, 0xebfc97f5),
    seed_time: CallSite::new(0x10d8f0, 0xeb00e2b9),
    os_time: CallSite::new(0x1463e8, 0xebff4e3e),
    after_boot_seed: CallSite::new(0x108464, 0xeb006c4f),
    after_save_seed: CallSite::new(0x1e7914, 0xeb09d2b2),
    mt_init: 0x125ec8,
    tinymt_boot: CallSite::new(0x108420, 0xeb0027af),
    tinymt_source: CallSite::new(0x1122ec, 0xeb00329b),
    tinymt_time: CallSite::new(0x11ed6c, 0xeb009d9a),
    tinymt_call: CallSite::new(0x1122fc, 0xebfff655),
    tinymt_state: 0x08c59e04,
    signature: &[
        (0x106730, 0xe59a0020),
        (0x106774, 0xe59a0010),
        (0x10677c, 0xeb004ed7),
        (0x1068d4, 0x0affff95),
        (0x106910, 0xeaffff86),
        (0x10d8e4, 0xe92d4ff1),
        (0x10d8e8, 0xe24dd010),
        (0x1463dc, 0xe92d4030),
        (0x1463e0, 0xe24dd014),
        (0x10d9c4, 0xea00613f),
    ],
};
const ALPHA_SAPPHIRE: SeedProfile = SeedProfile {
    after_save_seed: CallSite::new(0x1e7914, 0xeb09d2b0),
    ..OMEGA_RUBY
};

#[derive(Clone, Copy)]
struct Route {
    link: u32,
    original: u32,
}

struct SeedRoutes {
    tinymt_clock: bool,
    before_update: Route,
    os_time: Route,
    after_boot_seed: Route,
    after_save_seed: Route,
}

struct Routes {
    profile: &'static SeedProfile,
    tinymt: Route,
    seed: Option<SeedRoutes>,
}

// Installed during plugin initialization before the game starts running.
static mut ROUTES: Option<Routes> = None;
// Odd while a seed call is in flight. Even values identify completed tables.
static MT_GENERATION: AtomicU32 = AtomicU32::new(0);
// A startup can complete a non-boot seed before the user's title confirmation.
// Keep the timer through the first such completion; a new boot resets the count.
static NON_BOOT_SEED_COMPLETIONS: AtomicU32 = AtomicU32::new(0);

pub fn show_main_timer() -> bool {
    seed_hook_installed() && NON_BOOT_SEED_COMPLETIONS.load(Ordering::Acquire) < 2
}

static TINYMT_GENERATION: AtomicU32 = AtomicU32::new(0);
static TINYMT_SEED: AtomicU32 = AtomicU32::new(0);

pub fn tinymt_seed() -> u32 {
    TINYMT_SEED.load(Ordering::Relaxed)
}

pub fn seed_hook_installed() -> bool {
    unsafe { ROUTES.as_ref().is_some_and(|routes| routes.seed.is_some()) }
}

pub fn y_mt_generation() -> u32 {
    MT_GENERATION.load(Ordering::Acquire)
}

pub fn y_tinymt_generation() -> u32 {
    TINYMT_GENERATION.load(Ordering::Acquire)
}

fn matches_word(address: u32, expected: u32) -> bool {
    pnp::is_memory_mapped(address) && u32::from_le_bytes(pnp::read_array::<4>(address)) == expected
}

impl SeedProfile {
    fn mt_matches(&self) -> bool {
        // Preserve the upstream seed observer only when the actual MT prologue is present.
        [0xe1a00000, 0xe59f3044, 0xe92d0030, 0xe5801004]
            .into_iter()
            .enumerate()
            .all(|(offset, word)| matches_word(self.mt_init + 4 * offset as u32, word))
    }

    fn tinymt_clock_matches(&self) -> bool {
        self.tinymt_boot.matches()
            && self.tinymt_source.matches()
            && self.tinymt_time.matches()
            && matches_word(self.tinymt_source.address - 8, 0xe92d4070) // push {r4-r6,lr}
            && matches_word(self.tinymt_source.address - 4, 0xe1a04000) // mov r4,r0
            && matches_word(self.tinymt_time.address - 12, 0xe92d4030) // push {r4,r5,lr}
            && matches_word(self.tinymt_time.address - 8, 0xe24dd01c) // sub sp,sp,#28
    }

    fn seed_matches(&self) -> bool {
        [
            self.before_update,
            self.boot_seed,
            self.save_seed,
            self.seed_time,
            self.os_time,
            self.after_boot_seed,
            self.after_save_seed,
        ]
        .into_iter()
        .all(CallSite::matches)
            && self
                .signature
                .iter()
                .all(|&(address, word)| matches_word(address, word))
    }
}

pub fn init(title: LoadedTitle) {
    // initialize_loaded_title calls this only after checking the update version.
    let profile = match title {
        LoadedTitle::X | LoadedTitle::Y => &XY,
        LoadedTitle::Or => &OMEGA_RUBY,
        LoadedTitle::As => &ALPHA_SAPPHIRE,
        _ => return,
    };
    let mt_supported = profile.mt_matches();
    if mt_supported {
        utils::hook_gen6_mt_seed(profile.mt_init);
    }

    let trampoline = pnp::get_trampoline_addr();
    let route_pointer = pnp::get_route_hook_addr();
    if trampoline == 0 || trampoline & 3 != 0 || trampoline.checked_add(24) != Some(route_pointer) {
        return;
    }

    let tinymt = profile.tinymt_call;
    let tinymt_supported = tinymt.matches()
        && matches_word(tinymt.address - 8, 0xe1a01000) // mov r1,r0
        && matches_word(tinymt.address - 4, 0xe1a00004) // mov r0,r4
        && matches_word(tinymt.address + 4, 0xe1a00005) // mov r0,r5
        && matches_word(tinymt.address + 8, 0xe8bd8070); // pop {r4-r6,pc}

    let seed_supported = mt_supported && tinymt_supported && profile.seed_matches();
    if !tinymt_supported {
        return;
    }

    let tinymt = tinymt.install(trampoline);
    let seed = seed_supported.then(|| SeedRoutes {
        tinymt_clock: profile.tinymt_clock_matches(),
        before_update: profile.before_update.install(trampoline),
        os_time: profile.os_time.install(trampoline),
        after_boot_seed: profile.after_boot_seed.install(trampoline),
        after_save_seed: profile.after_save_seed.install(trampoline),
    });
    unsafe {
        ROUTES = Some(Routes {
            profile,
            tinymt,
            seed,
        });
    }

    #[cfg(target_os = "horizon")]
    let entry = pokereader_y_seed_hook_entry as u32;
    #[cfg(not(target_os = "horizon"))]
    let entry = dispatch as usize as u32;
    pnp::write(pnp::pa_from_va_ptr(route_pointer), &entry);

    #[cfg(target_os = "horizon")]
    if seed_supported {
        unsafe { enable_y_logic_pause() };
    }
}

fn before_update() {
    // Do not hold the clock/trace lock while a user waits for input.
    #[cfg(target_os = "horizon")]
    let confirm = unsafe {
        let timer_only = show_main_timer() && crate::time_lock::y_seed_clock_active();
        y_before_update(crate::time_lock::y_seed_frame(), timer_only)
    };
    #[cfg(not(target_os = "horizon"))]
    let confirm = false;
    crate::time_lock::advance_y_seed_frame(confirm);
}

fn complete_mt_init(boot: bool) {
    if boot {
        NON_BOOT_SEED_COMPLETIONS.store(0, Ordering::Release);
    } else {
        let _ = NON_BOOT_SEED_COMPLETIONS.fetch_update(Ordering::AcqRel, Ordering::Acquire,
            |count| Some(count.saturating_add(1).min(2)));
    }
    if y_mt_generation() & 1 != 0 {
        MT_GENERATION.fetch_add(1, Ordering::Release);
    }
}

unsafe fn is_boot_seed_call(profile: &SeedProfile, stack_pointer: *const u32) -> Option<bool> {
    // The time wrapper saves its caller's LR at SP+28. The seed function
    // saves one more LR 56 bytes farther up the stack.
    if stack_pointer.add(7).read() != profile.seed_time.link() {
        return None;
    }
    match stack_pointer.add(21).read() {
        caller if caller == profile.boot_seed.link() => Some(true),
        caller if caller == profile.save_seed.link() => Some(false),
        _ => None,
    }
}

unsafe fn is_tinymt_boot_call(profile: &SeedProfile, sp: *const u32) -> bool {
    // Check each return address before inspecting the next frame. The wrapper,
    // time helper and initializer use 32, 40 and 16 bytes respectively. The
    // helper saves the initializer's r4 (destination table) at SP+32+28.
    sp.add(7).read() == profile.tinymt_time.link()
        && sp.add(17).read() == profile.tinymt_source.link()
        && sp.add(15).read() == profile.tinymt_state
        && sp.add(21).read() == profile.tinymt_boot.link()
}

fn override_os_time(profile: &SeedProfile, regs: &mut [u32], stack_pointer: *const u32, tinymt_clock: bool) -> bool {
    if tinymt_clock && unsafe { is_tinymt_boot_call(profile, stack_pointer) } {
        return crate::time_lock::override_y_tinymt_time_call(regs);
    }
    let Some(is_boot) = (unsafe { is_boot_seed_call(profile, stack_pointer) }) else {
        return false;
    };
    MT_GENERATION.fetch_or(1, Ordering::AcqRel);
    #[cfg(target_os = "horizon")]
    let input_frame = unsafe { y_take_last_a_frame() };
    #[cfg(not(target_os = "horizon"))]
    let input_frame = u32::MAX;
    crate::time_lock::override_y_os_time_call(regs, is_boot, input_frame)
}

#[cfg_attr(target_os = "horizon", export_name = "pokereader_y_seed_dispatch")]
unsafe extern "C" fn dispatch(stack_pointer: *mut u32) {
    let regs = slice::from_raw_parts_mut(stack_pointer, 15);
    let link = regs[13];
    let mut resume = link;

    if let Some(routes) = ROUTES.as_ref() {
        if routes.tinymt.link == link {
            resume = routes.tinymt.original;
            if regs[0] == routes.profile.tinymt_state {
                if routes.seed.is_some() {
                    TINYMT_GENERATION.fetch_or(1, Ordering::AcqRel);
                    let init: unsafe extern "C" fn(u32, u32) =
                        mem::transmute(routes.tinymt.original as usize);
                    init(regs[0], regs[1]);
                    TINYMT_SEED.store(regs[1], Ordering::Relaxed);
                    TINYMT_GENERATION.fetch_add(1, Ordering::Release);
                    // These callers restore their return value immediately after the BL.
                    resume = link;
                } else {
                    TINYMT_SEED.store(regs[1], Ordering::Relaxed);
                }
            }
        } else if let Some(seed) = &routes.seed {
            if link == seed.before_update.link {
                before_update();
                resume = seed.before_update.original;
            } else if link == seed.after_boot_seed.link {
                complete_mt_init(true);
                resume = seed.after_boot_seed.original;
            } else if link == seed.after_save_seed.link {
                complete_mt_init(false);
                resume = seed.after_save_seed.original;
            } else if link == seed.os_time.link
                && !override_os_time(routes.profile, regs, stack_pointer.add(15), seed.tinymt_clock)
            {
                resume = seed.os_time.original;
            }
        }
    }

    regs[14] = link;
    regs[13] = resume;
    regs.rotate_right(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_timer_follows_completed_seeding_even_without_a_time_override() {
        for (boot, expected) in [(true, true), (false, true), (false, false), (false, false), (true, true)] {
            complete_mt_init(boot);
            assert_eq!(NON_BOOT_SEED_COMPLETIONS.load(Ordering::Acquire) < 2, expected);
        }
    }

    #[test]
    fn tinymt_clock_only_matches_the_global_boot_initializer() {
        for profile in [&XY, &OMEGA_RUBY, &ALPHA_SAPPHIRE] {
            let mut stack = [0; 22];
            stack[7] = profile.tinymt_time.link();
            stack[15] = profile.tinymt_state;
            stack[17] = profile.tinymt_source.link();
            stack[21] = profile.tinymt_boot.link();
            assert!(unsafe { is_tinymt_boot_call(profile, stack.as_ptr()) });
            assert_eq!(unsafe { is_boot_seed_call(profile, stack.as_ptr()) }, None);
            for index in [7, 15, 17, 21] {
                let mut other = stack;
                other[index] ^= 4;
                assert!(!unsafe { is_tinymt_boot_call(profile, other.as_ptr()) });
            }
        }
    }

    #[test]
    fn checks_both_frames_before_treating_a_time_read_as_a_seed_read() {
        for profile in [&XY, &OMEGA_RUBY, &ALPHA_SAPPHIRE] {
            let mut stack = [0; 22];
            stack[21] = profile.boot_seed.link();
            assert_eq!(unsafe { is_boot_seed_call(profile, stack.as_ptr()) }, None);
            stack[7] = profile.seed_time.link();
            assert_eq!(unsafe { is_boot_seed_call(profile, stack.as_ptr()) }, Some(true));
            stack[21] = profile.save_seed.link();
            assert_eq!(unsafe { is_boot_seed_call(profile, stack.as_ptr()) }, Some(false));
            stack[21] = 0;
            assert_eq!(unsafe { is_boot_seed_call(profile, stack.as_ptr()) }, None);
        }
    }
}
