use super::{
    draw::{
        draw_daycare, draw_dex_nav, draw_mirage_spot, draw_pkx, draw_rng, PkxType,
    },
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
enum OrasView {
    MainMenu,
    Rng,
    Daycare1,
    Daycare2,
    Wild,
    DexNav,
    Party,
    MirageSpot,
    SeedRng,
    HelpMenu,
}

struct PersistedState {
    rng: Gen6Rng,
    show_view: ShowView,
    view: OrasView,
    seed_keys: crate::seed_menu::Shortcuts,
    main_menu: Menu<OrasView>,
    party_menu: SubMenu,
    wild_menu: SubMenu,
    help_menu: HelpMenu,
    memory_ready: bool,
}

const MENU: &[MenuOption<OrasView>] = &[
    MenuOption::new(OrasView::Rng, "乱数状态"),
    MenuOption::new(OrasView::Daycare1, "培育屋"),
    MenuOption::new(OrasView::Daycare2, "培育屋 2"),
    MenuOption::new(OrasView::Wild, "野生宝可梦"),
    MenuOption::new(OrasView::DexNav, "图鉴导航"),
    MenuOption::new(OrasView::Party, "同行宝可梦"),
    MenuOption::new(OrasView::MirageSpot, "幻之地点"),
    MenuOption::new(OrasView::SeedRng, "Seed 乱数"),
    MenuOption::new(OrasView::HelpMenu, "按键帮助"),
];

unsafe fn get_state() -> &'static mut PersistedState {
    static mut STATE: Lazy<PersistedState> = Lazy::new(|| PersistedState {
        rng: Gen6Rng::default(),
        show_view: ShowView::default(),
        view: OrasView::MainMenu,
        party_menu: SubMenu::new(1, 6),
        wild_menu: SubMenu::new(1, 5),
        help_menu: HelpMenu::default(),
        seed_keys: Default::default(),
        main_menu: Menu::new(MENU),
        memory_ready: false,
    });
    Lazy::force_mut(&mut STATE)
}

pub fn run_oras_frame() {
    pnp::set_print_max_len(23);
    crate::time_lock::load_gen6_seed_preset_on_frame();

    let reader = Gen6Reader::oras();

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

    state.rng.update(&reader);

    if !state.show_view.check() {
        return;
    }

    let is_locked = state.main_menu.update_lock();
    state.view = crate::seed_menu::navigate(&state.main_menu, OrasView::MainMenu, state.view, OrasView::SeedRng);
    let header = state.main_menu.header(state.view);

    match state.view {
        OrasView::Rng => draw_rng(header, &reader, &state.rng),
        OrasView::Daycare1 => draw_daycare(header, &reader.daycare1()),
        OrasView::Daycare2 => draw_daycare(header, &reader.daycare2()),
        OrasView::Wild => {
            let slot = state.wild_menu.update_headless(is_locked);
            draw_pkx(header, &reader.wild_pkm((slot - 1) as u32), PkxType::Wild, Some(slot));
        }
        OrasView::DexNav => {
            header.title();
            draw_dex_nav(&reader, &state.rng);
        }
        OrasView::Party => {
            let slot = state.party_menu.update_headless(is_locked);
            draw_pkx(header, &reader.party_pkm((slot - 1) as u32), PkxType::Tame, Some(slot));
        }
        OrasView::SeedRng => crate::seed_menu::draw(&mut state.seed_keys, crate::seed_menu::Game::Gen6, is_locked),
        OrasView::MirageSpot => draw_mirage_spot(header, &reader),
        OrasView::HelpMenu => state.help_menu.update_and_draw(header),
        OrasView::MainMenu => {
            state.main_menu.update_view();
            state.main_menu.draw();
        }
    }
}
