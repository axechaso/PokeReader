use super::hook::{add_div_tracker, measured_div, rng_advance, sub_div_tracker};
use super::pk2::Pk2;
use super::reader::Gen2Reader;
use crate::draw::{yes_no, Header, SEED_COLOR};
use crate::pnp::{self, Button};
use crate::zh_names;

const WHITE: u32 = 0xffffff;
const GREEN: u32 = 0x91e5a2;
const RED: u32 = 0xffa3a3;
pub const CRYSTAL_CYAN: u32 = 0x9bdfff;

fn get_iv_color(iv: u8) -> u32 {
    match iv {
        15 => GREEN,
        0 => RED,
        _ => WHITE,
    }
}

fn get_shiny_color(is_shiny: bool) -> u32 {
    match is_shiny {
        true => GREEN,
        false => WHITE,
    }
}

pub fn draw_rng(reader: &Gen2Reader) {
    match add_div_tracker().index() {
        Some(index) => pnp::println!("ADIV 索引 {}", index),
        None => pnp::println!("正在查找 ADIV 索引"),
    };
    match sub_div_tracker().index() {
        Some(index) => pnp::println!("SDIV 索引 {}", index),
        None => pnp::println!("正在查找 SDIV 索引"),
    }
    pnp::println!("DIV {:04X}", measured_div());
    pnp::println!(color = SEED_COLOR, "当前状态 {:04X}", reader.rng_state());
    pnp::println!("推进 {}", rng_advance());
    pnp::println!("");
    pnp::println!("TID {}", reader.trainer_id());
}

pub fn draw_pkx(header: Header, slot: Option<usize>, pkx: &Pk2) {
    let species = if pkx.spec_index <= 251 {
        zh_names::species(u16::from(pkx.spec_index))
    } else {
        "未知"
    };
    header.pokemon(slot, species);
    pnp::println!(color = get_shiny_color(pkx.shiny), "异色 {}", yes_no(pkx.shiny));
    pnp::println!(
        "觉醒属性 {}  威力 {}",
        pkx.hidden_power_type,
        pkx.hidden_power_base
    );
    pnp::println!(color = get_iv_color(pkx.hp), "HP  DV {}", pkx.hp);
    pnp::println!(color = get_iv_color(pkx.atk), "攻击 DV {}", pkx.atk);
    pnp::println!(color = get_iv_color(pkx.def), "防御 DV {}", pkx.def);
    pnp::println!(color = get_iv_color(pkx.spc), "特殊 DV {}", pkx.spc);
    pnp::println!(color = get_iv_color(pkx.spe), "速度 DV {}", pkx.spe);
}

const DAYS: [&str; 7] = [
    "星期日",
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
];

pub fn draw_research(reader: &Gen2Reader, frame: usize) {
    let day = DAYS.get(reader.time_day() as usize).unwrap_or(&"未知");

    draw_rng(reader);
    pnp::println!("");
    pnp::println!(color = SEED_COLOR, "帧 {}", frame);
    pnp::println!("按住 A {}", yes_no(pnp::is_pressing(Button::A)));
    pnp::println!("夏令时 {}", yes_no(reader.dst()));
    pnp::println!("{}", day);
    pnp::println!(
        "游戏时钟 {}:{:02}:{:02}",
        reader.time_hours(),
        reader.time_minutes(),
        reader.time_seconds()
    );
    pnp::println!(
        "游玩时长 {}:{:02}:{:02}",
        reader.play_hours(),
        reader.play_minutes(),
        reader.play_seconds()
    );
}
