use super::{
    draw::{draw_daycare, draw_pkx, draw_rng, draw_sos, PkxType},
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
    pnp::println!(color = crate::draw::SEED_COLOR, "闯入对战 (SOS)");
    pnp::println!("X+→ 将当前伙伴设为呼唤方");
    pnp::println!("原呼唤方倒下后使用");
    pnp::println!("");
    pnp::println!("X+↑/↓ 手动切换呼唤方");
    pnp::println!("通常无需手动切换");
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
    SeedRng,
    HelpMenu,
}

struct PersistedState {
    main_rng: MainRng,
    sos_rng: RngWrapper<Sfmt32>,
    show_view: ShowView,
    view: Gen7View,
    seed_keys: crate::seed_menu::Shortcuts,
    main_menu: Menu<Gen7View>,
    help_menu: HelpMenu,
    wild_menu: SubMenu,
    party_menu: SubMenu,
    sos_menu: SubMenuCapture,
    pelago_menu: SubMenu,
}

const MENU: &[MenuOption<Gen7View>] = &[
    MenuOption::new(Gen7View::Rng, "主乱数"),
    MenuOption::new(Gen7View::Daycare, "宝可梦寄放屋"),
    MenuOption::new(Gen7View::WildPokemon, "野生宝可梦"),
    MenuOption::new(Gen7View::Sos, "闯入对战 (SOS)"),
    MenuOption::new(Gen7View::Party, "同行宝可梦"),
    MenuOption::new(Gen7View::Box, "盒子"),
    MenuOption::new(Gen7View::Pelago, "宝可度假地"),
    MenuOption::new(Gen7View::SeedRng, "Seed 乱数"),
    MenuOption::new(Gen7View::HelpMenu, "按键帮助"),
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
        seed_keys: Default::default(),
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
    state.view = crate::seed_menu::navigate(&state.main_menu, Gen7View::MainMenu, state.view, Gen7View::SeedRng);
    let header = state.main_menu.header(state.view);

    match state.view {
        Gen7View::Rng if state.main_rng.last_seed.is_some() => draw_rng(header, &reader, &state.main_rng.sfmt),
        Gen7View::Rng => {
            header.title();
            pnp::println!("等待主乱数初始化");
        }
        Gen7View::Daycare => draw_daycare(header, &reader),
        Gen7View::WildPokemon => {
            let slot = state.wild_menu.update_headless(is_locked);
            draw_pkx(header, &reader.wild_pkm((slot - 1) as u32), PkxType::Wild, Some(slot));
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
            draw_sos(header, &reader, &mut state.sos_rng, caller_slot as u32, correction_value);
        }
        Gen7View::Box => draw_pkx(header, &reader.box_pkm(), PkxType::Tame, None),
        Gen7View::SeedRng => crate::seed_menu::draw(&mut state.seed_keys, crate::seed_menu::Game::Gen7, is_locked),
        Gen7View::Party => {
            let slot = state.party_menu.update_headless(is_locked);
            draw_pkx(header, &reader.party_pkm((slot - 1) as u32), PkxType::Tame, Some(slot));
        }
        Gen7View::Pelago => {
            let slot = state.pelago_menu.update_headless(is_locked);
            draw_pkx(header, &reader.pelago_pkm((slot - 1) as u32), PkxType::Wild, Some(slot))
        }
        Gen7View::HelpMenu => state.help_menu.update_and_draw(header),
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
