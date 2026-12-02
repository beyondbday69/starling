//! Ordered item families and the original 1.0.7 palettes.

use super::{
    super::color::{Argb, Gradient},
    ItemFacts,
};

#[derive(Debug)]
pub struct Family {
    pub id: &'static str,
    /// Original name used in a generated look's serialized name, not a UI label.
    pub name: &'static str,
    pub label_key: &'static str,
    exact: &'static [&'static str],
    words: &'static [&'static str],
    tags: &'static [&'static str],
    outline: [Argb; 3],
    glow: [Argb; 2],
}

macro_rules! family {
    ($id:literal, $name:literal, $exact:expr, $words:expr, $tags:expr,
        [$($outline:expr),+], [$($glow:expr),+]) => {
        Family {
            id: $id,
            name: $name,
            label_key: concat!("jacaranda.family.", $id),
            exact: &$exact,
            words: &$words,
            tags: &$tags,
            outline: [$(Argb($outline)),+],
            glow: [$(Argb($glow)),+],
        }
    };
}

impl Family {
    pub const ALL: &'static [Self] = &[
        family!(
            "star",
            "Star",
            [
                "minecraft:nether_star",
                "minecraft:beacon",
                "minecraft:end_crystal"
            ],
            ["nether_star", "star_"],
            [],
            [0xffff_ffff, 0xfff4_f0ff, 0xffd8_ccff],
            [0xffff_ffff, 0xffcf_c2ff]
        ),
        family!(
            "gold",
            "Gold",
            [
                "minecraft:totem_of_undying",
                "minecraft:enchanted_golden_apple",
                "minecraft:golden_apple",
                "minecraft:clock",
                "minecraft:bell",
                "minecraft:glistering_melon_slice",
                "minecraft:raw_gold"
            ],
            ["gold", "gilded", "totem"],
            [
                "c:ingots/gold",
                "c:nuggets/gold",
                "c:raw_materials/gold",
                "forge:ingots/gold",
                "forge:nuggets/gold",
                "minecraft:piglin_loved"
            ],
            [0xffff_f5c2, 0xffff_d866, 0xfff2_a81e],
            [0xffff_e08a, 0xfff2_9e1e]
        ),
        family!(
            "netherite",
            "Netherite",
            ["minecraft:ancient_debris"],
            ["netherite"],
            [],
            [0xffe2_d4ff, 0xff9c_84d9, 0xff54_426e],
            [0xffb8_9cff, 0xff5b_3f8f]
        ),
        family!(
            "diamond",
            "Diamond",
            [],
            ["diamond"],
            ["c:gems/diamond", "forge:gems/diamond"],
            [0xffe8_ffff, 0xff8f_f5f5, 0xff2f_c8d8],
            [0xffa8_fffb, 0xff27_b6c9]
        ),
        family!(
            "emerald",
            "Emerald",
            [],
            ["emerald"],
            ["c:gems/emerald", "forge:gems/emerald"],
            [0xffd2_ffe0, 0xff6b_f09a, 0xff17_b95a],
            [0xff8b_ffb2, 0xff19_b75c]
        ),
        family!(
            "amethyst",
            "Amethyst",
            ["minecraft:spyglass", "minecraft:tinted_glass"],
            ["amethyst"],
            ["c:gems/amethyst"],
            [0xfff5_e6ff, 0xffcb_9bff, 0xff8c_4fe0],
            [0xffd9_b0ff, 0xff8a_4cdb]
        ),
        family!(
            "ocean",
            "Ocean",
            [
                "minecraft:heart_of_the_sea",
                "minecraft:conduit",
                "minecraft:nautilus_shell",
                "minecraft:trident",
                "minecraft:sea_lantern"
            ],
            ["prismarine", "nautilus", "conduit", "turtle"],
            [],
            [0xffe0_fffa, 0xff7f_f0df, 0xff1f_b3a6],
            [0xff96_fff0, 0xff1c_a89c]
        ),
        family!(
            "ender",
            "Ender",
            [
                "minecraft:ender_pearl",
                "minecraft:ender_eye",
                "minecraft:elytra",
                "minecraft:dragon_egg",
                "minecraft:dragon_breath",
                "minecraft:dragon_head",
                "minecraft:chorus_fruit",
                "minecraft:end_rod",
                "minecraft:shulker_shell"
            ],
            ["ender", "dragon", "chorus", "shulker", "purpur"],
            [],
            [0xfffb_e6ff, 0xffe0_7cff, 0xff9b_2fd6],
            [0xfff0_a6ff, 0xff9a_2ccf]
        ),
        family!(
            "echo",
            "Echo",
            [
                "minecraft:echo_shard",
                "minecraft:recovery_compass",
                "minecraft:disc_fragment_5",
                "minecraft:music_disc_5"
            ],
            ["sculk", "echo"],
            [],
            [0xffd8_fffb, 0xff4f_e3d9, 0xff0e_7e86],
            [0xff5c_f2e6, 0xff0c_6e78]
        ),
        family!(
            "fire",
            "Fire",
            [
                "minecraft:blaze_rod",
                "minecraft:blaze_powder",
                "minecraft:fire_charge",
                "minecraft:magma_cream",
                "minecraft:lava_bucket",
                "minecraft:flint_and_steel"
            ],
            ["blaze", "magma", "fire", "flame", "lava", "inferno"],
            [],
            [0xffff_f0b3, 0xffff_a43a, 0xffe2_401c],
            [0xffff_b04d, 0xffd9_381a]
        ),
        family!(
            "redstone",
            "Redstone",
            [],
            ["redstone"],
            ["c:dusts/redstone"],
            [0xffff_d0cc, 0xffff_5a4d, 0xffc4_141e],
            [0xffff_7468, 0xffb5_121c]
        ),
        family!(
            "lapis",
            "Lapis",
            ["minecraft:enchanted_book", "minecraft:experience_bottle"],
            ["lapis"],
            ["c:gems/lapis"],
            [0xffdd_e6ff, 0xff7c_9cff, 0xff2f_4fd6],
            [0xff9d_b3ff, 0xff33_52d1]
        ),
        family!(
            "copper",
            "Copper",
            ["minecraft:lightning_rod"],
            ["copper"],
            ["c:ingots/copper"],
            [0xffff_e2d1, 0xfff2_a17a, 0xffc0_603a],
            [0xffff_b48c, 0xffb8_5a33]
        ),
        family!(
            "frost",
            "Frost",
            ["minecraft:powder_snow_bucket", "minecraft:snowball"],
            ["ice", "snow", "frost", "frozen", "glacial"],
            [],
            [0xffff_ffff, 0xffc6_edff, 0xff66_bfff],
            [0xffd9_f4ff, 0xff5c_b4f5]
        ),
        family!(
            "iron",
            "Iron",
            [
                "minecraft:shield",
                "minecraft:shears",
                "minecraft:compass",
                "minecraft:anvil"
            ],
            ["iron", "chainmail", "steel", "silver"],
            ["c:ingots/iron"],
            [0xffff_ffff, 0xffdd_e3ea, 0xff9b_a6b3],
            [0xfff2_f6fa, 0xff9a_a6b5]
        ),
        family!(
            "honey",
            "Honey",
            ["minecraft:honeycomb", "minecraft:honey_bottle"],
            ["honey", "bee"],
            [],
            [0xffff_f0b8, 0xffff_c23d, 0xffe0_8a12],
            [0xffff_d36b, 0xffd9_8714]
        ),
        family!(
            "nature",
            "Nature",
            [],
            ["verdant", "jade", "leafy"],
            [],
            [0xffe6_ffd6, 0xff9b_e36b, 0xff4a_9e2a],
            [0xffb5_f28c, 0xff46_8f28]
        ),
    ];

    pub fn by_id(id: &str) -> Option<&'static Self> {
        Self::ALL.iter().find(|family| family.id == id)
    }

    pub fn matches(&self, facts: &(impl ItemFacts + ?Sized)) -> bool {
        self.exact.contains(&facts.id())
            || self.words.iter().any(|word| has_word(facts.path(), word))
            || self.tags.iter().any(|tag| facts.has_tag(tag))
    }

    pub fn outline(&self) -> Gradient {
        Gradient::of(&self.outline)
    }

    pub fn glow(&self) -> Gradient {
        Gradient::of(&self.glow)
    }
}

/// A word starts at a path boundary; it need not end at one (`golden` matches `gold`).
fn has_word(path: &str, word: &str) -> bool {
    let path = path.as_bytes();
    std::iter::once(0)
        .chain(
            path.iter()
                .enumerate()
                .filter_map(|(index, &byte)| matches!(byte, b'_' | b'/').then_some(index + 1)),
        )
        .any(|start| {
            path.get(start..start + word.len())
                .is_some_and(|part| part.eq_ignore_ascii_case(word.as_bytes()))
        })
}
