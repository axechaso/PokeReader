use super::reader::{SM_SOS_SFMT_ADDR, USUM_SOS_SFMT_ADDR};
use crate::{
    pnp,
    time_lock::{self, Gen7SeedInputs},
    title::LoadedTitle,
    utils,
};
use core::{
    mem, slice,
    sync::atomic::{AtomicU32, Ordering},
};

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

    fn install(self, trampoline: u32) -> Route {
        Route {
            link: self.address + 4,
            original: utils::hook_addr(self.address, trampoline),
        }
    }
}

struct SeedProfile {
    time: CallSite,
    main_sfmt: CallSite,
    sos_sfmt: CallSite,
    sos_state: u32,
}

const SM: SeedProfile = SeedProfile {
    time: CallSite::new(0x003EAB60, 0xEB02CBE8),
    main_sfmt: CallSite::new(0x003EABE4, 0xEB054920),
    sos_sfmt: CallSite::new(0x00359784, 0xEB078E39),
    sos_state: SM_SOS_SFMT_ADDR,
};
const ULTRA_SUN: SeedProfile = SeedProfile {
    time: CallSite::new(0x003FCBBC, 0xEB02F3E0),
    main_sfmt: CallSite::new(0x003FCC40, 0xEB058F5B),
    sos_sfmt: CallSite::new(0x00361E60, 0xEB07FAD4),
    sos_state: USUM_SOS_SFMT_ADDR,
};
const ULTRA_MOON: SeedProfile = SeedProfile {
    time: CallSite::new(0x003FCBC0, 0xEB02F3DF),
    main_sfmt: CallSite::new(0x003FCC44, 0xEB058F5A),
    ..ULTRA_SUN
};

// Matched against the four update-2 binaries. The tick and calendar occupy
// one 16-byte input prepared on this caller's stack for the native SHA-256.
const SEED_INPUT_LAYOUT: &[(i32, u32)] = &[
    (-12, 0xEF000028),   // svc GetSystemTick
    (-8, 0xE1CD01F0),    // strd r0,r1,[sp,#0x10] (tick)
    (-4, 0xE28D0030),    // add r0,sp,#0x30 (native time argument)
    (4, 0xE1CD01F8),     // strd r0,r1,[sp,#0x18] (calendar)
    (12, 0xE3A02010),    // mov r2,#16
    (16, 0xE28D1010),    // add r1,sp,#0x10
    (20, 0xE5903014),    // ldr r3,[r0,#0x14]
    (28, 0xE12FFF33),    // blx r3 (hash)
    (0x7C, 0xE59D1038),  // ldr r1,[sp,#0x38] (seed)
    (0x80, 0xE5990004),  // ldr r0,[r9,#4] (main SFMT)
    (0x88, 0xE3E00000),  // mvn r0,#0 (after main SFMT init)
];

fn matches_word(address: u32, expected: u32) -> bool {
    pnp::is_memory_mapped(address)
        && u32::from_le_bytes(pnp::read_array::<4>(address)) == expected
}

#[derive(Clone, Copy)]
struct Route {
    link: u32,
    original: u32,
}

struct Routes {
    main: Option<(Route, Route)>,
    sos: Option<Route>,
    sos_state: u32,
}

// Written during plugin initialization before the game's threads run.
static mut ROUTES: Option<Routes> = None;
static SOS_SEED: AtomicU32 = AtomicU32::new(0);
// Zero before the first seed, odd while the seed/SFMT table are being written.
static MAIN_GENERATION: AtomicU32 = AtomicU32::new(0);
static MAIN_SFMT_ADDRESS: AtomicU32 = AtomicU32::new(0);
static MAIN_SEED: AtomicU32 = AtomicU32::new(0);

pub fn sos_seed() -> u32 {
    SOS_SEED.load(Ordering::Relaxed)
}

pub fn main_rng_generation() -> u32 {
    MAIN_GENERATION.load(Ordering::Acquire)
}

// Read between matching even generation reads.
pub fn main_rng_location() -> (u32, u32) {
    (MAIN_SFMT_ADDRESS.load(Ordering::Relaxed), MAIN_SEED.load(Ordering::Relaxed))
}

