use serde::{Deserialize, Deserializer, Serialize};

use super::super::{
    color::{Argb, Gradient},
    format::{clamp, list_without_nulls, null_default},
};
use super::{
    ColorAnimation, EmitShape, Falloff, GlintMode, GlyphAlphabet, GlyphMotion, GradientAxis,
    HaloShape, OutlineMode, Space, TrailMotion, TrailShape,
};

const LILAC: Argb = Argb(0xffb0_96ea);
const PALE_LILAC: Argb = Argb(0xffe6_dcfa);
const SPARKLE: &str = "jacaranda:sparkle";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Style {
    #[serde(deserialize_with = "untitled_if_null")]
    pub name: String,
    pub shade_item: bool,
    pub fullbright_item: bool,
    #[serde(deserialize_with = "null_default")]
    pub outline: Outline,
    #[serde(deserialize_with = "null_default")]
    pub glow: Glow,
    #[serde(deserialize_with = "null_default")]
    pub halo: Halo,
    #[serde(deserialize_with = "null_default")]
    pub glyphs: Glyphs,
    #[serde(deserialize_with = "null_default")]
    pub particles: Particles,
    #[serde(deserialize_with = "null_default")]
    pub light: Light,
    #[serde(deserialize_with = "null_default")]
    pub glint: Glint,
    #[serde(deserialize_with = "null_default")]
    pub trail: Trail,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            name: Self::DEFAULT_NAME.into(),
            shade_item: true,
            fullbright_item: false,
            outline: Outline::default(),
            glow: Glow::default(),
            halo: Halo::default(),
            glyphs: Glyphs::default(),
            particles: Particles::default(),
            light: Light::default(),
            glint: Glint::default(),
            trail: Trail::default(),
        }
    }
}

impl Style {
    // A persisted name, not a display string; the UI can translate the unchanged default.
    pub const DEFAULT_NAME: &str = "Untitled";
    pub const GLINT_SATURATION: f32 = 0.65;

    pub fn trail_colors(&self) -> &Gradient {
        if !self.trail.look_colors {
            &self.trail.colors
        } else if self.glow.enabled {
            &self.glow.colors
        } else {
            &self.outline.colors
        }
    }

    pub fn copy(&self) -> Self {
        let mut copy = self.clone();
        copy.fix();
        copy
    }

    pub fn fix(&mut self) {
        self.trail.fix();
        self.glint.colors.normalize();
        self.outline.fix();
        self.glow.fix();
        self.halo.fix();
        self.glyphs.fix();
        for emitter in &mut self.particles.emitters {
            emitter.fix();
        }
        self.light.fix();
    }

    pub fn draws_nothing(&self) -> bool {
        !self.outline.enabled
            && !self.glow.enabled
            && !self.halo.enabled
            && !self.glyphs.enabled
            && (!self.particles.enabled || self.particles.emitters.is_empty())
            && !self.light.enabled
            && self.shade_item
            && !self.fullbright_item
    }

    pub fn glint_tint(&self) -> Argb {
        if self.glint.mode != GlintMode::Tinted {
            return Argb::TRANSPARENT;
        }
        let gradient = if self.glint.match_outline {
            &self.outline.colors
        } else {
            &self.glint.colors
        };
        let [hue, saturation, _] = gradient.sample(0.5).to_hsv();
        if saturation < 0.04 {
            Argb::TRANSPARENT
        } else {
            Argb::from_hsv(hue, saturation.max(Self::GLINT_SATURATION), 1.0, 255)
        }
    }

