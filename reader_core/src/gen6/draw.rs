use super::{
    reader::{Daycare, Gen6Reader},
    rng::Gen6Rng,
};
use crate::{
    draw::{g6_pause_keys, label_value, yes_no, Header, ACCENT, HINT, SEED_COLOR},
    pnp, seed_menu,
    utils::{format_egg_parent, is_daycare_masuda_method},
};

pub use crate::draw::{PkxType, draw_pkx};

pub fn draw_tinymt(reader: &Gen6Reader, rng: &Gen6Rng) {
    let tinymt = rng.tinymt();
    let tinymt_state = tinymt.current_state();
    let tinymt_init_state = tinymt.rng().initial_state();
    let tinymt_seed = reader.tinymt_seed();

    pnp::println!("TinyMT u32 Seed {:08X}", tinymt_seed);
    pnp::println!("TinyMT 推进数 {}", tinymt.advances());
    pnp::println!("");
    pnp::println!(color = ACCENT, "TinyMT 初始状态");
    pnp::println!("[3]{:08X} [2]{:08X}", tinymt_init_state[3], tinymt_init_state[2]);
    pnp::println!("[1]{:08X} [0]{:08X}", tinymt_init_state[1], tinymt_init_state[0]);
    pnp::println!(color = ACCENT, "TinyMT 当前状态");
    pnp::println!("[3]{:08X} [2]{:08X}", tinymt_state[3], tinymt_state[2]);
    pnp::println!("[1]{:08X} [0]{:08X}", tinymt_state[1], tinymt_state[0]);
}

pub fn draw_mt(rng: &Gen6Rng) {
    let mt = rng.mt();
    pnp::println!(color = SEED_COLOR, "初始 Seed {:08X}", mt.init_seed());
    pnp::println!("当前状态 {:08X}", mt.current_state());
    pnp::println!("MT 推进数 {}", mt.advances());
}

pub fn draw_rng(header: Header, reader: &Gen6Reader, rng: &Gen6Rng) {
    let keys = if header.locked { "X+Y解锁 " } else { "←返回 X+Y锁定 " };
    pnp::pair(keys, HINT, g6_pause_keys(), SEED_COLOR);
    if let Some(frame) = crate::time_lock::last_y_confirm_frame() {
        if let Some(press) = crate::time_lock::last_y_press_frame() {
            label_value(header.label, format_args!(" A帧 {press} Seed帧 {frame}"));
        } else {
            label_value(header.label, format_args!(" Seed帧 {frame}"));
        }
    } else {
        pnp::println_impl(header.label, ACCENT);
    }
    draw_mt(rng);
    draw_tinymt(reader, rng);
    pnp::println!("Seed 哈希 {:08X}", rng.seed_hash());
    pnp::println!("存档参数 {:08X}", reader.seed_save_variable());
    pnp::println!("TSV {}  TRV {:X}", reader.tsv(), reader.trv());
}

pub fn draw_seed_rng(keys: &mut seed_menu::Shortcuts, locked: bool, reader: &Gen6Reader, rng: &Gen6Rng) {
    let game = seed_menu::Game::Gen6 {
        initial_seed: rng.mt().init_seed(),
        save_variable: reader.seed_save_variable(),
    };
    seed_menu::draw(keys, game, locked);
}

pub fn draw_daycare(header: Header, daycare: &Daycare) {
    let is_masuda_method = is_daycare_masuda_method(&daycare.parent1, &daycare.parent2);

    header.value(format_args!("    有蛋 {}", yes_no(daycare.is_egg_ready)));
    pnp::println!("{}", format_egg_parent(1, &daycare.parent1));
    pnp::println!("{}", format_egg_parent(2, &daycare.parent2));
    pnp::println!("");
    pnp::println!("蛋 Seed [1] {:08X}", daycare.egg_seed[0]);
    pnp::println!("蛋 Seed [0] {:08X}", daycare.egg_seed[1]);
    pnp::println!("");
    let color = if is_masuda_method { crate::draw::GREEN } else { crate::draw::WHITE };
    pnp::println!(color = color, "异国 {}", yes_no(is_masuda_method));
}

pub fn draw_radar(header: Header, reader: &Gen6Reader, rng: &Gen6Rng) {
    let chain_count = reader.radar_chain();
    header.value(format_args!("  连锁次数 {chain_count}"));
    pnp::println!("");
    draw_tinymt(reader, rng);
}

pub fn draw_dex_nav(reader: &Gen6Reader, rng: &Gen6Rng) {
    let step = reader.dex_nav_step();
    let chain = reader.dex_nav_chain();

    draw_mt(rng);
    pnp::println!("");
    draw_tinymt(reader, rng);
    pnp::println!("");
    pnp::pair(&alloc::format!("步数 {step}"), SEED_COLOR, format_args!("   连锁次数 {chain}"), crate::draw::WHITE);
}

