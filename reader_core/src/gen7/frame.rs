use super::{
    draw::{draw_seed_inputs, draw_daycare, draw_header, draw_pkx, draw_rng, draw_sos, PkxType},
    hook,
    reader::Gen7Reader,
};
use crate::{
    pnp,
    rng::{AdvanceSearch, RngWrapper, Sfmt32, Sfmt64},
    utils::{
        help_menu::HelpMenu,
        menu::{Menu, MenuOption},
        sub_menu::SubMenu,
        sub_menu_capture::SubMenuCapture,
        ShowView,
    },
};
use core::sync::atomic::{fence, Ordering};
use once_cell::unsync::Lazy;

fn gen7_specific_help() {
    pnp::println!("SOS Controls:");
    pnp::println!("[X] + [Right]:");
    pnp::println!("   Set Caller slot to");
    pnp::println!("   the current ally.");
    pnp::println!("   Use this when you");
    pnp::println!("   faint the caller.");
    pnp::println!("");
    pnp::println!("[X] + [Up]/[Down]:");
    pnp::println!("   Manually change");
    pnp::println!("   the caller slot.");
    pnp::println!("   (Not recommended)");
    pnp::println!("");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gen7View {
    MainMenu,
    Rng,
    Daycare,
    WildPokemon,
    Sos,
    Party,
    Box,
    Pelago,
    SeedInputs,
    HelpMenu,
    TimeControl,
}

struct PersistedState {
    main_rng: MainRng,
    sos_rng: RngWrapper<Sfmt32>,
    show_view: ShowView,
    view: Gen7View,
    main_menu: Menu<Gen7View>,
    help_menu: HelpMenu,
    wild_menu: SubMenu,
    party_menu: SubMenu,
    sos_menu: SubMenuCapture,
    pelago_menu: SubMenu,
}

const MENU: &[MenuOption<Gen7View>] = &[
    MenuOption::new(Gen7View::Rng, "RNG"),
    MenuOption::new(Gen7View::Daycare, "Daycare"),
    MenuOption::new(Gen7View::WildPokemon, "Wild"),
    MenuOption::new(Gen7View::Sos, "SOS"),
    MenuOption::new(Gen7View::Party, "Party"),
    MenuOption::new(Gen7View::Box, "Box"),
    MenuOption::new(Gen7View::Pelago, "Pelago"),
    MenuOption::new(Gen7View::SeedInputs, "Seed Inputs"),
    MenuOption::new(Gen7View::TimeControl, "Time control (dev)"),
    MenuOption::new(Gen7View::HelpMenu, "Help"),
];

unsafe fn get_state() -> &'static mut PersistedState {
    static mut STATE: Lazy<PersistedState> = Lazy::new(|| PersistedState {
        main_rng: MainRng::default(),
        sos_rng: RngWrapper::default(),
        show_view: ShowView::default(),
        view: Gen7View::MainMenu,
        party_menu: SubMenu::new(1, 6),
        pelago_menu: SubMenu::new(1, 3),
        wild_menu: SubMenu::new(1, 4),
        sos_menu: SubMenuCapture::new(1, 4),
        help_menu: HelpMenu::new(gen7_specific_help),
        main_menu: Menu::new(MENU),
    });
    Lazy::force_mut(&mut STATE)
}

#[derive(Default)]
struct MainRng {
    last_seed: Option<u32>,
    generation: u32,
    sfmt: RngWrapper<Sfmt64>,
    search: AdvanceSearch<Sfmt64>,
}

impl MainRng {
    fn update(&mut self, reader: &Gen7Reader) {
        let generation = hook::main_rng_generation();
        let (address, seed) = if hook::seed_hook_installed() {
            if generation == 0 || generation & 1 != 0 {
                return;
            }
            hook::main_rng_location()
        } else if let Some(location) = reader.fallback_main_rng_location() {
            location
        } else {
            return;
        };

        let Some(state) = Gen7Reader::sfmt_state(address) else {
            return;
        };
        // Do not accept a snapshot that crossed a new initialization.
        fence(Ordering::Acquire);
        if generation == hook::main_rng_generation() && self.track(generation, seed, state) {
            crate::time_lock::observe_seed(seed);
        }
    }

