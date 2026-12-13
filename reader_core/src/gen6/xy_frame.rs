use super::{
    draw::{draw_daycare, draw_pkx, draw_radar, draw_rng, PkxType},
    reader::Gen6Reader,
    rng::Gen6Rng,
};
use crate::{
    pnp,
    utils::{
        help_menu::HelpMenu,
        menu::{Menu, MenuOption},
        sub_menu::SubMenu,
        ShowView,
    },
};
use once_cell::unsync::Lazy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum XyView {
    MainMenu,
    Rng,
    Daycare,
    Wild,
    Radar,
    Party,
    SeedRng,
    HelpMenu,
}

struct PersistedState {
    rng: Gen6Rng,
    show_view: ShowView,
    view: XyView,
    seed_keys: crate::seed_menu::Shortcuts,
    main_menu: Menu<XyView>,
    party_menu: SubMenu,
    wild_menu: SubMenu,
    help_menu: HelpMenu,
    memory_ready: bool,
}

const MENU: &[MenuOption<XyView>] = &[
    MenuOption::new(XyView::Rng, "乱数状态"),
    MenuOption::new(XyView::Daycare, "培育屋"),
    MenuOption::new(XyView::Wild, "野生宝可梦"),
    MenuOption::new(XyView::Radar, "宝可追踪"),
    MenuOption::new(XyView::Party, "同行宝可梦"),
    MenuOption::new(XyView::SeedRng, "Seed 乱数"),
    MenuOption::new(XyView::HelpMenu, "按键帮助"),
];

unsafe fn get_state() -> &'static mut PersistedState {
    static mut STATE: Lazy<PersistedState> = Lazy::new(|| PersistedState {
        rng: Gen6Rng::default(),
        show_view: ShowView::default(),
        view: XyView::MainMenu,
        party_menu: SubMenu::new(1, 6),
        wild_menu: SubMenu::new(1, 5),
        help_menu: HelpMenu::default(),
        seed_keys: Default::default(),
        main_menu: Menu::new(MENU),
        memory_ready: false,
    });
    Lazy::force_mut(&mut STATE)
}

pub fn run_xy_frame() {
    pnp::set_print_max_len(23);
    crate::time_lock::load_gen6_seed_preset_on_frame();

    let reader = Gen6Reader::xy();

    // This is safe as long as this is guaranteed to run single threaded.
    // A lock hinders performance too much on a 3ds.
    let state = unsafe { get_state() };

    // Check if memory is mapped before attempting to read
    if !state.memory_ready {
        if !reader.is_memory_ready() {
            return;
        }
        state.memory_ready = true;
    }

    crate::time_lock::observe_y_game_time_cache();
    state.rng.update(&reader);

    if !state.show_view.check() {
        return;
    }

    let is_locked = state.main_menu.update_lock();
    state.view = crate::seed_menu::navigate(&state.main_menu, XyView::MainMenu, state.view, XyView::SeedRng);
    let header = state.main_menu.header(state.view);

    match state.view {
        XyView::Rng => draw_rng(header, &reader, &state.rng),
        XyView::Daycare => draw_daycare(header, &reader.daycare1()),
        XyView::Wild => {
            let slot = state.wild_menu.update_headless(is_locked);
            draw_pkx(header, &reader.wild_pkm((slot - 1) as u32), PkxType::Wild, Some(slot));
        }
        XyView::Radar => draw_radar(header, &reader, &state.rng),
        XyView::Party => {
            let slot = state.party_menu.update_headless(is_locked);
            draw_pkx(header, &reader.party_pkm((slot - 1) as u32), PkxType::Tame, Some(slot));
        }
        XyView::SeedRng => crate::seed_menu::draw(&mut state.seed_keys, crate::seed_menu::Game::Gen6, is_locked),
        XyView::HelpMenu => state.help_menu.update_and_draw(header),
        XyView::MainMenu => {
            state.main_menu.update_view();
            state.main_menu.draw();
        }
    }
}
