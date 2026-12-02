use super::super::color::{Argb, Blend, Gradient};
use super::super::format::choices;
use super::{Trail, TrailMotion, TrailShape};

choices! {
    TrailPreset, Jacaranda, "trail_preset";
    Jacaranda => ("JACARANDA", "jacaranda"),
    Inferno => ("INFERNO", "inferno"),
    Frostbite => ("FROSTBITE", "frostbite"),
    Storm => ("STORM", "storm"),
    Arcane => ("ARCANE", "arcane"),
    Starlight => ("STARLIGHT", "starlight"),
    Shadow => ("SHADOW", "shadow"),
    EightBit => ("EIGHT_BIT", "eight_bit"),
    Blossom => ("BLOSSOM", "blossom"),
    Sweetheart => ("SWEETHEART", "sweetheart"),
}

struct Recipe {
    shape: TrailShape,
    particle: &'static str,
    amount: f32,
    colors: &'static [Argb],
}

impl TrailPreset {
    const fn recipe(self) -> Recipe {
        use TrailShape::*;
        let (shape, particle, amount, colors): (_, _, _, &[Argb]) = match self {
            Self::Jacaranda => (
                Arc,
                "jacaranda:petal,jacaranda:petal,jacaranda:sparkle",
                1.0,
                &[],
            ),
            Self::Inferno => (
                Flame,
                "jacaranda:ember,jacaranda:ember,jacaranda:spark",
                1.4,
                &[
                    Argb(0xffff_f4b8),
                    Argb(0xffff_a43a),
                    Argb(0xffe8_461c),
                    Argb(0xff7a_1408),
                ],
            ),
            Self::Frostbite => (
                Frost,
                "jacaranda:snowflake,jacaranda:snowflake,jacaranda:twinkle",
                1.0,
                &[Argb::WHITE, Argb(0xffc4_ecff), Argb(0xff5c_b8ff)],
            ),
            Self::Storm => (
                Lightning,
                "jacaranda:spark,jacaranda:spark,jacaranda:twinkle",
                1.1,
                &[Argb::WHITE, Argb(0xffb8_e1ff), Argb(0xff6a_7cff)],
            ),
            Self::Arcane => (
                Runes,
                "jacaranda:glyph,jacaranda:glyph,jacaranda:twinkle",
                0.9,
                &[Argb(0xfff0_ddff), Argb(0xffb1_6bff), Argb(0xff5a_1fb8)],
            ),
            Self::Starlight => (
                Stardust,
                "jacaranda:twinkle,jacaranda:twinkle,jacaranda:star",
                1.2,
                &[
                    Argb::WHITE,
                    Argb(0xff6f_86ff),
                    Argb(0xff2b_35b8),
                    Argb(0xff0d_1240),
                ],
            ),
            Self::Shadow => (
                Smoke,
                "jacaranda:dot,jacaranda:dot,jacaranda:ember",
                1.2,
                &[Argb(0xff4a_3a66), Argb(0xff24_1a33), Argb(0xff0b_0710)],
            ),
            Self::EightBit => (Pixel, "jacaranda:pixel", 1.0, &[]),
            Self::Blossom => (
                Arc,
                "jacaranda:blossom,jacaranda:blossom,jacaranda:petal",
                1.1,
                &[Argb(0xffff_e8f3), Argb(0xffff_a8d2), Argb(0xffe0_609e)],
            ),
            Self::Sweetheart => (
                Arc,
                "jacaranda:heart,jacaranda:heart,jacaranda:sparkle",
                0.9,
                &[Argb(0xffff_e0ea), Argb(0xffff_6f9a), Argb(0xffc2_185b)],
            ),
        };
        Recipe {
            shape,
            particle,
            amount,
            colors,
        }
    }

    pub fn apply(self, trail: &mut Trail) {
        let recipe = self.recipe();
        trail.shape = recipe.shape;
        trail.particle = recipe.particle.into();
        trail.particle_amount = recipe.amount;
        trail.motion = TrailMotion::Auto;
        trail.look_colors = recipe.colors.is_empty();
        if !trail.look_colors {
            trail.colors = Gradient::of(recipe.colors);
        }
        trail.tracer = !matches!(recipe.shape, TrailShape::Smoke | TrailShape::Pixel);
    }

    pub fn matches(self, trail: &Trail) -> bool {
        let r = self.recipe();
        if trail.shape != r.shape
            || trail.particle != r.particle
            || trail.motion != TrailMotion::Auto
            || (trail.particle_amount - r.amount).abs() > 0.001
        {
            return false;
        }
        if r.colors.is_empty() {
            return trail.look_colors;
        }
        let stops = trail.colors.stops();
        !trail.look_colors
            && trail.colors.blend() == Blend::Oklab
            && stops.len() == r.colors.len()
            && stops
                .iter()
                .zip(r.colors)
                .enumerate()
                .all(|(i, (stop, &color))| {
                    let at = i as f32 / (r.colors.len() - 1) as f32;
                    stop.at.to_bits() == at.to_bits() && stop.color == color
                })
    }

    pub fn of(trail: &Trail) -> Option<Self> {
        Self::VALUES.iter().copied().find(|p| p.matches(trail))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_replace_effect_settings_and_keep_trail_geometry() {
        let mut trail = Trail {
            length: 0.8,
            width: 0.5,
            ..Trail::default()
        };
        for &preset in TrailPreset::VALUES {
            preset.apply(&mut trail);
            assert_eq!(TrailPreset::of(&trail), Some(preset));
            assert_eq!((trail.length, trail.width), (0.8, 0.5));
            trail.particle_amount += 0.01;
            assert_eq!(TrailPreset::of(&trail), None);
        }
        TrailPreset::Shadow.apply(&mut trail);
        assert!(!trail.tracer);
        assert_eq!(trail.colors.first(), Argb(0xff4a_3a66));
        TrailPreset::EightBit.apply(&mut trail);
        assert!(trail.look_colors);
        assert!(!trail.tracer);
    }
}