    fn track(&mut self, generation: u32, seed: u32, state: u64) -> bool {
        let restarted = self.last_seed != Some(seed) || self.generation != generation;
        if restarted {
            self.last_seed = Some(seed);
            self.generation = generation;
            self.sfmt.reinit(seed);
            self.search.clear();
        }
        self.sfmt.update_advances_bounded(state, &mut self.search, 4096);
        restarted
    }
}

fn run_frame(reader: Gen7Reader) {
    pnp::set_print_max_len(22);

    // This is safe as long as this is guaranteed to run single threaded.
    // A lock hinders performance too much on a 3ds.
    let state = unsafe { get_state() };

    state.main_rng.update(&reader);

    if !state.show_view.check() {
        return;
    }

    let is_locked = state.main_menu.update_lock();
    state.view = state.main_menu.next_view(Gen7View::MainMenu, state.view);
    draw_header(Gen7View::MainMenu, state.view, is_locked);

    match state.view {
        Gen7View::Rng if state.main_rng.last_seed.is_some() => draw_rng(&reader, &state.main_rng.sfmt),
        Gen7View::Rng => pnp::println!("Waiting for main RNG"),
        Gen7View::Daycare => draw_daycare(&reader),
        Gen7View::WildPokemon => {
            let slot = state.wild_menu.update_and_draw(is_locked);
            draw_pkx(&reader.wild_pkm((slot - 1) as u32), PkxType::Wild);
        }
        Gen7View::Sos => {
            let prev_caller_slot = state.sos_menu.counter_value();
            let prev_correction_value = state.sos_menu.captured_value();
            let caller_slot = state.sos_menu.update_headless(
                is_locked,
                reader.sos_chain() as u32,
                reader.ally_slot(prev_caller_slot as u32, prev_correction_value) as usize + 1,
            );
            let correction_value = state.sos_menu.captured_value();
            draw_sos(&reader, &mut state.sos_rng, caller_slot as u32, correction_value);
        }
        Gen7View::Box => draw_pkx(&reader.box_pkm(), PkxType::Tame),
        Gen7View::SeedInputs => draw_seed_inputs(is_locked),
        Gen7View::Party => {
            let slot = state.party_menu.update_and_draw(is_locked);
            draw_pkx(&reader.party_pkm((slot - 1) as u32), PkxType::Tame);
        }
        Gen7View::Pelago => {
            let slot = state.pelago_menu.update_and_draw(is_locked);
            draw_pkx(&reader.pelago_pkm((slot - 1) as u32), PkxType::Wild)
        }
        Gen7View::HelpMenu => state.help_menu.update_and_draw(is_locked),
        Gen7View::TimeControl => crate::time_lock::update_and_draw(is_locked),
        Gen7View::MainMenu => {
            state.main_menu.update_view();
            state.main_menu.draw();
        }
    }
}

pub fn run_sm_frame() {
    let reader = Gen7Reader::sm();
    run_frame(reader)
}

pub fn run_usum_frame() {
    let reader = Gen7Reader::usum();
    run_frame(reader)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn main_rng_can_restart_with_the_same_seed() {
        let seed = 0x4FBB8D0C;
        let mut native = Sfmt64::new(seed);
        let initial_state = native.current_state();
        let mut reader = MainRng::default();
        for _ in 0..13 {
            native.next_state();
        }
        assert!(reader.track(2, seed, native.current_state()));
        assert_eq!(reader.sfmt.advances(), 13);
        assert!(reader.track(4, seed, initial_state));
        assert_eq!(reader.sfmt.advances(), 0);
        native = Sfmt64::new(seed);
        assert!(!reader.track(4, seed, native.next_state()));
        assert_eq!(reader.sfmt.advances(), 1);
    }
}
