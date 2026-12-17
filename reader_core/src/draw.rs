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
pub const HINT: u32 = 0xbac7d1;

pub fn draw_keys(locked: bool, keys: &str) {
    pnp::println_impl(if locked { "X+Y解锁" } else { keys }, HINT);
}

pub fn label_value(label: &str, value: impl core::fmt::Display) {
    pnp::pair(label, ACCENT, value, SEED_COLOR);
}

#[derive(Clone, Copy)]
pub struct Header {
    pub label: &'static str,
    pub locked: bool,
}

impl Header {
    pub fn title(self) {
        draw_keys(self.locked, "←返回 X+Y锁定");
        pnp::println_impl(self.label, ACCENT);
    }

    pub fn value(self, value: impl core::fmt::Display) {
        draw_keys(self.locked, "←返回 X+Y锁定");
        label_value(self.label, value);
    }

    pub fn pokemon(self, slot: Option<usize>, species: &str) {
        if let Some(n) = slot {
            draw_keys(self.locked, "←返回 ↑↓选位 X+Y锁定");
            label_value(self.label, format_args!("[{n}]  {species}"));
        } else {
            self.value(format_args!("   {species}"));
        }
    }
}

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
        let iv = $iv;
        pnp::println!(
            color = get_iv_color(iv),
            "{} {}  {:>2}       {:>3}",
            $name,
            nature_stat_str($nature_stat, $stat),
            iv,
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
            LoadedTitle::S => pnp::println!(color = SEED_COLOR, " 宝可梦 太阳"),
            LoadedTitle::M => pnp::println!(color = SEED_COLOR, " 宝可梦 月亮"),
            LoadedTitle::Us => pnp::println!(color = SEED_COLOR, " 宝可梦 究极之日"),
            LoadedTitle::Um => pnp::println!(color = SEED_COLOR, " 宝可梦 究极之月"),
            LoadedTitle::X => pnp::println!(color = SEED_COLOR, " 宝可梦 X"),
            LoadedTitle::Y => pnp::println!(color = SEED_COLOR, " 宝可梦 Y"),
            LoadedTitle::Or => pnp::println!(color = SEED_COLOR, " 宝可梦 欧米伽红宝石"),
            LoadedTitle::As => pnp::println!(color = SEED_COLOR, " 宝可梦 阿尔法蓝宝石"),
            LoadedTitle::Transporter => pnp::println!(color = SEED_COLOR, " 宝可梦传送"),
            LoadedTitle::CrystalEn
            | LoadedTitle::CrystalDe
            | LoadedTitle::CrystalFr
            | LoadedTitle::CrystalEs
            | LoadedTitle::CrystalIt => {
                pnp::println!(color = SEED_COLOR, " 宝可梦 水晶版")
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

fn draw_identity(pkx: &impl Pkx) {
    pnp::println!(
        color = get_shiny_color(pkx.is_shiny()),
        "性格 {}    {}",
        nature_name(pkx.nature_t()),
        shiny_type(pkx)
    );
    pnp::println!("特性 ({}) {}", pkx.ability_number_t(), zh_names::ability(pkx.ability()));
    pnp::println!("PID {:08X} PSV {:04}", pkx.pid(), pkx.psv());
}

pub fn draw_pkx_brief(pkx: &impl Pkx) {
    pnp::println_impl(zh_names::species(pkx.species()), SEED_COLOR);
    draw_identity(pkx);
    pnp::println!("觉醒力量 {}", hidden_power_name(pkx.hidden_power_t()));
    pnp::println!(
        "个体值 {}/{}/{}/{}/{}/{}",
        pkx.iv_hp(), pkx.iv_atk(), pkx.iv_def(), pkx.iv_spa(), pkx.iv_spd(), pkx.iv_spe()
    );
}

pub fn draw_pkx(header: Header, pkx: &impl Pkx, pkx_type: PkxType, slot: Option<usize>) {
    header.pokemon(slot, zh_names::species(pkx.species()));
    draw_identity(pkx);
    let power = hidden_power_name(pkx.hidden_power_t());
    match pkx_type {
        PkxType::Wild => {
            let pp = get_pp(pkx);
            pnp::println!(color = if pp > 1 { WHITE } else { RED }, "觉醒力量 {}  PP {}", power, pp);
        }
        PkxType::Tame => pnp::println!("觉醒力量 {} 亲密度 {}", power, pkx.current_friendship()),
    }

    let nature_stat = nature_stat(pkx.nature_t());
    pnp::println!(color = ACCENT, "能力   个体值    基础点数");
    print_stat!(pkx.iv_hp(), pkx.ev_hp(), Hp, &nature_stat, "HP ");
    print_stat!(pkx.iv_atk(), pkx.ev_atk(), Atk, &nature_stat, "攻击");
    print_stat!(pkx.iv_def(), pkx.ev_def(), Def, &nature_stat, "防御");
    print_stat!(pkx.iv_spa(), pkx.ev_spa(), SpA, &nature_stat, "特攻");
    print_stat!(pkx.iv_spd(), pkx.ev_spd(), SpD, &nature_stat, "特防");
    print_stat!(pkx.iv_spe(), pkx.ev_spe(), Spe, &nature_stat, "速度");
}

pub fn g6_pause_keys() -> &'static str {
    if pnp::g6_pause_mode() == Some(true) { "ZL+ZR" } else { "START+SELECT" }
}

pub fn draw_controls_help() {
    pnp::println!("START+↑ 显示/隐藏");
    pnp::println!("↑↓选择 →进入 ←返回");
    pnp::println!("X+Y 锁定/解锁菜单");
    let mode = pnp::g6_pause_mode();
    if mode == Some(true) {
        pnp::println!("ZL+ZR 暂停");
        pnp::println!("ZL/A 恢复  ZR 单步");
        if crate::gen6::seed_hook_installed() {
            pnp::println!("A+ZL 确认并恢复");
            pnp::println!("A+ZR 确认并单步");
        }
        pnp::println!("运行时 Y+↓ 切换为 START/SELECT");
    } else {
        pnp::println!("START+SELECT 暂停");
        pnp::println!("START/A 恢复");
        pnp::println!("SELECT 单步");
        if mode == Some(false) {
            pnp::println!("运行时 Y+↓ 切换为 ZL+ZR");
            if pnp::g6_z_unavailable() {
                pnp::println!(color = RED, "ZL+ZR 不可用");
            }
        }
    }
}

pub fn draw_misc_help() {
    pnp::println!(color = ACCENT, "PokeReader");
    draw_version();
    pnp::println!("");
    pnp::println!(color = ACCENT, "当前游戏");
    print_title();
    pnp::println!("");
    pnp::println!(color = ACCENT, "乱数资料");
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
