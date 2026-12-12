use crate::zh_names;
use alloc::{format, string::String};
use pkm_rs::{GenderRatio, Language, Pkx};

pub fn is_masuda_method(parent1: &impl Pkx, parent2: &impl Pkx) -> bool {
    parent1.language_t() != parent2.language_t()
        && parent1.language_t() != Language::Invalid
        && parent2.language_t() != Language::Invalid
}

pub fn is_daycare_masuda_method(parent1: &Option<impl Pkx>, parent2: &Option<impl Pkx>) -> bool {
    match (parent1, parent2) {
        (Some(inner1), Some(inner2)) => is_masuda_method(inner1, inner2),
        (_, _) => false,
    }
}

pub fn format_egg_parent(parent_num: u8, parent: &Option<impl Pkx>) -> String {
    let Some(parent) = parent else {
        return format!("亲本 {} 空", parent_num);
    };
    let ratio = match parent.gender_ratio() {
        GenderRatio::Genderless => "无性别",
        GenderRatio::MaleOnly => "仅雄性",
        GenderRatio::FemaleOnly => "仅雌性",
        GenderRatio::OneToSeven => "1:7",
        GenderRatio::OneToThree => "1:3",
        GenderRatio::OneToOne => "1:1",
        GenderRatio::ThreeToOne => "3:1",
        GenderRatio::SevenToOne => "7:1",
    };
    format!(
        "亲本 {} {} {}",
        parent_num,
        zh_names::species(parent.species()),
        ratio
    )
}
