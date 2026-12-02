//! Names understood by Jacaranda's colored-glint item facts.

use super::GLINT_RAINBOW;

pub fn of_name(name: &str) -> u32 {
    let (_, path) = name.split_once(':').unwrap_or(("", name));
    if path.eq_ignore_ascii_case("rainbow") {
        GLINT_RAINBOW
    } else {
        DYES.iter()
            .find(|(dye, _)| path.eq_ignore_ascii_case(dye))
            .map_or(0, |(_, color)| *color)
    }
}

const DYES: [(&str, u32); 16] = [
    ("white", 0xfff9_fffe),
    ("orange", 0xfff9_801d),
    ("magenta", 0xffc7_4ebd),
    ("light_blue", 0xff3a_b3da),
    ("yellow", 0xfffe_d83d),
    ("lime", 0xff80_c71f),
    ("pink", 0xfff3_8baa),
    ("gray", 0xff47_4f52),
    ("light_gray", 0xff9d_9d97),
    ("cyan", 0xff16_9c9c),
    ("purple", 0xff89_32b8),
    ("blue", 0xff3c_44aa),
    ("brown", 0xff83_5432),
    ("green", 0xff5e_7c16),
    ("red", 0xffb0_2e26),
    ("black", 0xff1d_1d21),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rune_names_ignore_case_and_namespace_without_inventing_a_color() {
        assert_eq!(of_name("mod:Light_Blue"), 0xff3a_b3da);
        assert_eq!(of_name("RAINBOW"), 1);
        assert_eq!(of_name("minecraft:unknown"), 0);
    }
}
