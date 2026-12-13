use super::reader::Gen7Reader;
use crate::{
    draw::{yes_no, Header, SEED_COLOR},
    pnp,
    rng::{RngWrapper, Sfmt32, Sfmt64},
    utils::{format_egg_parent, is_daycare_masuda_method},
};

pub use crate::draw::{draw_pkx, draw_pkx_brief, get_pp, print_pp, PkxType, GREEN, RED, WHITE};

pub fn draw_rng(header: Header, reader: &Gen7Reader, rng: &RngWrapper<Sfmt64>) {
    let sfmt_state = rng.current_state();

    header.value(format_args!("  推进帧数 {}", rng.advances()));
    pnp::println!(color = SEED_COLOR, "初始 Seed {:08X}", rng.init_seed());
    pnp::println!("状态 [1] {:08X}", (sfmt_state & 0xffffffff) as u32);
    pnp::println!("状态 [0] {:08X}", (sfmt_state >> 32) as u32);
    pnp::println!("");
    pnp::println!("七代 TID {}", reader.g7tid());
    pnp::println!("TSV {}  TRV {:X}", reader.tsv(), reader.trv());
    pnp::println!("");
    pnp::println!("NPC 数量 {}", reader.npc_count());
}

pub fn draw_sos(header: Header, reader: &Gen7Reader, sos_rng: &mut RngWrapper<Sfmt32>, slot: u32, correction: u32) {
    let sos_seed = reader.sos_seed();
    let sos_state = reader.sos_state();
    let sos_chain_length = reader.sos_chain();

    sos_rng.reinit_if_needed(sos_seed);
    sos_rng.update_advances(sos_state);

    header.value(format_args!("  连锁次数 {sos_chain_length}"));
    pnp::println!(color = SEED_COLOR, "SOS Seed {:08X}", sos_rng.init_seed());
    pnp::println!("当前状态 {:08X}", sos_state);
    pnp::println!("推进数 {}", sos_rng.advances());
    pnp::println!("");
    if reader.orb_active() {
        pnp::println!(color = GREEN, "胆怯球已生效")
    } else {
        pnp::println!(color = RED, "胆怯球未生效");
    }
    pnp::println!("呼唤方 位置 {}", slot);
    print_pp(get_pp(&reader.sos_caller_pkm(slot)));
    pnp::println!("");
    pnp::println!("伙伴宝可梦 位置 {}", reader.ally_slot(slot, correction) + 1);
    draw_pkx_brief(&reader.sos_ally_pkm(slot, correction));
}

pub fn draw_daycare(header: Header, reader: &Gen7Reader) {
    let is_egg_ready = reader.is_egg_ready();
    let parent1 = reader.egg_parent_1();
    let parent2 = reader.egg_parent_2();
    let egg_seed = reader.egg_seed();
    let has_shiny_charm = reader.has_shiny_charm();
    let is_masuda_method = is_daycare_masuda_method(&parent1, &parent2);

    header.value(format_args!("    有蛋 {}", yes_no(is_egg_ready)));
    pnp::println!("{}", format_egg_parent(1, &parent1));
    pnp::println!("{}", format_egg_parent(2, &parent2));
    pnp::println!("");
    pnp::println!("蛋 Seed [3] {:08X}", egg_seed[3]);
    pnp::println!("蛋 Seed [2] {:08X}", egg_seed[2]);
    pnp::println!("蛋 Seed [1] {:08X}", egg_seed[1]);
    pnp::println!("蛋 Seed [0] {:08X}", egg_seed[0]);
    pnp::println!("");
    pnp::println!(
        color = if has_shiny_charm { GREEN } else { WHITE },
        "闪耀护符 {}",
        yes_no(has_shiny_charm)
    );
    pnp::println!(
        color = if is_masuda_method { GREEN } else { WHITE },
        "异国 {}",
        yes_no(is_masuda_method)
    );
}
