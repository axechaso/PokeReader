use super::sub_menu::SubMenu;
use crate::draw::{draw_controls_help, draw_misc_help, ACCENT};
use crate::pnp;

fn no_game_specific_help() {
    pnp::println!("参见基本操作");
}

enum HelpView {
    Controls,
    SpecificControls,
    Misc,
}

pub struct HelpMenu {
    specific_help: fn() -> (),
    sub_menu: SubMenu,
}

impl Default for HelpMenu {
    fn default() -> Self {
        HelpMenu::new(no_game_specific_help)
    }
}

fn view(slot: usize) -> HelpView {
    match slot {
        1 => HelpView::Controls,
        2 => HelpView::SpecificControls,
        3 => HelpView::Misc,
        _ => HelpView::Misc,
    }
}

fn print_view(help_view: &HelpView) {
    match help_view {
        HelpView::Controls => pnp::println!(color = ACCENT, "基本操作"),
        HelpView::SpecificControls => pnp::println!(color = ACCENT, "游戏专用操作"),
        HelpView::Misc => pnp::println!(color = ACCENT, "游戏与版本"),
    }
}

impl HelpMenu {
    pub fn new(specific_help: fn() -> ()) -> Self {
        Self {
            specific_help,
            sub_menu: SubMenu::new(1, 3),
        }
    }

    pub fn update_and_draw(&mut self, is_locked: bool) {
        let help_view = view(self.sub_menu.update_headless(is_locked));
        print_view(&help_view);
        pnp::println!("方向键上/下翻页");
        pnp::println!("");

        match help_view {
            HelpView::Controls => draw_controls_help(),
            HelpView::SpecificControls => (self.specific_help)(),
            HelpView::Misc => draw_misc_help(),
        }
    }
}
