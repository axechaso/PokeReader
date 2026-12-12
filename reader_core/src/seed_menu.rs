use crate::{
    draw::{draw_header, draw_seed_frame},
    pnp::{self, Button},
    time_lock::{self, SeedTimeAction as Action},
    utils::menu::Menu,
};
use core::fmt;
use time_lock_core::{date::DateTime, gen7::Gen7Profile};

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
    if next != seed_rng {
        draw_header(main, next, locked);
    }
    next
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
        pnp::println!("Seed RNG   <- Back   X+Y: Lock menu");
        draw_seed_frame();
        pnp::println!("Time lock: Unavailable");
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

    if menu_locked {
        pnp::println!("Seed RNG   X+Y: Unlock menu");
    } else if view.editing {
        pnp::println!("Seed RNG   <- Discard & back");
    } else {
        pnp::println!("Seed RNG   <- Back   X+Y: Lock menu");
    }
    draw_seed_frame();
    pnp::println!(
        "Time lock: {}",
        match (supported, view.enabled) {
            (false, _) => "Unavailable",
            (true, true) => "On",
            (true, false) => "Off",
        }
    );
    pnp::println!(
        "Start time{}: {}",
        if view.dirty { "*" } else { "" },
        Seconds(view.target)
    );

    if game == Game::Gen7 {
        if let Some((start, profile)) = measured {
            pnp::println!("This launch: {}", Seconds(start));
            draw_profile("Tick", profile);
        } else {
            pnp::println!(
                "{}",
                if capture.is_some() {
                    "Launch offset out of range"
                } else {
                    "Waiting for seed inputs"
                }
            );
        }
        let current = measured.map(|(_, p)| p);
        if let Some(profile) = view.profile.or(current) {
            if Some(profile) != current {
                draw_profile("Saved", profile);
            }
            if view.enabled || view.editing {
                if let Ok(seed) = profile.initial_seed(view.target) {
                    pnp::println!("Expected seed: {:08X}", seed);
                }
            }
        }
        pnp::println!("On Citra: {}", pnp::is_citra());
    }

    if !menu_locked {
        if view.editing {
            pnp::println!("Field: {:?}", view.field);
            pnp::println!("L/R: Field   Up/Down: +1/-1");
            pnp::println!("X: -10   Y: +10");
            pnp::println!("A: Save & lock   B: Cancel");
        } else {
            if supported {
                pnp::println!("A: Edit time");
            }
            if view.enabled {
                pnp::println!("X: Unlock time");
            }
            if native && measured.is_some() && (!view.enabled || view.profile != measured.map(|(_, p)| p)) {
                pnp::println!("Y: Lock this Tick/Offset");
            }
        }
    }
    if game == Game::Gen6 {
        let mode = if pnp::g6_pause_mode() == Some(true) {
            "L+R"
        } else {
            "Start+Select"
        };
        pnp::println!("Y+Down: Switch pause (now {})", mode);
    }
    if !view.message.is_empty() {
        pnp::println!("{}", view.message);
    }
}

fn draw_profile(label: &str, profile: Gen7Profile) {
    pnp::println!(
        "{}: {:08X}  Offset: {} ms",
        label,
        profile.tick,
        profile.offset_ms
    );
}

#[cfg(test)]
mod tests {
    use super::*;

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
