use crate::{
    draw::{draw_keys, Header, SEED_COLOR, WHITE},
    pnp,
    pnp::Button,
    utils::CircularCounter,
};

pub struct MenuOption<Value> {
    label: &'static str,
    value: Value,
}

impl<Value> MenuOption<Value> {
    pub const fn new(value: Value, label: &'static str) -> Self {
        Self { value, label }
    }
}

pub struct Menu<Value: 'static + Copy> {
    is_locked: bool,
    counter: CircularCounter,
    options: &'static [MenuOption<Value>],
}

impl<Value: Copy> Menu<Value> {
    pub fn new(options: &'static [MenuOption<Value>]) -> Self {
        Self {
            is_locked: false,
            counter: CircularCounter::new(1, options.len()),
            options,
        }
    }

    fn value(&self) -> Value {
        let index = self.counter.value() - 1;
        self.options[index].value
    }

    pub fn next_view(&self, main_menu: Value, current_view: Value) -> Value {
        match (self.is_locked, current_view) {
            (false, _main_menu) if pnp::is_just_pressed(Button::Dright) => self.value(),
            (false, _) if pnp::is_just_pressed(Button::Dleft) => main_menu,
            (_, _) => current_view,
        }
    }

    pub fn header(&self, value: Value) -> Header
    where
        Value: Eq,
    {
        Header {
            label: self.options.iter().find(|o| o.value == value).map_or("", |o| o.label),
            locked: self.is_locked,
        }
    }

    pub fn draw(&self) {
        draw_keys(self.is_locked, "↑↓选择 →进入 X+Y锁定");
        if crate::gen6::show_main_timer() {
            crate::seed_menu::draw_timer();
        }
        for (index, option) in self.options.iter().enumerate() {
            let (cursor, color) = if self.counter.value() == index + 1 {
                (">", SEED_COLOR)
            } else {
                (" ", WHITE)
            };
            pnp::println!(color = color, "{} {}", cursor, option.label);
        }
    }

    pub fn update_view(&mut self) {
        if self.is_locked {
            return;
        }

        if pnp::is_just_pressed(Button::Dup) {
            self.counter.decrement();
        } else if pnp::is_just_pressed(Button::Ddown) {
            self.counter.increment();
        }
    }

    pub fn update_lock(&mut self) -> bool {
        if pnp::is_just_pressed(Button::X | Button::Y) {
            self.is_locked = !self.is_locked;
        }
        self.is_locked
    }
}
