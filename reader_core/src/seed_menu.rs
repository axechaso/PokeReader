use crate::{
    draw::{draw_header, ACCENT, GREEN, MUTED_CYAN, RED, SEED_COLOR, WHITE},
    pnp::{self, Button},
    time_lock::{self, SeedTimeAction as Action},
    utils::menu::Menu,
};
use core::fmt;
use time_lock_core::date::{DateField, DateTime};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Gen6,
    Gen7,
}

// Left always follows menu navigation, including when a draft is open.
pub fn navigate<T: Copy + Eq>(menu: &Menu<T>, main: T, current: T, seed_rng: T, locked: bool) -> T {
    let next = menu.next_view(main, current);
    if current == seed_rng && next == main && time_lock::seed_time_editing() {
        time_lock::seed_time_editor(Some(Action::Cancel));
    }
    if next != seed_rng && next != main && !locked {
        pnp::println!(color = ACCENT, "{}    ← 返回   X+Y 锁定菜单", menu.label(next));
    } else if next != seed_rng {
        draw_header(main, next, locked);
        if next == main && crate::gen6::show_main_timer() {
            draw_timer();
        }
    }
    next
}

// The paused G6 redraw recognizes this exact prefix on the second row.
fn draw_timer() {
    pnp::println!(color = ACCENT, "计时帧 {}", time_lock::y_seed_frame());
}

struct Seconds(DateTime);

impl fmt::Display for Seconds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let t = self.0;
        write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            t.year, t.month, t.day, t.hour, t.minute, t.second
        )
    }
}

fn edit_action(released: Option<Button>) -> Option<Action> {
    match released {
        Some(Button::X) => return Some(Action::Adjust(-10)),
        Some(Button::Y) => return Some(Action::Adjust(10)),
        Some(Button::Ddown) => return Some(Action::Adjust(-1)),
        _ => {}
    }
    [
        (Button::L, Action::PreviousField),
        (Button::R, Action::NextField),
        (Button::Dup, Action::Adjust(1)),
        (Button::A, Action::Save),
        (Button::B, Action::Cancel),
    ]
    .into_iter()
    .find_map(|(key, action)| pnp::is_just_pressed(key).then_some(action))
}

// Delay the individual keys of X+Y and Gen 6 Y+Down until release.
// Once a chord is detected, neither key may trigger a single-key action.
#[derive(Default)]
pub struct Shortcuts(Option<Button>);

impl Shortcuts {
    fn released(&mut self, locked: bool) -> Option<Button> {
        let pressed = [Button::X, Button::Y, Button::Ddown]
            .into_iter()
            .find(|&key| pnp::is_just_pressed(key));
        self.update(pnp::current_buttons(), pressed, locked)
    }

    fn update(&mut self, held: u32, pressed: Option<Button>, locked: bool) -> Option<Button> {
        if locked {
            self.0 = None;
        } else if held == 0 {
            return self.0.take();
        } else if self.0.map_or(true, |key| held != key) {
            self.0 = pressed.filter(|&key| held == key);
        }
        None
    }
}

