use super::super::color::{Argb, Gradient};
use super::{
    ColorAnimation, EmitShape, Emitter, Falloff, GlyphMotion, GradientAxis, HaloShape, OutlineMode,
    Style, TrailPreset,
};
use indexmap::IndexMap;

pub const DEFAULT: &str = "jacaranda";
pub const AUTO_BASE: &str = "auto_base";
pub const AUTO: &str = "auto";
pub const NONE: &str = "none";

type BuiltInLook = (&'static str, fn() -> Style);

const BUILT_INS: [BuiltInLook; 11] = [
    (DEFAULT, jacaranda),
    ("radiant", radiant),
    ("classic_glint", classic_glint),
    ("bedrock", bedrock),
    ("arcane", arcane),
    ("ember", ember),
    ("frost", frost),
    ("prism", prism),
    ("soft_halo", soft_halo),
    ("minimal", minimal),
    (AUTO_BASE, auto_base),
];

pub fn built_ins() -> IndexMap<String, Style> {
    BUILT_INS
        .into_iter()
        .map(|(id, style)| (id.into(), style()))
        .collect()
}

/// Shipped names remain unchanged in shared JSON. The UI can translate a name
/// until the player renames that look.
pub fn name_key(id: &str, name: &str) -> Option<&'static str> {
    let (original, key) = match id {
        DEFAULT => ("Jacaranda", "jacaranda.look.jacaranda"),
        "radiant" => ("Radiant", "jacaranda.look.radiant"),
        "classic_glint" => ("Classic glint", "jacaranda.look.classic_glint"),
        "bedrock" => ("Bedrock", "jacaranda.look.bedrock"),
        "arcane" => ("Arcane", "jacaranda.look.arcane"),
        "ember" => ("Ember", "jacaranda.look.ember"),
        "frost" => ("Frost", "jacaranda.look.frost"),
        "prism" => ("Prism", "jacaranda.look.prism"),
        "soft_halo" => ("Soft halo", "jacaranda.look.soft_halo"),
        "minimal" => ("Minimal", "jacaranda.look.minimal"),
        AUTO_BASE => ("Rare items", "jacaranda.look.auto_base"),
        NONE => ("None", "jacaranda.look.none"),
        _ if name == Style::DEFAULT_NAME => (Style::DEFAULT_NAME, "jacaranda.look.untitled"),
        _ => return None,
    };
    (name == original).then_some(key)
}

fn named(name: &str) -> Style {
    Style {
        name: name.into(),
        ..Style::default()
    }
}

fn colors(values: &[u32]) -> Gradient {
    Gradient::of(&values.iter().copied().map(Argb).collect::<Vec<_>>())
}

const JACARANDA_COLORS: &[u32] = &[0xfff1_e8ff, 0xffb0_96ea, 0xff7e_5ccb];

pub fn jacaranda() -> Style {
    let mut s = named("Jacaranda");
    s.shade_item = false;
    s.fullbright_item = true;
    s.outline.mode = OutlineMode::Gradient;
    s.outline.width = 0.3;
    s.outline.colors = Gradient::solid(Argb(0xfff1_e8ff));
    s.outline.animation = ColorAnimation::Shimmer;
    s.outline.speed = 0.7;
    s.glow.intensity = 0.55;
    s.glow.colors = colors(JACARANDA_COLORS);
    s.halo.enabled = true;
    s.glyphs.enabled = true;
    s.glyphs.count = 5;
    s.glyphs.motion = GlyphMotion::Orbit;
    s.glyphs.opacity = 0.8;
    s.particles.emitters.push(Emitter::default());
    s.light.enabled = true;
    s.light.level = 15;
    s.light.radius = 3.0;
    s.trail.enabled = true;
    TrailPreset::Jacaranda.apply(&mut s.trail);
    s
}

pub fn radiant() -> Style {
    let mut s = named("Radiant");
    s.shade_item = false;
    s.outline.mode = OutlineMode::Gradient;
    s.outline.width = 0.5;
    s.outline.colors = colors(&[0xffff_f3b0, 0xffff_d866, 0xfff2_b01e]);
    s.outline.animation = ColorAnimation::Shimmer;
    s.glow.radius = 3.5;
    s.glow.intensity = 0.8;
    s.glow.colors = colors(&[0xffff_e08a, 0xfff2_a51e]);
    s.glyphs.enabled = true;
    s.light.enabled = true;
    s.light.level = 11;
    s.trail.enabled = true;
    s.trail.particle = "jacaranda:sparkle".into();
    s.trail.particle_amount = 0.8;
    s
}

