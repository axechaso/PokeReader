use super::sub_menu::SubMenu;
use crate::draw::{draw_controls_help, draw_keys, draw_misc_help, label_value, Header, GREEN, RED, WHITE};
use crate::pnp;

fn no_game_specific_help() {
    pnp::println!("本作没有其他按键说明");
}

enum HelpView {
    Controls,
    SpecificControls,
    Misc,
}

pub struct HelpMenu {
    specific_help: fn() -> (),
    sub_menu: SubMenu,
    export_result: Option<bool>,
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

fn page_name(help_view: &HelpView) -> &'static str {
    match help_view {
        HelpView::Controls => "基本按键",
        HelpView::SpecificControls => "本作按键",
        HelpView::Misc => "其他信息",
    }
}

impl HelpMenu {
    pub fn new(specific_help: fn() -> ()) -> Self {
        Self {
            specific_help,
            sub_menu: SubMenu::new(1, 3),
            export_result: None,
        }
    }

    pub fn update_and_draw(&mut self, header: Header) {
        let help_view = view(self.sub_menu.update_headless(header.locked));
        draw_keys(header.locked, "←返回 ↑↓换页 X+Y锁定");
        label_value(header.label, format_args!("  {}", page_name(&help_view)));
        pnp::println!("");

        match help_view {
            HelpView::Controls => draw_controls_help(),
            HelpView::SpecificControls => (self.specific_help)(),
            HelpView::Misc => {
                draw_misc_help();
                use crate::title::{loaded_title, LoadedTitle::*};
                if matches!(loaded_title(), Ok(X | Y | Or | As | S | M | Us | Um)) {
                    if !header.locked && pnp::is_just_pressed(pnp::Button::Y) {
                        self.export_result = Some(crate::time_lock::export_trace());
                    }
                    match self.export_result {
                        Some(true) => pnp::println_impl("已导出 Seed 日志", GREEN),
                        Some(false) => pnp::println_impl("导出失败，按 Y 重试", RED),
                        None if !header.locked => pnp::println_impl("Y 导出 Seed 日志", WHITE),
                        None => {}
                    }
                }
            }
        }
    }
}