pub fn seed_hook_installed() -> bool {
    unsafe { ROUTES.as_ref().is_some_and(|routes| routes.main.is_some()) }
}

pub fn init(title: LoadedTitle) {
    let profile = match title {
        LoadedTitle::S | LoadedTitle::M => SM,
        LoadedTitle::Us => ULTRA_SUN,
        LoadedTitle::Um => ULTRA_MOON,
        _ => return,
    };
    let trampoline = pnp::get_trampoline_addr();
    let route_pointer = pnp::get_route_hook_addr();
    if trampoline == 0 || route_pointer != trampoline + 24 {
        return;
    }

    let main_supported = profile.time.matches()
        && profile.main_sfmt.matches()
        && SEED_INPUT_LAYOUT.iter().all(|&(offset, word)| {
            matches_word(profile.time.address.wrapping_add_signed(offset), word)
        });
    let sos_supported = profile.sos_sfmt.matches();
    if !main_supported && !sos_supported {
        return;
    }

    // Finish preset I/O before game startup. Both hook sites run without SD I/O.
    if main_supported {
        time_lock::prepare_gen7_seed_preset(title as u64);
    }
    unsafe {
        ROUTES = Some(Routes {
            main: main_supported.then(|| (profile.time.install(trampoline), profile.main_sfmt.install(trampoline))),
            sos: sos_supported.then(|| profile.sos_sfmt.install(trampoline)),
            sos_state: profile.sos_state,
        });
    }
    #[cfg(target_os = "horizon")]
    extern "C" { fn pokereader_gen7_seed_hook_entry(); }
    #[cfg(target_os = "horizon")]
    let entry = pokereader_gen7_seed_hook_entry as u32;
    #[cfg(not(target_os = "horizon"))]
    let entry = dispatch as usize as u32;
    pnp::write(pnp::pa_from_va_ptr(route_pointer), &entry);
}

#[cfg_attr(target_os = "horizon", export_name = "pokereader_gen7_seed_dispatch")]
unsafe extern "C" fn dispatch(saved: *mut u32) {
    let regs = slice::from_raw_parts_mut(saved, 15);
    let link = regs[13];
    let mut resume = link;
    if let Some(routes) = ROUTES.as_ref() {
        if let Some((time, main_sfmt)) = routes.main {
            if link == time.link {
                MAIN_GENERATION.fetch_or(1, Ordering::AcqRel);
                let game_sp = saved.add(15);
                if regs[0] == game_sp.add(12) as u32 {
                    // Use the original converter, then replace only the hash inputs.
                    let convert: unsafe extern "C" fn(u32) -> u64 = mem::transmute(time.original as usize);
                    let calendar_ms = convert(regs[0]);
                    let tick_words = game_sp.add(4);
                    let native = Gen7SeedInputs {
                        calendar_ms,
                        ticks: u64::from(tick_words.read()) | (u64::from(tick_words.add(1).read()) << 32),
                    };
                    let inputs = if let Some(locked) = time_lock::observe_gen7_seed_inputs(native) {
                        tick_words.write(locked.ticks as u32);
                        tick_words.add(1).write((locked.ticks >> 32) as u32);
                        locked
                    } else {
                        native
                    };
                    regs[0] = inputs.calendar_ms as u32;
                    regs[1] = (inputs.calendar_ms >> 32) as u32;
                } else {
                    resume = time.original;
                }
            } else if link == main_sfmt.link {
                MAIN_GENERATION.fetch_or(1, Ordering::AcqRel);
                let init_sfmt: unsafe extern "C" fn(u32, u32) = mem::transmute(main_sfmt.original as usize);
                init_sfmt(regs[0], regs[1]);
                MAIN_SFMT_ADDRESS.store(regs[0], Ordering::Relaxed);
                MAIN_SEED.store(regs[1], Ordering::Relaxed);
                MAIN_GENERATION.fetch_add(1, Ordering::Release);
            }
        }
        if let Some(sos) = routes.sos.filter(|route| route.link == link) {
            if regs[0] == routes.sos_state {
                SOS_SEED.store(regs[1], Ordering::Relaxed);
            }
            resume = sos.original;
        }
    }
    regs[14] = link;
    regs[13] = resume;
    regs.rotate_right(1);
}
