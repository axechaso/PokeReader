use super::reader::Gen7Reader;
use crate::{
    draw::{yes_no, SEED_COLOR},
    pnp,
    rng::{RngWrapper, Sfmt32, Sfmt64},
    utils::{format_egg_parent, is_daycare_masuda_method},
};

pub use crate::draw::{draw_header, draw_pkx, draw_pkx_brief, get_pp, print_pp, PkxType, GREEN, RED, WHITE};

pub fn draw_rng(reader: &Gen7Reader, rng: &RngWrapper<Sfmt64>) {
    let sfmt_state = rng.current_state();

    pnp::println!(color = SEED_COLOR, "初始 seed {:08X}", rng.init_seed());
    pnp::println!("状态[1] {:08X}", (sfmt_state & 0xffffffff) as u32);
    pnp::println!("状态[0] {:08X}", (sfmt_state >> 32) as u32);
    pnp::println!("推进 {}", rng.advances());
    pnp::println!("");
    pnp::println!("七代 TID {}", reader.g7tid());
    pnp::println!("TSV: {}, TRV: {:X}", reader.tsv(), reader.trv());
    pnp::println!("");
    pnp::println!("NPC 数量 {}", reader.npc_count());
}

pub fn draw_citra_info(reader: &Gen7Reader) {
    let main_rng_seed_context = reader.main_rng_seed_context();
    let datetime = main_rng_seed_context.game_start;
    pnp::println!("seed ticks {:08X}", main_rng_seed_context.ticks);
    pnp::println!("启动日期 {}", datetime.format("%Y-%m-%d"));
    pnp::println!("启动时间 {}", datetime.format("%H:%M:%S"));
    pnp::println!("时间偏移 {} ms", main_rng_seed_context.time_offset_ms);
    pnp::println!("");
    pnp::println!("Citra {}", yes_no(pnp::is_citra()));
}

pub fn draw_sos(reader: &Gen7Reader, sos_rng: &mut RngWrapper<Sfmt32>, slot: u32, correction: u32) {
    let sos_seed = reader.sos_seed();
    let sos_state = reader.sos_state();
    let sos_chain_length = reader.sos_chain();

    sos_rng.reinit_if_needed(sos_seed);
    sos_rng.update_advances(sos_state);

    pnp::println!(color = SEED_COLOR, "SOS seed {:08X}", sos_rng.init_seed());
    pnp::println!("SOS 连锁次数 {}", sos_chain_length);
    pnp::println!("SOS 状态 {:08X}", sos_state);
    pnp::println!("SOS 索引 {}", sos_rng.advances());
    pnp::println!("");
    if reader.orb_active() {
        pnp::println!(color = GREEN, "胆怯球已生效")
    } else {
        pnp::println!(color = RED, "胆怯球未生效");
    }
    pnp::println!("呼叫者位置 {}", slot);
    print_pp(get_pp(&reader.sos_caller_pkm(slot)));
    pnp::println!("");
    pnp::println!("援军位置 {}", reader.ally_slot(slot, correction) + 1);
    draw_pkx_brief(&reader.sos_ally_pkm(slot, correction));
}

pub fn draw_daycare(reader: &Gen7Reader) {
    let is_egg_ready = reader.is_egg_ready();
    let parent1 = reader.egg_parent_1();
    let parent2 = reader.egg_parent_2();
    let egg_seed = reader.egg_seed();
    let has_shiny_charm = reader.has_shiny_charm();
    let is_masuda_method = is_daycare_masuda_method(&parent1, &parent2);

    pnp::println!(
        color = if is_egg_ready { GREEN } else { WHITE },
        "有蛋 {}",
        yes_no(is_egg_ready)
    );
    pnp::println!("{}", format_egg_parent(1, &parent1));
    pnp::println!("{}", format_egg_parent(2, &parent2));
    pnp::println!("");
    pnp::println!("蛋 seed[3] {:08X}", egg_seed[3]);
    pnp::println!("蛋 seed[2] {:08X}", egg_seed[2]);
    pnp::println!("蛋 seed[1] {:08X}", egg_seed[1]);
    pnp::println!("蛋 seed[0] {:08X}", egg_seed[0]);
    pnp::println!("");
    pnp::println!(
        color = if has_shiny_charm { GREEN } else { WHITE },
        "闪耀护符 {}",
        yes_no(has_shiny_charm)
    );
    pnp::println!(
        color = if is_masuda_method { GREEN } else { WHITE },
        "异语种孵蛋 {}",
        yes_no(is_masuda_method)
    );
}