pub fn classic_glint() -> Style {
    let mut s = named("Classic glint");
    s.outline.mode = OutlineMode::Glint;
    s.outline.width = 0.5;
    s.outline.colors = Gradient::solid(Argb(0xff8a_5cf0));
    s.glow.enabled = false;
    s
}

pub fn bedrock() -> Style {
    let mut s = named("Bedrock");
    s.shade_item = false;
    s.outline.colors = Gradient::solid(Argb(0xffd7_b8ff));
    s.glow.radius = 1.5;
    s.glow.intensity = 0.35;
    s.glow.colors = colors(&[0xffd7_b8ff, 0xffa7_7bff]);
    s.glyphs.enabled = true;
    s.glyphs.count = 4;
    s
}

pub fn arcane() -> Style {
    let mut s = named("Arcane");
    s.outline.mode = OutlineMode::Gradient;
    s.outline.colors = colors(&[0xffe7_c8ff, 0xff9b_4dff, 0xff5a_1fb8]);
    s.outline.animation = ColorAnimation::Scroll;
    s.outline.speed = 0.6;
    s.glow.radius = 3.0;
    s.glow.intensity = 0.7;
    s.glow.colors = colors(&[0xffc0_7cff, 0xff6a_2bd9]);
    s.halo.enabled = true;
    s.halo.shape = HaloShape::Rays;
    s.halo.size = 1.9;
    s.halo.intensity = 0.45;
    s.halo.rays = 10;
    s.halo.spin = 0.06;
    s.halo.colors = colors(&[0xfff0_ddff, 0xff8a_3cff]);
    s.glyphs.enabled = true;
    s.glyphs.motion = GlyphMotion::Swirl;
    s.glyphs.count = 8;
    s.particles.enabled = true;
    s.particles.emitters.push(Emitter {
        particle: "jacaranda:glyph".into(),
        rate: 5.0,
        lifetime: 1.6,
        speed: 0.15,
        gravity: -0.25,
        colors: colors(&[0xffff_ffff, 0x00c0_7cff]),
        ..Emitter::default()
    });
    s.light.enabled = true;
    s.light.level = 9;
    s.trail.enabled = true;
    TrailPreset::Arcane.apply(&mut s.trail);
    s.trail.look_colors = true;
    s
}

pub fn ember() -> Style {
    let mut s = named("Ember");
    s.outline.mode = OutlineMode::Gradient;
    s.outline.colors = colors(&[0xffff_e07a, 0xffff_8a1f, 0xffd8_341a]);
    s.outline.animation = ColorAnimation::Scroll;
    s.outline.speed = 1.4;
    s.glow.radius = 3.0;
    s.glow.intensity = 0.75;
    s.glow.colors = colors(&[0xffff_b347, 0xffe0_401a]);
    s.particles.enabled = true;
    s.particles.emitters = vec![
        Emitter {
            particle: "jacaranda:ember".into(),
            rate: 10.0,
            lifetime: 1.1,
            speed: 0.2,
            gravity: -0.6,
            colors: colors(&[0xffff_f0a0, 0xffff_7a1f, 0x00c0_301a]),
            ..Emitter::default()
        },
        Emitter {
            particle: "minecraft:small_flame".into(),
            rate: 2.0,
            speed: 0.02,
            shape: EmitShape::Edge,
            ..Emitter::default()
        },
    ];
    s.light.enabled = true;
    s.light.match_look = false;
    s.light.color = Argb(0xffff_9a3c);
    s.light.level = 12;
    s.light.flicker = 0.35;
    s.trail.enabled = true;
    TrailPreset::Inferno.apply(&mut s.trail);
    s
}

pub fn frost() -> Style {
    let mut s = named("Frost");
    s.outline.mode = OutlineMode::Gradient;
    s.outline.colors = colors(&[0xffff_ffff, 0xffbf_e9ff, 0xff5c_b8ff]);
    s.outline.animation = ColorAnimation::Pulse;
    s.outline.speed = 0.5;
    s.glow.colors = colors(&[0xffd9_f4ff, 0xff6c_c4ff]);
    s.particles.enabled = true;
    s.particles.emitters.push(Emitter {
        particle: "minecraft:snowflake".into(),
        rate: 3.0,
        speed: 0.02,
        shape: EmitShape::Around,
        ..Emitter::default()
    });
    s.light.enabled = true;
    s.light.match_look = false;
    s.light.color = Argb(0xff9e_d8ff);
    s.light.level = 9;
    s.trail.enabled = true;
    TrailPreset::Frostbite.apply(&mut s.trail);
    s
}