pub fn draw(keys: &mut Shortcuts, game: Game, menu_locked: bool) {
    pnp::set_print_max_len(40);
    if !time_lock::ensure_platform_ready() {
        pnp::println!(color = ACCENT, "Seed 乱数    ← 返回   X+Y 锁定菜单");
        pnp::println!(color = RED, "时间锁定不可用");
        return;
    }
    let supported = match game {
        Game::Gen6 => crate::gen6::seed_hook_installed(),
        Game::Gen7 => crate::gen7::seed_hook_installed(),
    };
    let capture = (game == Game::Gen7)
        .then(time_lock::last_gen7_seed_capture)
        .flatten();
    let measured = capture.and_then(|c| c.profile(pnp::game_start_ms()));
    let native = capture.is_some_and(|c| c.locked_offset_ms.is_none());
    let view = time_lock::seed_time_editor(None);
    let released = keys.released(menu_locked);
    let action = if menu_locked {
        None
    } else if view.editing {
        edit_action(released)
    } else if supported && pnp::is_just_pressed(Button::A) {
        Some(Action::Begin)
    } else if view.enabled && released == Some(Button::X) {
        Some(Action::Unlock)
    } else if native && released == Some(Button::Y) {
        measured.map(|(start, profile)| Action::Capture(start, profile))
    } else {
        None
    };
    let view = action.map_or(view, |a| time_lock::seed_time_editor(Some(a)));

    let shoulder = game == Game::Gen6 && pnp::g6_pause_mode() == Some(true);
    let timer = game == Game::Gen6 && supported;
    if view.editing {
        let (name, start, len) = field_span(view.field);
        pnp::println!(color = ACCENT, "修改时间{}          当前项  {}", if view.dirty { "*" } else { " " }, name);
        if timer {
            draw_timer();
        }
        const PREFIX: &str = "启动时间   ";
        pnp::println!("{}{}", PREFIX, Seconds(view.target));
        pnp::highlight_digits(PREFIX.len() + start, len);
    } else {
        let status = match (supported, view.enabled) {
            (false, _) => "时间锁定不可用",
            (true, true) => "时间已锁定",
            (true, false) => "时间未锁定",
        };
        pnp::println!(color = ACCENT, "Seed 乱数             {}", status);
        if timer {
            draw_timer();
        }
        pnp::println!(color = SEED_COLOR, "启动时间   {}", Seconds(view.target));
    }

    if game == Game::Gen7 {
        let device = if pnp::is_citra() { "Citra" } else { "实机" };
        if let Some((start, profile)) = measured {
            pnp::println!("本次启动   {}", Seconds(start));
            pnp::println!("Tick     {:08X}", profile.tick);
            pnp::println!("Offset   {} ms         {}", profile.offset_ms, device);
        } else {
            let status = if capture.is_some() { "启动偏移超出范围" } else { "等待读取 Tick 和 Offset" };
            pnp::println!("{}    {}", status, device);
        }
        let current = measured.map(|(_, p)| p);
        if let Some(profile) = view.profile.or(current) {
            if Some(profile) != current {
                pnp::println!(color = MUTED_CYAN, "已存 Tick     {:08X}", profile.tick);
                pnp::println!(color = MUTED_CYAN, "已存 Offset   {} ms", profile.offset_ms);
            }
            if view.enabled || view.editing {
                if let Ok(seed) = profile.initial_seed(view.target) {
                    pnp::println!(color = SEED_COLOR, "预期 Seed  {:08X}", seed);
                }
            }
        }
    }

    pnp::println!("");
    if menu_locked {
        pnp::println!(color = ACCENT, "X+Y 解锁菜单");
    } else {
        if view.editing {
            pnp::println!(color = ACCENT, "L/R 切换项目     ↑ +1   ↓ -1");
            pnp::println!(color = SEED_COLOR, "X -10           Y +10");
            pnp::println!(color = GREEN, "A 保存并锁定      B 取消修改");
        } else {
            match (supported, view.enabled) {
                (true, true) => pnp::println!("A 修改时间       X 取消时间锁定"),
                (true, false) => pnp::println!("A 修改时间"),
                (false, true) => pnp::println!("X 取消时间锁定"),
                _ => {}
            }
            if native && measured.is_some() && (!view.enabled || view.profile != measured.map(|(_, p)| p)) {
                pnp::println!(color = MUTED_CYAN, "Y 锁定本次 Tick 和 Offset");
            }
        }
        if game == Game::Gen6 {
            let mode = if shoulder { "L+R" } else { "START+SELECT" };
            pnp::println!(color = ACCENT, "Y+↓ 切换暂停键    {}", mode);
        }
        let hint = if view.editing { "← 放弃修改并返回主菜单" } else { "← 返回   X+Y 锁定菜单" };
        pnp::println!(color = WHITE, "{}", hint);
    }
    if !view.message.is_empty() {
        pnp::println!(color = SEED_COLOR, "{}", view.message);
    }
}

// Byte offsets within the fixed-width YYYY-MM-DD HH:MM:SS string.
fn field_span(field: DateField) -> (&'static str, usize, usize) {
    match field {
        DateField::Year => ("年", 0, 4),
        DateField::Month => ("月", 5, 2),
        DateField::Day => ("日", 8, 2),
        DateField::Hour => ("时", 11, 2),
        DateField::Minute => ("分", 14, 2),
        DateField::Second => ("秒", 17, 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_highlights_only_the_selected_digits() {
        use DateField::*;
        let value = alloc::format!("{}", Seconds(DateTime::parse("2024-03-25T14:56:07").unwrap()));
        for (field, text) in [(Year, "2024"), (Month, "03"), (Day, "25"), (Hour, "14"), (Minute, "56"), (Second, "07")] {
            let (_, start, len) = field_span(field);
            assert_eq!(&value[start..start + len], text);
        }
    }

    #[test]
    fn edit_keys_fire_once_on_release() {
        let mut keys = Shortcuts::default();
        for (key, expected) in [(Button::X, -10), (Button::Y, 10), (Button::Ddown, -1)] {
            assert_eq!(keys.update(key.into(), Some(key), false), None);
            assert_eq!(keys.update(key.into(), None, false), None);
            let released = keys.update(0, None, false);
            assert!(matches!(edit_action(released), Some(Action::Adjust(n)) if n == expected));
            assert_eq!(keys.update(0, None, false), None);
        }
    }

    #[test]
    fn chords_cancel_pending_actions_in_both_orders() {
        use Button::*;
        let mut keys = Shortcuts::default();
        for (first, second, locked) in [(X, Y, true), (Y, X, true), (Y, Ddown, false), (Ddown, Y, false)] {
            assert_eq!(keys.update(first.into(), Some(first), false), None);
            assert_eq!(keys.update(first | second, None, locked), None);
            assert_eq!(keys.update(second.into(), None, locked), None);
            assert_eq!(keys.update(0, None, locked), None);
        }
    }
}
