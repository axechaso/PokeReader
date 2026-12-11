use super::title::{loaded_title, LoadedTitle};
use crate::crystal::CRYSTAL_CYAN;
use crate::pnp;
use crate::zh_names;
use crate::{GIT_HASH, VERSION};
use pkm_rs::{HiddenPower, Nature, Pkx, Shiny};

pub const WHITE: u32 = 0xffffff;
pub const GREEN: u32 = 0x91e5a2;
pub const RED: u32 = 0xffa3a3;
pub const MUTED_CYAN: u32 = 0x82e5de;
pub const ACCENT: u32 = 0x9bdfff;
pub const SEED_COLOR: u32 = 0xffd787;

pub fn yes_no(value: bool) -> &'static str {
    if value {
        "是"
    } else {
        "否"
    }
}

fn get_shiny_color(is_shiny: bool) -> u32 {
    match is_shiny {
        true => GREEN,
        false => WHITE,
    }
}

fn get_iv_color(iv: u8) -> u32 {
    match iv {
        30 | 31 => GREEN,
        0 | 1 => RED,
        _ => WHITE,
    }
}

#[derive(PartialEq, Eq)]
enum Stat {
    Hp,
    Atk,
    Def,
    SpA,
    SpD,
    Spe,
}
use Stat::*;

#[derive(PartialEq, Eq)]
pub enum PkxType {
    Wild,
    Tame,
}

struct NatureStat {
    increase: Stat,
    decrease: Stat,
}

impl From<(Stat, Stat)> for NatureStat {
    fn from((increase, decrease): (Stat, Stat)) -> Self {
        Self { increase, decrease }
    }
}

fn nature_stat(nature: Nature) -> NatureStat {
    match nature {
        Nature::Hardy => (Atk, Atk),
        Nature::Lonely => (Atk, Def),
        Nature::Brave => (Atk, Spe),
        Nature::Adamant => (Atk, SpA),
        Nature::Naughty => (Atk, SpD),
        Nature::Bold => (Def, Atk),
        Nature::Docile => (Def, Def),
        Nature::Relaxed => (Def, Spe),
        Nature::Impish => (Def, SpA),
        Nature::Lax => (Def, SpD),
        Nature::Timid => (Spe, Atk),
        Nature::Hasty => (Spe, Def),
        Nature::Serious => (Spe, Spe),
        Nature::Jolly => (Spe, SpA),
        Nature::Naive => (Spe, SpD),
        Nature::Modest => (SpA, Atk),
        Nature::Mild => (SpA, Def),
        Nature::Quiet => (SpA, Spe),
        Nature::Bashful => (SpA, SpA),
        Nature::Rash => (SpA, SpD),
        Nature::Calm => (SpD, Atk),
        Nature::Gentle => (SpD, Def),
        Nature::Sassy => (SpD, Spe),
        Nature::Careful => (SpD, SpA),
        Nature::Quirky => (SpD, SpD),
    }
    .into()
}

fn nature_name(nature: Nature) -> &'static str {
    match nature {
        Nature::Hardy => "勤奋",
        Nature::Lonely => "怕寂寞",
        Nature::Brave => "勇敢",
        Nature::Adamant => "固执",
        Nature::Naughty => "顽皮",
        Nature::Bold => "大胆",
        Nature::Docile => "坦率",
        Nature::Relaxed => "悠闲",
        Nature::Impish => "淘气",
        Nature::Lax => "乐天",
        Nature::Timid => "胆小",
        Nature::Hasty => "急躁",
        Nature::Serious => "认真",
        Nature::Jolly => "爽朗",
        Nature::Naive => "天真",
        Nature::Modest => "内敛",
        Nature::Mild => "慢吞吞",
        Nature::Quiet => "冷静",
        Nature::Bashful => "害羞",
        Nature::Rash => "马虎",
        Nature::Calm => "温和",
        Nature::Gentle => "温顺",
        Nature::Sassy => "自大",
        Nature::Careful => "慎重",
        Nature::Quirky => "浮躁",
    }
}

fn hidden_power_name(kind: HiddenPower) -> &'static str {
    match kind {
        HiddenPower::Fighting => "格斗",
        HiddenPower::Flying => "飞行",
        HiddenPower::Poison => "毒",
        HiddenPower::Ground => "地面",
        HiddenPower::Rock => "岩石",
        HiddenPower::Bug => "虫",
        HiddenPower::Ghost => "幽灵",
        HiddenPower::Steel => "钢",
        HiddenPower::Fire => "火",
        HiddenPower::Water => "水",
        HiddenPower::Grass => "草",
        HiddenPower::Electric => "电",
        HiddenPower::Psychic => "超能力",
        HiddenPower::Ice => "冰",
        HiddenPower::Dragon => "龙",
        HiddenPower::Dark => "恶",
        HiddenPower::Invalid => "未知",
    }
}