pub fn prism() -> Style {
    let mut s = named("Prism");
    s.outline.mode = OutlineMode::Gradient;
    s.outline.colors = colors(&[
        0xffff_6b6b,
        0xffff_d93d,
        0xff6b_cb77,
        0xff4d_96ff,
        0xffb0_6bff,
    ]);
    s.outline.axis = GradientAxis::Around;
    s.outline.animation = ColorAnimation::Rainbow;
    s.glow.colors = colors(&[0xffff_ffff, 0xffb0_6bff]);
    s.glow.animation = ColorAnimation::Rainbow;
    s.trail.enabled = true;
    s.trail.look_colors = false;
    s.trail.particle = "jacaranda:star".into();
    s.trail.particle_amount = 0.8;
    s.trail.colors = s.outline.colors.clone();
    s
}

pub fn soft_halo() -> Style {
    let mut s = named("Soft halo");
    s.outline.enabled = false;
    s.glow.enabled = false;
    s.halo.enabled = true;
    s.halo.size = 1.8;
    s.halo.intensity = 0.7;
    s.halo.falloff = Falloff::Gaussian;
    s.halo.colors = colors(&[0xfff4_effc, 0xff96_77dd]);
    s
}

pub fn minimal() -> Style {
    let mut s = named("Minimal");
    s.outline.width = 0.2;
    s.outline.colors = Gradient::solid(Argb::WHITE);
    s.glow.enabled = false;
    s
}

pub fn auto_base() -> Style {
    let mut s = named("Rare items");
    s.shade_item = false;
    s.fullbright_item = true;
    s.outline.mode = OutlineMode::Gradient;
    s.outline.width = 0.1;
    s.outline.colors = colors(JACARANDA_COLORS);
    s.outline.animation = ColorAnimation::Shimmer;
    s.outline.speed = 0.7;
    s.glow.enabled = false;
    s.glow.radius = 3.0;
    s.glow.intensity = 0.65;
    s.glow.falloff = Falloff::Gaussian;
    s.glow.animation = ColorAnimation::Pulse;
    s.glow.pulse = 0.55;
    s.glow.quality = 6;
    s.halo.enabled = true;
    s.halo.size = 2.0;
    s.halo.intensity = 1.05;
    s.halo.animation = ColorAnimation::Breathe;
    s.glyphs.enabled = true;
    s.glyphs.motion = GlyphMotion::Orbit;
    s.glyphs.opacity = 0.8;
    s.light.enabled = true;
    s.light.level = 15;
    s.light.radius = 3.0;
    s.trail.enabled = true;
    s.trail.particle = "jacaranda:sparkle".into();
    s.trail.particle_amount = 0.6;
    s
}

fn jacaranda_before_3() -> Style {
    let mut s = named("Jacaranda");
    s.outline.mode = OutlineMode::Gradient;
    s.outline.colors = colors(JACARANDA_COLORS);
    s.outline.animation = ColorAnimation::Shimmer;
    s.outline.speed = 0.7;
    s.glow.intensity = 0.55;
    s.glyphs.enabled = true;
    s.glyphs.count = 5;
    s.glyphs.opacity = 0.8;
    s.light.level = 8;
    s
}

fn auto_base_before_3() -> Style {
    let mut s = named("Automatic (base)");
    s.outline.mode = OutlineMode::Gradient;
    s.outline.animation = ColorAnimation::Shimmer;
    s.outline.speed = 0.6;
    s.glow.intensity = 0.55;
    s.light.level = 9;
    s
}

pub fn same_as_shipped(saved: &Style, shipped: &Style) -> bool {
    let mut saved = saved.copy();
    let mut shipped = shipped.copy();
    saved.name.clear();
    shipped.name.clear();
    saved == shipped
}

pub fn shipped_before_3() -> [(&'static str, Style); 2] {
    [
        (DEFAULT, jacaranda_before_3()),
        (AUTO_BASE, auto_base_before_3()),
    ]
}