    pub fn light_color(&self) -> Argb {
        if !self.light.match_look {
            self.light.color
        } else if self.outline.enabled {
            self.outline.colors.sample(0.5)
        } else if self.glow.enabled {
            self.glow.colors.first()
        } else if self.halo.enabled {
            self.halo.colors.first()
        } else {
            self.light.color
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Outline {
    pub enabled: bool,
    pub mode: OutlineMode,
    pub width: f32,
    pub depth: f32,
    pub opacity: f32,
    #[serde(deserialize_with = "lilac_gradient")]
    pub colors: Gradient,
    pub axis: GradientAxis,
    pub animation: ColorAnimation,
    pub speed: f32,
    pub glint: bool,
    pub emissive: bool,
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: OutlineMode::Solid,
            width: 0.35,
            depth: 1.0,
            opacity: 1.0,
            colors: Gradient::solid(LILAC),
            axis: GradientAxis::Vertical,
            animation: ColorAnimation::None,
            speed: 1.0,
            glint: false,
            emissive: true,
        }
    }
}

impl Outline {
    pub const MAX_WIDTH: f32 = 1.5;

    fn fix(&mut self) {
        self.width = clamp(self.width, 0.1, Self::MAX_WIDTH);
        self.depth = clamp(self.depth, 0.0, 2.0);
        self.opacity = clamp(self.opacity, 0.0, 1.0);
        self.colors.normalize();
        self.speed = clamp(self.speed, 0.0, 8.0);
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Glow {
    pub enabled: bool,
    pub radius: f32,
    pub intensity: f32,
    pub falloff: Falloff,
    #[serde(deserialize_with = "lilac_gradient")]
    pub colors: Gradient,
    pub animation: ColorAnimation,
    pub speed: f32,
    pub pulse: f32,
    pub pulse_speed: f32,
    pub quality: i32,
}

impl Default for Glow {
    fn default() -> Self {
        Self {
            enabled: true,
            radius: 2.5,
            intensity: 0.6,
            falloff: Falloff::Smooth,
            colors: Gradient::of(&[Argb(0xffc9_b3f5), Argb(0xff8e_6fd1)]),
            animation: ColorAnimation::None,
            speed: 1.0,
            pulse: 0.0,
            pulse_speed: 1.0,
            quality: 3,
        }
    }
}

impl Glow {
    fn fix(&mut self) {
        self.radius = clamp(self.radius, 0.5, 8.0);
        self.intensity = clamp(self.intensity, 0.0, 3.0);
        self.colors.normalize();
        self.speed = clamp(self.speed, 0.0, 8.0);
        self.pulse = clamp(self.pulse, 0.0, 1.0);
        self.pulse_speed = clamp(self.pulse_speed, 0.0, 8.0);
        self.quality = self.quality.clamp(1, 6);
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Halo {
    pub enabled: bool,
    pub shape: HaloShape,
    #[serde(deserialize_with = "null_default")]
    pub custom: String,
    pub size: f32,
    pub intensity: f32,
    pub falloff: Falloff,
    #[serde(deserialize_with = "pale_lilac_gradient")]
    pub colors: Gradient,
    pub animation: ColorAnimation,
    pub speed: f32,
    pub spin: f32,
    pub rays: i32,
    pub thickness: f32,
    pub pulse: f32,
    pub pulse_speed: f32,
}

impl Default for Halo {
    fn default() -> Self {
        Self {
            enabled: false,
            shape: HaloShape::Soft,
            custom: String::new(),
            size: 1.6,
            intensity: 0.6,
            falloff: Falloff::Smooth,
            colors: Gradient::of(&[PALE_LILAC, Argb(0xff96_77dd)]),
            animation: ColorAnimation::None,
            speed: 1.0,
            spin: 0.05,
            rays: 8,
            thickness: 0.25,
            pulse: 0.15,
            pulse_speed: 0.8,
        }
    }
}

impl Halo {
    fn fix(&mut self) {
        self.size = clamp(self.size, 0.25, 6.0);
        self.intensity = clamp(self.intensity, 0.0, 3.0);
        self.colors.normalize();
        self.speed = clamp(self.speed, 0.0, 8.0);
        self.spin = clamp(self.spin, -4.0, 4.0);
        self.rays = self.rays.clamp(2, 32);
        self.thickness = clamp(self.thickness, 0.05, 1.0);
        self.pulse = clamp(self.pulse, 0.0, 1.0);
        self.pulse_speed = clamp(self.pulse_speed, 0.0, 8.0);
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Glyphs {
    pub enabled: bool,
    pub alphabet: GlyphAlphabet,
    pub motion: GlyphMotion,
    pub space: Space,
    pub count: i32,
    pub size: f32,
    pub radius: f32,
    pub speed: f32,
    pub opacity: f32,
    #[serde(deserialize_with = "white_gradient")]
    pub colors: Gradient,
    pub additive: bool,
}

impl Default for Glyphs {
    fn default() -> Self {
        Self {
            enabled: false,
            alphabet: GlyphAlphabet::Enchanting,
            motion: GlyphMotion::Rise,
            space: Space::Attached,
            count: 6,
            size: 1.0,
            radius: 0.75,
            speed: 1.0,
            opacity: 0.85,
            colors: Gradient::solid(Argb::WHITE),
            additive: true,
        }
    }
}

impl Glyphs {
    fn fix(&mut self) {
        self.count = self.count.clamp(1, 32);
        self.size = clamp(self.size, 0.25, 4.0);
        self.radius = clamp(self.radius, 0.2, 3.0);
        self.speed = clamp(self.speed, 0.0, 8.0);
        self.opacity = clamp(self.opacity, 0.0, 1.0);
        self.colors.normalize();
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Particles {
    pub enabled: bool,
    #[serde(deserialize_with = "list_without_nulls")]
    pub emitters: Vec<Emitter>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Emitter {
    #[serde(deserialize_with = "null_default")]
    pub particle: String,
    pub rate: f32,
    pub lifetime: f32,
    pub size: f32,
    pub speed: f32,
    pub spread: f32,
    pub gravity: f32,
    pub drag: f32,
    pub spin: f32,
    #[serde(deserialize_with = "white_gradient")]
    pub colors: Gradient,
    pub additive: bool,
    pub only_moving: bool,
    pub shape: EmitShape,
}

impl Default for Emitter {
    fn default() -> Self {
        Self {
            particle: SPARKLE.into(),
            rate: 6.0,
            lifetime: 1.2,
            size: 1.0,
            speed: 0.25,
            spread: 0.15,
            gravity: -0.2,
            drag: 0.6,
            spin: 0.2,
            colors: Gradient::of(&[Argb::WHITE, LILAC]),
            additive: true,
            only_moving: false,
            shape: EmitShape::Silhouette,
        }
    }
}

impl Emitter {
    fn fix(&mut self) {
        if self.particle.trim().is_empty() {
            self.particle = SPARKLE.into();
        }
        self.rate = clamp(self.rate, 0.0, 200.0);
        self.lifetime = clamp(self.lifetime, 0.05, 20.0);
        self.size = clamp(self.size, 0.1, 8.0);
        self.speed = clamp(self.speed, 0.0, 10.0);
        self.spread = clamp(self.spread, 0.0, 4.0);
        self.gravity = clamp(self.gravity, -20.0, 20.0);
        self.drag = clamp(self.drag, 0.0, 1.0);
        self.spin = clamp(self.spin, -8.0, 8.0);
        self.colors.normalize();
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Light {
    pub enabled: bool,
    pub match_look: bool,
    pub color: Argb,
    pub level: i32,
    pub radius: f32,
    pub flicker: f32,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            enabled: false,
            match_look: true,
            color: LILAC,
            level: 10,
            radius: 7.0,
            flicker: 0.0,
        }
    }
}

impl Light {
    fn fix(&mut self) {
        self.level = self.level.clamp(0, 15);
        self.radius = clamp(self.radius, 1.0, 16.0);
        self.flicker = clamp(self.flicker, 0.0, 1.0);
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Glint {
    pub mode: GlintMode,
    pub match_outline: bool,
    #[serde(deserialize_with = "lilac_gradient")]
    pub colors: Gradient,
}

impl Default for Glint {
    fn default() -> Self {
        Self {
            mode: GlintMode::Tinted,
            match_outline: true,
            colors: Gradient::solid(LILAC),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trail {
    pub enabled: bool,
    pub weapons_only: bool,
    pub length: f32,
    pub width: f32,
    pub opacity: f32,
    pub tracer: bool,
    pub shape: TrailShape,
    pub look_colors: bool,
    #[serde(deserialize_with = "lilac_gradient")]
    pub colors: Gradient,
    #[serde(deserialize_with = "null_default")]
    pub particle: String,
    pub particle_amount: f32,
    pub motion: TrailMotion,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            enabled: false,
            weapons_only: true,
            length: 0.42,
            width: 0.7,
            opacity: 0.85,
            tracer: true,
            shape: TrailShape::Arc,
            look_colors: true,
            colors: Gradient::of(&[Argb(0xfff3_e9ff), LILAC, Argb(0xff6f_43b7)]),
            particle: String::new(),
            particle_amount: 1.0,
            motion: TrailMotion::Auto,
        }
    }
}

impl Trail {
    fn fix(&mut self) {
        self.length = clamp(self.length, 0.05, 1.5);
        self.width = clamp(self.width, 0.05, 1.0);
        self.opacity = clamp(self.opacity, 0.0, 1.0);
        self.colors.normalize();
        self.particle_amount = clamp(self.particle_amount, 0.0, 3.0);
    }
}

fn untitled_if_null<'de, D: Deserializer<'de>>(de: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(de)?.unwrap_or_else(|| Style::DEFAULT_NAME.into()))
}

fn lilac_gradient<'de, D: Deserializer<'de>>(de: D) -> Result<Gradient, D::Error> {
    Gradient::read_with_fallback(de, Some(LILAC))
}
fn pale_lilac_gradient<'de, D: Deserializer<'de>>(de: D) -> Result<Gradient, D::Error> {
    Gradient::read_with_fallback(de, Some(PALE_LILAC))
}
fn white_gradient<'de, D: Deserializer<'de>>(de: D) -> Result<Gradient, D::Error> {
    Gradient::read_with_fallback(de, Some(Argb::WHITE))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn repairs_ranges_and_invalid_colors_without_removing_emitters() {
        let mut style: Style = serde_json::from_value(json!({
            "outline": {"width": 4.0, "colors": {"stops": null}},
            "halo": {"rays": 99},
            "glyphs": {"colors": {}},
            "particles": {"enabled": true, "emitters": [{"particle": " ", "rate": -4, "size": 10}]},
            "trail": {"particleAmount": 10, "opacity": -2},
        }))
        .unwrap();
        style.fix();
        assert_eq!(style.outline.width, 1.5);
        assert_eq!(style.outline.colors.first(), LILAC);
        assert_eq!(style.halo.rays, 32);
        assert_eq!(style.glyphs.colors.first(), Argb::WHITE);
        let emitter = &style.particles.emitters[0];
        assert_eq!(emitter.particle, "jacaranda:sparkle");
        assert_eq!((emitter.rate, emitter.size), (0.0, 8.0));
        assert_eq!(
            (style.trail.particle_amount, style.trail.opacity),
            (3.0, 0.0)
        );
    }

    #[test]
    fn effect_colors_follow_the_active_look_and_glint_mode() {
        let mut style = Style::default();
        style.outline.colors = Gradient::solid(Argb(0xff00_0040));
        style.glow.colors = Gradient::solid(Argb(0xff40_0000));
        assert_eq!(style.glint_tint(), Argb(0xff00_00ff));
        assert_eq!(style.light_color(), Argb(0xff00_0040));
        assert_eq!(style.trail_colors().first(), Argb(0xff40_0000));
        style.outline.enabled = false;
        assert_eq!(style.light_color(), Argb(0xff40_0000));
        style.glint.mode = GlintMode::FullImage;
        assert_eq!(style.glint_tint(), Argb::TRANSPARENT);
    }
}