fn nature_stat_str(nature_stat: &NatureStat, stat: Stat) -> &'static str {
    if nature_stat.increase == stat && nature_stat.decrease == stat {
        return " ";
    }
    if nature_stat.increase == stat {
        return "+";
    }
    if nature_stat.decrease == stat {
        return "-";
    }

    " "
}

pub fn get_pp(pkx: &impl Pkx) -> u32 {
    pkx.move1_pp() as u32 + pkx.move2_pp() as u32 + pkx.move3_pp() as u32 + pkx.move4_pp() as u32
}

macro_rules! print_stat {
    ($iv:expr, $ev:expr, $stat:expr, $nature_stat:expr, $name:expr) => {
        pnp::println!(
            color = get_iv_color($iv),
            "{} IV {:>2}{} EV {}",
            $name,
            $iv,
            nature_stat_str($nature_stat, $stat),
            $ev
        );
    };
}

pub fn print_pp(pp: u32) {
    pnp::println!(color = if pp > 1 { WHITE } else { RED }, "剩余 PP {}", pp);
}

pub fn print_title() {
    match loaded_title() {
        Ok(title) => match title {
            LoadedTitle::S => pnp::println!(color = 0xffc785, " 宝可梦 太阳"),
            LoadedTitle::M => pnp::println!(color = 0xcbb0ff, " 宝可梦 月亮"),
            LoadedTitle::Us => pnp::println!(color = 0xffac80, " 宝可梦 究极之日"),
            LoadedTitle::Um => pnp::println!(color = 0xd8b1ed, " 宝可梦 究极之月"),
            LoadedTitle::X => pnp::println!(color = ACCENT, " 宝可梦 X"),
            LoadedTitle::Y => pnp::println!(color = 0xffa4bc, " 宝可梦 Y"),
            LoadedTitle::Or => pnp::println!(color = 0xff9d96, " 宝可梦 欧米伽红宝石"),
            LoadedTitle::As => pnp::println!(color = 0xa0beff, " 宝可梦 阿尔法蓝宝石"),
            LoadedTitle::Transporter => pnp::println!(color = 0xe5eea0, " 宝可梦传送"),
            LoadedTitle::CrystalEn
            | LoadedTitle::CrystalDe
            | LoadedTitle::CrystalFr
            | LoadedTitle::CrystalEs
            | LoadedTitle::CrystalIt => {
                pnp::println!(color = ACCENT, " 宝可梦 水晶版")
            }
        },
        Err(_error) => {
            pnp::println!(color = RED, "未知游戏")
        }
    }
}

pub fn shiny_type(pkx: &impl Pkx) -> &'static str {
    match pkx.shiny_type() {
        Some(Shiny::Star) => "星闪",
        Some(Shiny::Square) => "方闪",
        None => "非异色",
    }
}

pub fn draw_pkx_brief(pkx: &impl Pkx) {
    let species = zh_names::species(pkx.species());
    let ability = zh_names::ability(pkx.ability());

    let shiny_type = shiny_type(pkx);
    let shiny_color = get_shiny_color(pkx.is_shiny());
    let iv_hp = pkx.iv_hp();
    let iv_atk = pkx.iv_atk();
    let iv_def = pkx.iv_def();
    let iv_spa = pkx.iv_spa();
    let iv_spd = pkx.iv_spd();
    let iv_spe = pkx.iv_spe();

    let nature = pkx.nature_t();

    pnp::println!("{} {}", nature_name(nature), species);
    pnp::println!("特性 ({}) {}", pkx.ability_number_t(), ability);
    pnp::println!("PID: {:08X}", pkx.pid());
    pnp::println!(color = shiny_color, "PSV: {:04}, {}", pkx.psv(), shiny_type);
    pnp::println!("觉醒属性 {}", hidden_power_name(pkx.hidden_power_t()));
    pnp::println!(
        "IVs: {}/{}/{}/{}/{}/{}",
        iv_hp,
        iv_atk,
        iv_def,
        iv_spa,
        iv_spd,
        iv_spe
    );
}

