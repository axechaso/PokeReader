use crate::{
    draw::{draw_keys, g6_pause_keys, label_value, ACCENT, GREEN, HINT, MUTED_CYAN, RED, SEED_COLOR},
    pnp::{self, Button},
    time_lock::{self, SeedTimeAction as Action},
    utils::menu::Menu,
};
use core::fmt;
use time_lock_core::date::{DateField, DateTime};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Gen6 { initial_seed: u32, save_variable: u32 },
    Gen7,
}

// Left always follows menu navigation, including when a draft is open.
pub fn navigate<T: Copy + Eq>(menu: &Menu<T>, main: T, current: T, seed_rng: T) -> T {
    let next = menu.next_view(main, current);
    if current == seed_rng && next == main && time_lock::seed_time_editing() {
        time_lock::seed_time_editor(Some(Action::Cancel));
    }
    next
}

// The paused G6 redraw recognizes this exact prefix on the second row.
pub fn draw_timer() {
    label_value("计时帧 ", time_lock::y_seed_frame());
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
        draw_keys(menu_locked, "←返回 X+Y锁定");
        pnp::println!(color = ACCENT, "Seed 乱数");
        pnp::println!(color = RED, "时间锁定不可用");
        return;
    }
    let supported = match game {
        Game::Gen6 { .. } => crate::gen6::seed_hook_installed(),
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

    let timer = matches!(game, Game::Gen6 { .. }) && supported;
    draw_keys(menu_locked, if view.editing { "←放弃修改并返回 X+Y锁定" } else { "←返回 X+Y锁定" });
    if timer {
        draw_timer();
    }
    if view.editing {
        let (name, start, len) = field_span(view.field);
        label_value(if view.dirty { "修改时间*" } else { "修改时间 " }, format_args!("     当前项  {name}"));
        const PREFIX: &str = "启动时间 ";
        pnp::println!("{}{}", PREFIX, Seconds(view.target));
        pnp::highlight_digits(PREFIX.len() + start, len);
    } else {
        let status = match (supported, view.enabled) {
            (false, _) => "时间锁定不可用",
            (true, true) => "时间已锁定",
            (true, false) => "时间未锁定",
        };
        label_value("Seed 乱数", format_args!("      {status}"));
        pnp::println!(color = SEED_COLOR, "启动时间 {}", Seconds(view.target));
    }

    if let Game::Gen6 { initial_seed, save_variable } = game {
        pnp::println!(color = SEED_COLOR, "初始 Seed {:08X}", initial_seed);
        pnp::println!("存档参数 {:08X}", save_variable);
        // Diagnostic build: snapshot of the last title-only pause, not live
        // game RNG state. Show the result after entering the save.
        #[cfg(target_os = "horizon")]
        if !view.editing {
            extern "C" { fn y_seed_frame_diag_read(out: *mut u32); }
            let mut d = [0u32; 15];
            unsafe { y_seed_frame_diag_read(d.as_mut_ptr()) };
            if d[0] != 0 {
                pnp::println!("DBG P:{} S:{} T:{}", d[1], d[2], d[3]);
                pnp::println!("BUF:{} LAST:{} E:{}", d[4], d[5], d[6]);
                pnp::println!("STR:{} FMT:{} DRAW:{} PA:{:08X}", d[7], d[8], d[9], d[13]);
                pnp::println!("MAP:{} FLUSH:{} EMPTY:{} ALT:{}", d[10], d[11], d[12], d[14]);
            }
        }
    } else {
        let device = if pnp::is_citra() { "Citra" } else { "实机" };
        if let Some((start, profile)) = measured {
            pnp::println!("本次启动 {}", Seconds(start));
            pnp::println!("Tick   {:08X}", profile.tick);
            pnp::println!("Offset {} ms    {}", profile.offset_ms, device);
        } else {
            let status = if capture.is_some() { "启动偏移超出范围" } else { "等待读取 Tick 和 Offset" };
            pnp::println!("{}    {}", status, device);
        }
        let current = measured.map(|(_, p)| p);
        if let Some(profile) = view.profile.or(current) {
            if Some(profile) != current {
                pnp::println!(color = MUTED_CYAN, "已存 Tick   {:08X}", profile.tick);
                pnp::println!(color = MUTED_CYAN, "已存 Offset   {} ms", profile.offset_ms);
            }
            if view.enabled || view.editing {
                if let Ok(seed) = profile.initial_seed(view.target) {
                    pnp::println!(color = SEED_COLOR, "预期 Seed  {:08X}", seed);
                }
            }
        }
    }

    if !menu_locked {
        pnp::println!("");
        if view.editing {
            pnp::println!(color = HINT, "L/R 选项  ↑ +1  ↓ -1");
            pnp::println!(color = SEED_COLOR, "X -10     Y +10");
            pnp::println!(color = GREEN, "A 保存并锁定  B 取消修改");
        } else {
            match (supported, view.enabled) {
                (true, true) => pnp::println!("A 修改时间  X 取消时间锁定"),
                (true, false) => pnp::println!("A 修改时间"),
                (false, true) => pnp::println!("X 取消时间锁定"),
                _ => {}
            }
            if native && measured.is_some() && (!view.enabled || view.profile != measured.map(|(_, p)| p)) {
                pnp::println!(color = MUTED_CYAN, "Y 锁定本次 Tick 和 Offset");
            }
        }
        if matches!(game, Game::Gen6 { .. }) {
            pnp::println!(color = HINT, "Y+↓ 切换暂停键 {}", g6_pause_keys());
            if pnp::g6_z_unavailable() {
                pnp::println!(color = RED, "ZL+ZR 不可用");
            }
        }
    }
    if !view.message.is_empty() {
        let color = if view.message == "保存失败，请重试" { RED } else { SEED_COLOR };
        pnp::println_impl(view.message, color);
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
