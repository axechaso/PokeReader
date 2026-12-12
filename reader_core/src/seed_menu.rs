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

// The editor owns left/right until the user saves or cancels.
pub fn navigate<T: Copy + Eq>(menu: &Menu<T>, main: T, current: T, seed_rng: T, locked: bool) -> T {
    let next = if current == seed_rng && time_lock::seed_time_editing() {
        current
    } else {
        menu.next_view(main, current)
    };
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

fn edit_action() -> Option<Action> {
    [
        (Button::L, Action::PreviousField),
        (Button::R, Action::NextField),
        (Button::Dup, Action::Adjust(1)),
        (Button::Ddown, Action::Adjust(-1)),
        (Button::Dleft, Action::Adjust(-10)),
        (Button::Dright, Action::Adjust(10)),
        (Button::A, Action::Save),
        (Button::B, Action::Cancel),
    ]
    .into_iter()
    .find_map(|(key, action)| pnp::is_just_pressed(key).then_some(action))
}

// X and Y also form the menu-lock chord. Commit an individual key only
// on release, and cancel it if a second button joins the press.
#[derive(Default)]
pub struct Shortcuts(Option<Button>);

impl Shortcuts {
    fn released(&mut self, locked: bool, editing: bool) -> Option<Button> {
        if locked || editing {
            self.0 = None;
        } else if let Some(key) = self.0 {
            if !pnp::is_pressing(0xfffu32) {
                return self.0.take();
            }
            if pnp::is_pressing(0xfff ^ u32::from(key)) {
                self.0 = None;
            }
        } else {
            self.0 = [Button::X, Button::Y]
                .into_iter()
                .find(|&key| pnp::is_just_pressed(key));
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
    let released = keys.released(menu_locked, view.editing);
    let action = if menu_locked {
        None
    } else if view.editing {
        edit_action()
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
        pnp::println!("Seed RNG   B: Cancel edit");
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
            pnp::println!("Left/Right: -10/+10   A: Save & lock");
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
