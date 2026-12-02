//! The automatic color schemes used by rules and the style editor.

use super::super::{
    color::{Argb, Gradient},
    config::AutoSettings,
    style::{ColorAnimation, OutlineMode, Style},
};
use super::{Family, GLINT_RAINBOW, ItemFacts};

#[derive(Clone, Copy, Debug)]
pub enum Palette {
    RainbowGlint,
    Glint,
    Family(&'static Family),
    Rarity,
    Texture,
}

impl Palette {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::RainbowGlint => "jacaranda.palette.rainbow_glint",
            Self::Glint => "jacaranda.palette.glint",
            Self::Family(family) => family.label_key,
            Self::Rarity => "jacaranda.palette.rarity",
            Self::Texture => "jacaranda.palette.texture",
        }
    }

    /// The original serialized name; the UI can display `label_key` instead.
    fn saved_name(self) -> &'static str {
        match self {
            Self::RainbowGlint => "Rainbow glint",
            Self::Glint => "Glint color",
            Self::Family(family) => family.name,
            Self::Rarity => "Rarity",
            Self::Texture => "Texture",
        }
    }
}

pub struct AutoStyler;

impl AutoStyler {
    pub fn family_of(
        facts: &(impl ItemFacts + ?Sized),
        settings: &AutoSettings,
    ) -> Option<&'static Family> {
        Family::ALL.iter().find(|family| {
            settings
                .family_overrides
                .get(family.id)
                .is_none_or(|settings| settings.enabled)
                && family.matches(facts)
        })
    }

    pub fn look_for(
        facts: &(impl ItemFacts + ?Sized),
        base: &Style,
        settings: &AutoSettings,
    ) -> (Style, Palette) {
        let (outline, glow, palette) = Self::colors(facts, settings);
        let mut look = base.clone();
        look.name = format!("Automatic: {}", palette.saved_name());
        look.outline.colors = if look.outline.mode == OutlineMode::Solid && !outline.is_solid() {
            Gradient::solid(outline.sample(0.5))
        } else {
            outline
        };
        if matches!(palette, Palette::RainbowGlint) {
            look.outline.animation = ColorAnimation::Rainbow;
        } else if look.outline.animation == ColorAnimation::Rainbow {
            look.outline.animation = ColorAnimation::Shimmer;
        }
        look.halo.colors = Gradient::of(&[glow.first().lighten(0.4), glow.last()]);
        let particles = Gradient::of(&[Argb::WHITE, glow.first(), glow.last().with_alpha(0)]);
        for emitter in &mut look.particles.emitters {
            emitter.colors = particles.clone();
        }
        look.glow.colors = glow;
        look.light.match_look = true;
        look.fix();
        (look, palette)
    }

    fn colors(
        facts: &(impl ItemFacts + ?Sized),
        settings: &AutoSettings,
    ) -> (Gradient, Gradient, Palette) {
        match facts.glint_color() {
            GLINT_RAINBOW => {
                return (
                    Gradient::of(&[
                        Argb(0xffff_6b6b),
                        Argb(0xffff_d36b),
                        Argb(0xff7b_ff8a),
                        Argb(0xff6b_c8ff),
                        Argb(0xffc0_8bff),
                    ]),
                    Gradient::of(&[Argb(0xffff_9a9a), Argb(0xff9a_d8ff)]),
                    Palette::RainbowGlint,
                );
            }
            0 => {}
            tint => return tinted(Argb(tint), Palette::Glint),
        }
        if let Some(family) = Self::family_of(facts, settings) {
            let overrides = settings.family_overrides.get(family.id);
            let outline = overrides
                .and_then(|o| o.outline.clone())
                .unwrap_or_else(|| family.outline());
            let glow = overrides
                .and_then(|o| o.glow.clone())
                .unwrap_or_else(|| family.glow());
            (outline, glow, Palette::Family(family))
        } else if facts.rarity() > 0 {
            let colors = RARITY[facts.rarity().min(3) as usize - 1];
            (
                Gradient::of(&colors),
                Gradient::of(&colors[1..]),
                Palette::Rarity,
            )
        } else {
            let color = if settings.texture_palette {
                facts.palette_color()
            } else {
                0
            };
            let color = if color == 0 { 0xffb0_96ea } else { color };
            tinted(Argb(color), Palette::Texture)
        }
    }
}

const RARITY: [[Argb; 3]; 3] = [
    [Argb(0xffff_ffc0), Argb(0xffff_ff55), Argb(0xffd6_c21e)],
    [Argb(0xffd0_ffff), Argb(0xff55_ffff), Argb(0xff1f_b8c9)],
    [Argb(0xffff_d6ff), Argb(0xffff_55ff), Argb(0xffb5_2ed1)],
];

fn tinted(color: Argb, palette: Palette) -> (Gradient, Gradient, Palette) {
    let color = vivid(color);
    (
        Gradient::of(&[color.lighten(0.65), color.lighten(0.15), color.darken(0.2)]),
        Gradient::of(&[color.lighten(0.35), color.darken(0.15)]),
        palette,
    )
}

pub fn vivid(color: Argb) -> Argb {
    let [h, s, v] = color.to_hsv();
    let s = if s < 0.12 {
        s
    } else {
        (s * 1.15).clamp(0.45, 1.0)
    };
    Argb::from_hsv(h, s, v.max(0.85), 255)
}
