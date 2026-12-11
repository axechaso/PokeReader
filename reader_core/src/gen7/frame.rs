use super::{
    draw::{draw_citra_info, draw_daycare, draw_header, draw_pkx, draw_rng, draw_sos, PkxType},
    reader::Gen7Reader,
};
use crate::{
    pnp,
    rng::{RngWrapper, Sfmt32, Sfmt64},
    utils::{
        help_menu::HelpMenu,
        menu::{Menu, MenuOption},
        sub_menu::SubMenu,
        sub_menu_capture::SubMenuCapture,
        ShowView,
    },
};
use once_cell::unsync::Lazy;

fn gen7_specific_help() {
    pnp::println!("SOS 求援");
    pnp::println!("X+右 将援军设为呼叫者");
    pnp::println!("原呼叫者倒下时使用");
    pnp::println!("");
    pnp::println!("X+上/下 手动切换呼叫者");
    pnp::println!("通常无需手动切换");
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
    Citra,
    HelpMenu,
    TimeControl,
}

struct PersistedState {
    observed_seed: Option<u32>,
    sfmt: RngWrapper<Sfmt64>,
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
    MenuOption::new(Gen7View::Rng, "乱数"),
    MenuOption::new(Gen7View::Daycare, "寄放屋"),
    MenuOption::new(Gen7View::WildPokemon, "野生宝可梦"),
    MenuOption::new(Gen7View::Sos, "SOS 求援"),
    MenuOption::new(Gen7View::Party, "队伍"),
    MenuOption::new(Gen7View::Box, "盒子"),
    MenuOption::new(Gen7View::Pelago, "宝可度假地"),
    MenuOption::new(Gen7View::Citra, "Citra 计时"),
    MenuOption::new(Gen7View::TimeControl, "时间控制"),
    MenuOption::new(Gen7View::HelpMenu, "帮助"),
];

unsafe fn get_state() -> &'static mut PersistedState {
    static mut STATE: Lazy<PersistedState> = Lazy::new(|| PersistedState {
        observed_seed: None,
        sfmt: RngWrapper::default(),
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

fn run_frame(reader: Gen7Reader) {
    pnp::set_print_max_len(22);

    // This is safe as long as this is guaranteed to run single threaded.
    // A lock hinders performance too much on a 3ds.
    let state = unsafe { get_state() };

    let init_seed = reader.init_seed();
    if state.observed_seed != Some(init_seed) {
        crate::time_lock::observe_seed(init_seed);
        state.observed_seed = Some(init_seed);
    }
    state.sfmt.reinit_if_needed(init_seed);
    state.sfmt.update_advances(reader.sfmt_state());

    if !state.show_view.check() {
        return;
    }

    let is_locked = state.main_menu.update_lock();
    state.view = state.main_menu.next_view(Gen7View::MainMenu, state.view);
    draw_header(Gen7View::MainMenu, state.view, is_locked);

    match state.view {
        Gen7View::Rng => draw_rng(&reader, &state.sfmt),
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
        Gen7View::Citra => draw_citra_info(&reader),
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
