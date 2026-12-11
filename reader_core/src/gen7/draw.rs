use super::reader::Gen7Reader;
use crate::{
    pnp,
    rng::{RngWrapper, Sfmt32, Sfmt64},
    utils::{format_egg_parent, is_daycare_masuda_method},
};

pub use crate::draw::{draw_header, draw_pkx, draw_pkx_brief, get_pp, print_pp, PkxType, GREEN, RED, WHITE};

pub fn draw_rng(reader: &Gen7Reader, rng: &RngWrapper<Sfmt64>) {
    let sfmt_state = rng.current_state();

    pnp::println!("Seed:     {:08X}", rng.init_seed());
    pnp::println!("State[1]: {:08X}", (sfmt_state & 0xffffffff) as u32);
    pnp::println!("State[0]: {:08X}", (sfmt_state >> 32) as u32);
    pnp::println!("Advances: {}", rng.advances());
    pnp::println!("");
    pnp::println!("Gen7TID: {}", reader.g7tid());
    pnp::println!("TSV: {}, TRV: {:X}", reader.tsv(), reader.trv());
    pnp::println!("");
    pnp::println!("NPC count: {}", reader.npc_count());
}

pub fn draw_seed_inputs(is_locked: bool) {
    pnp::set_print_max_len(40);
    let Some(capture) = crate::time_lock::last_gen7_seed_capture() else {
        pnp::println!("No main seed captured");
        return;
    };
    let inputs = capture.used;
    let date = pnp::datetime_from_console_ms(inputs.calendar_ms);
    let applied = capture.locked_offset_ms.is_some();
    pnp::println!("Seed inputs: {}", if applied { "3DSTIMEFINDER" } else { "NATIVE" });
    pnp::println!("Seed ticks: {:016X}", inputs.ticks);
    pnp::println!("Hash time: {}", date.format("%Y-%m-%d %H:%M:%S%.3f"));
    let Some((start, profile)) = capture.profile(pnp::game_start_ms()) else {
        pnp::println!(color = RED, "Launch or offset out of range");
        return;
    };
    pnp::println!("Launch: {}", start);
    pnp::println!("");
    pnp::println!("3DSTimeFinder profile");
    pnp::println!("Tick {:08X}   Offset {} ms", profile.tick, profile.offset_ms);
    if applied {
        pnp::println!("Pair used for this seed");
    } else {
        if inputs.ticks > u64::from(u32::MAX) {
            pnp::println!("TimeFinder uses low 32 bits of Tick");
            pnp::println!("Native seed may differ");
        }
        if is_locked {
            pnp::println!("Inputs locked (X+Y to unlock)");
        } else {
            let save = pnp::is_just_pressed(pnp::Button::A);
            pnp::println!("{}", crate::time_lock::update_gen7_capture(start, profile, save));
        }
    }
    pnp::println!("");
    pnp::println!("On citra: {}", pnp::is_citra());
}

pub fn draw_sos(reader: &Gen7Reader, sos_rng: &mut RngWrapper<Sfmt32>, slot: u32, correction: u32) {
    let sos_seed = reader.sos_seed();
    let sos_state = reader.sos_state();
    let sos_chain_length = reader.sos_chain();

    sos_rng.reinit_if_needed(sos_seed);
    sos_rng.update_advances(sos_state);

    pnp::println!("SOS Seed: {:08X}", sos_rng.init_seed());
    pnp::println!("SOS Chain Length: {}", sos_chain_length);
    pnp::println!("SOS State: {:08X}", sos_state);
    pnp::println!("SOS Index: {}", sos_rng.advances());
    pnp::println!("");
    if reader.orb_active() {
        pnp::println!(color = GREEN, "Orb Active")
    } else {
        pnp::println!(color = RED, "Orb Not Active");
    }
    pnp::println!("Caller Slot: {}", slot);
    print_pp(get_pp(&reader.sos_caller_pkm(slot)));
    pnp::println!("");
    pnp::println!("Ally Data (Slot {}):", reader.ally_slot(slot, correction) + 1);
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
        "Egg Ready: {}",
        is_egg_ready
    );
    pnp::println!("{}", format_egg_parent(1, &parent1));
    pnp::println!("{}", format_egg_parent(2, &parent2));
    pnp::println!("");
    pnp::println!("Egg[3]: {:08X}", egg_seed[3]);
    pnp::println!("Egg[2]: {:08X}", egg_seed[2]);
    pnp::println!("Egg[1]: {:08X}", egg_seed[1]);
    pnp::println!("Egg[0]: {:08X}", egg_seed[0]);
    pnp::println!("");
    pnp::println!(
        color = if has_shiny_charm { GREEN } else { WHITE },
        "Shiny Charm: {}",
        has_shiny_charm
    );
    pnp::println!(
        color = if is_masuda_method { GREEN } else { WHITE },
        "Masuda Method: {}",
        is_masuda_method
    );
}
