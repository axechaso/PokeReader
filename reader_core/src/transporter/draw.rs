use super::rng::TransporterRng;
use crate::draw::SEED_COLOR;
pub use crate::draw::{draw_header, draw_pkx, PkxType};
use crate::pnp;

pub fn draw_rng(rng: &TransporterRng) {
    let mt = rng.mt();
    pnp::println!(color = SEED_COLOR, "初始 seed {:08X}", mt.init_seed());
    pnp::println!("当前状态 {:08X}", mt.current_state());
    pnp::println!("MT 推进 {}", mt.advances());
}
