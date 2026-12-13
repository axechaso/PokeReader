use super::{
    draw::{draw_pkx, draw_research, draw_rng},
    hook::{measured_div, reset_rng_advance},
    reader::Gen2Reader,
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
enum CrystalView {
    MainMenu,
    Rng,
    Party,
    Wild,
    Egg,
    Research,
    HelpMenu,
}

struct PersistedState {
    frame: usize,
    show_view: ShowView,
    view: CrystalView,
    main_menu: Menu<CrystalView>,
    party_menu: SubMenu,
    help_menu: HelpMenu,
}

const MENU: &[MenuOption<CrystalView>] = &[
    MenuOption::new(CrystalView::Rng, "乱数"),
    MenuOption::new(CrystalView::Party, "队伍"),
    MenuOption::new(CrystalView::Wild, "野生宝可梦"),
    MenuOption::new(CrystalView::Egg, "蛋"),
    MenuOption::new(CrystalView::Research, "乱数研究"),
    MenuOption::new(CrystalView::HelpMenu, "帮助"),
];

unsafe fn get_state() -> &'static mut PersistedState {
    static mut STATE: Lazy<PersistedState> = Lazy::new(|| PersistedState {
        frame: 0,
        show_view: ShowView::default(),
        view: CrystalView::MainMenu,
        party_menu: SubMenu::new(1, 6),
        help_menu: HelpMenu::default(),
        main_menu: Menu::new(MENU),
    });
    Lazy::force_mut(&mut STATE)
}

pub fn run_frame() {
    pnp::set_print_max_len(22);

    let reader = Gen2Reader::crystal();

    // This is safe as long as this is guaranteed to run single threaded.
    // A lock hinders performance too much on a 3ds.
    let state = unsafe { get_state() };

    state.frame = match (measured_div(), reader.rng_state()) {
        (0x0101, 0x01ff) => {
            reset_rng_advance();
            1
        }
        _ => state.frame.wrapping_add(1),
    };

    if !state.show_view.check() {
        return;
    }

    let is_locked = state.main_menu.update_lock();
    state.view = state.main_menu.next_view(CrystalView::MainMenu, state.view);
    let header = state.main_menu.header(state.view);

    match state.view {
        CrystalView::Rng => {
            header.title();
            draw_rng(&reader);
        }
        CrystalView::Wild => draw_pkx(header, None, &reader.wild()),
        CrystalView::Party => {
            let slot = state.party_menu.update_headless(is_locked);
            draw_pkx(header, Some(slot), &reader.party((slot - 1) as u8));
        }
        CrystalView::Egg => draw_pkx(header, None, &reader.egg()),
        CrystalView::Research => {
            header.title();
            draw_research(&reader, state.frame);
        }
        CrystalView::HelpMenu => state.help_menu.update_and_draw(header),
        CrystalView::MainMenu => {
            state.main_menu.update_view();
            state.main_menu.draw();
        }
    }
}