pub fn draw_pkx(pkx: &impl Pkx, pkx_type: PkxType) {
    let species = zh_names::species(pkx.species());
    let ability = zh_names::ability(pkx.ability());

    let shiny_type = shiny_type(pkx);
    let shiny_color = get_shiny_color(pkx.is_shiny());
    let iv_hp = pkx.iv_hp();
    let iv_atk = pkx.iv_atk();
    let iv_def = pkx.iv_def();
    let iv_spa = pkx.iv_spa();
    let iv_spd = pkx.iv_spd();
    let iv_spe = pkx.iv_spe();

    let ev_hp = pkx.ev_hp();
    let ev_atk = pkx.ev_atk();
    let ev_def = pkx.ev_def();
    let ev_spa = pkx.ev_spa();
    let ev_spd = pkx.ev_spd();
    let ev_spe = pkx.ev_spe();

    let nature = pkx.nature_t();
    let nature_stat = nature_stat(nature);

    pnp::println!("{} {}", nature_name(nature), species);
    pnp::println!("特性 ({}) {}", pkx.ability_number_t(), ability);
    pnp::println!("PID: {:08X}", pkx.pid());
    pnp::println!(color = shiny_color, "PSV: {:04}, {}", pkx.psv(), shiny_type);
    if pkx_type == PkxType::Tame {
        // Friendship will always be zero for wild pokemon and does not fit
        pnp::println!("亲密度 {}", pkx.current_friendship());
    }
    pnp::println!("");
    pnp::println!("觉醒属性 {}", hidden_power_name(pkx.hidden_power_t()));
    if pkx_type == PkxType::Wild {
        // PP does not matter for Party/Box view as you can just summary
        print_pp(get_pp(pkx));
    }
    print_stat!(iv_hp, ev_hp, Hp, &nature_stat, "HP ");
    print_stat!(iv_atk, ev_atk, Atk, &nature_stat, "攻击");
    print_stat!(iv_def, ev_def, Def, &nature_stat, "防御");
    print_stat!(iv_spa, ev_spa, SpA, &nature_stat, "特攻");
    print_stat!(iv_spd, ev_spd, SpD, &nature_stat, "特防");
    print_stat!(iv_spe, ev_spe, Spe, &nature_stat, "速度");
}

pub fn draw_controls_help() {
    pnp::println!("START+上 显示/隐藏");
    let mode = pnp::g6_pause_mode();
    if mode == Some(true) {
        pnp::println!("L+R 暂停");
        pnp::println!("L 恢复  R 单步");
        if crate::gen6::y_seed_hook_installed() {
            pnp::println!("A+L 确认并恢复");
            pnp::println!("A+R 确认并单步");
        }
        pnp::println!("Y+下 切换为 START/SELECT");
    } else {
        pnp::println!("START+SELECT 暂停");
        pnp::println!("START/A 恢复");
        pnp::println!("SELECT 单步");
        if mode == Some(false) {
            pnp::println!("Y+下 切换为 L/R");
        }
    }
    pnp::println!("");
}

pub fn draw_misc_help() {
    pnp::println!(color = ACCENT, "PokeReader");
    draw_version();
    pnp::println!("");
    pnp::println!("当前游戏");
    print_title();
    pnp::println!("");
    pnp::println!("乱数资料");
    pnp::println!(color = MUTED_CYAN, " PokemonRNG.com");
    match loaded_title() {
        Ok(LoadedTitle::CrystalEn)
        | Ok(LoadedTitle::CrystalEs)
        | Ok(LoadedTitle::CrystalDe)
        | Ok(LoadedTitle::CrystalFr)
        | Ok(LoadedTitle::CrystalIt) => pnp::println!(color = CRYSTAL_CYAN, " discord.gg/d8JuAvg"),
        _ => pnp::println!(color = MUTED_CYAN, " discord.gg/d8JuAvg"),
    }
}

pub fn draw_version() {
    pnp::println!(" 版本 {} {}", VERSION, GIT_HASH.trim_end());
}

pub fn draw_header<T: Eq>(main_menu: T, current_view: T, is_locked: bool) {
    if is_locked {
        pnp::println!("X+Y 解锁");
    } else if current_view == main_menu {
        pnp::println!("按右进入  X+Y 锁定");
    } else {
        pnp::println!("按左返回  X+Y 锁定");
    }

    if crate::gen6::y_seed_hook_installed() && pnp::g6_pause_mode() == Some(true) {
        pnp::println!(color = ACCENT, "计时帧 {}", crate::time_lock::y_seed_frame());
    } else {
        pnp::println!("");
    }
}