const MIRAGE_SPOT_NAMES: [&str; 34] = [
    "无",
    "弓形岛",
    "绿岭市东",
    "124 号道路北",
    "114 号道路西",
    "水静市北",
    "132 号道路南",
    "105 号道路西",
    "109 号道路南",
    "111 号道路北",
    "卡那兹市西",
    "茵郁市北",
    "暮水镇南",
    "107 号道路南",
    "124 号道路北",
    "132 号道路北",
    "129 号道路东南",
    "秋叶镇北",
    "104 号道路西",
    "134 号道路南",
    "124 号道路北",
    "武斗镇西",
    "暮水镇南",
    "132 号道路南",
    "113 号道路北",
    "浅滩洞穴东",
    "104 号道路西",
    "水静市北",
    "125 号道路东北",
    "131 号道路西",
    "绿岭市北",
    "129 号道路南",
    "129 号道路东南",
    "绿岭市东",
];

const MIRAGE_POKEMON: [&[&str]; 34] = [
    &["无"],
    &["克雷色利亚"],
    &["蔓藤怪", "向日种子", "魅力喵", "泡沫栗鼠"],
    &["蔓藤怪", "向日种子", "东施喵", "六尾"],
    &["蔓藤怪", "向日种子", "东施喵", "百合根娃娃"],
    &["蔓藤怪", "向日种子", "东施喵", "樱花儿"],
    &["向日种子", "百合根娃娃", "差不多娃娃"],
    &["佛烈托斯", "小福蛋"],
    &["差不多娃娃", "向日种子"],
    &["音箱蟀", "燃烧虫"],
    &["麻麻小鱼", "齿轮儿", "地幔岩", "隆隆石"],
    &["齿轮儿", "麻麻小鱼", "龙头地鼠", "大岩蛇"],
    &["麻麻小鱼", "死神棺", "呆呆兽"],
    &["未知图腾"],
    &["齿轮儿", "死神棺", "隆隆石", "地幔岩"],
    &["百变怪", "龙头地鼠", "麻麻小鱼"],
    &["麻麻小鱼", "大岩蛇", "隆隆石", "地幔岩"],
    &["呆呆兽", "麻麻小鱼"],
    &["摩鲁蛾", "天然鸟", "雷电斑马", "达摩狒狒"],
    &["摩鲁蛾", "天然鸟", "雷电斑马", "沙铃仙人掌"],
    &["摩鲁蛾", "天然鸟", "雷电斑马", "猫老大"],
    &["摩鲁蛾", "天然鸟", "雷电斑马", "蔓藤怪"],
    &["差不多娃娃", "天然鸟"],
    &["食梦梦", "百变怪"],
    &["达摩狒狒", "燃烧虫"],
    &["东施喵", "多边兽"],
    &["佛烈托斯", "顿甲", "音箱蟀", "惊角鹿"],
    &["佛烈托斯", "顿甲", "音箱蟀", "毛头小鹰"],
    &["佛烈托斯", "顿甲", "音箱蟀", "秃鹰丫头"],
    &["顿甲", "音箱蟀", "麒麟奇"],
    &["鸭嘴宝宝", "达摩狒狒"],
    &["雷电斑马", "电击怪"],
    &["多边兽", "天然鸟", "食梦梦"],
    &["差不多娃娃", "小福蛋", "蔓藤怪"],
];

pub fn draw_mirage_spot(header: Header, reader: &Gen6Reader) {
    let id = reader.mirage_spot_id() as usize;
    let current_date = pnp::os_time().format("%Y-%m-%d");
    let last_save_date = reader.last_save_date().format("%Y-%m-%d");
    let mirage_spot_seed = reader.mirage_spot_seed();
    let Some(mirage_pokemon) = MIRAGE_POKEMON.get(id) else {
        header.value(format_args!("  未知 ({id})"));
        return;
    };

    header.value(format_args!("  {id}"));
    pnp::println!("地点 {}", MIRAGE_SPOT_NAMES[id]);
    for pokemon in mirage_pokemon.iter() {
        pnp::println!("- {}", pokemon);
    }
    pnp::println!("");
    pnp::println!(color = SEED_COLOR, "Seed {:08X}", mirage_spot_seed);
    pnp::println!("TID {}", reader.tid());
    pnp::println!("存档日期 {}", last_save_date);
    pnp::println!("当前日期 {}", current_date);
    pnp::println!("");
    pnp::println!("时间惩罚 {} 分钟", reader.time_penalty_hours());
}
