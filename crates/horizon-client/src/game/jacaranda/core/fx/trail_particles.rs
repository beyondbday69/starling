//! Particles shed by a moving blade, and flashes and scatter at an impact.

use std::{collections::hash_map::RandomState, hash::BuildHasher, sync::Arc};

use super::super::{
    color::{Gradient, round},
    particle::{
        ParticleKind, ParticleShape, ParticleSim, ParticleSpawn, ParticleTexture, ToWorld,
        VanillaParticle, VanillaSpawner,
    },
    style::{GlyphAlphabet, Style, TrailMotion},
};
use super::trail_textures::JavaRandom;

const RATE: f32 = 42.0;
const MOST: i32 = 12;
const FIRST_PERSON_REACH: f64 = 2.2;
const FIRST_PERSON_REACH_GAME: f64 = 3.4;
#[allow(
    clippy::approx_constant,
    reason = "the original particle rotation range is deliberately rounded"
)]
const ROTATION_RANGE: f32 = 6.283;

pub struct TrailShed<'a> {
    pub swing: f32,
    pub dt: f32,
    /// Model-space grip and tip.
    pub blade: [[f32; 3]; 2],
    pub to_world: Option<&'a ToWorld<'a>>,
    pub eye: Option<[f64; 3]>,
}

pub struct TrailParticles {
    random: JavaRandom,
    carry: f32,
    vanilla_tokens: f32,
    kinds: Kinds,
}

impl Default for TrailParticles {
    fn default() -> Self {
        Self::with_seed(RandomState::new().hash_one(()))
    }
}

impl TrailParticles {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_seed(seed: u64) -> Self {
        Self {
            random: JavaRandom::new(seed),
            carry: 0.0,
            vanilla_tokens: 0.0,
            kinds: Kinds::default(),
        }
    }

    pub fn shed(
        &mut self,
        look: &Style,
        frame: TrailShed<'_>,
        sim: &mut ParticleSim,
        mut vanilla: Option<&mut dyn VanillaSpawner>,
    ) {
        let Some(to_world) = frame.to_world else {
            return;
        };
        let trail = &look.trail;
        if trail.particle.is_empty() || frame.swing < 0.3 || frame.dt <= 0.0 || frame.dt.is_nan() {
            return;
        }
        self.kinds.update(&trail.particle);
        let ids = &self.kinds.ids;
        if ids.is_empty() {
            return;
        }
        let rate = if self.kinds.all_game { 0.4 } else { 1.0 };
        let first_person = frame.eye.is_some();
        self.vanilla_tokens = (self.vanilla_tokens + 14.0 * frame.dt).min(3.0);
        self.carry += RATE
            * rate
            * if first_person { 1.8 } else { 1.0 }
            * trail.particle_amount
            * frame.swing
            * frame.dt;
        let count = self.carry as i32;
        if count <= 0 {
            return;
        }
        self.carry -= count as f32;
        let colors = look.trail_colors();
        let dark = is_dark(colors);
        let spread = if first_person {
            0.3
        } else {
            trail.width.clamp(0.2, 0.9)
        };
        let [base, tip] = frame.blade;
        let rng = &mut self.random;
        for _ in 0..count.min(MOST) {
            let kind = if let [only] = ids.as_slice() {
                only
            } else {
                &ids[rng.index(ids.len())]
            };
            let motion = if trail.motion == TrailMotion::Auto {
                kind.motion
            } else {
                trail.motion
            };
            let draw = rng.unit();
            let along = 1.0 - (draw * draw) * spread;
            let mut position = to_world(std::array::from_fn(|i| {
                base[i] + (tip[i] - base[i]) * along
            }));
            if let Some(eye) = frame.eye {
                let reach = if kind.is_game() {
                    FIRST_PERSON_REACH_GAME
                } else {
                    FIRST_PERSON_REACH
                };
                push_past_eye(&mut position, eye, reach);
            }
            let velocity = velocity(rng, motion);
            match &kind.source {
                Source::Game(id) => {
                    if let Some(vanilla) = vanilla.as_deref_mut()
                        && self.vanilla_tokens >= 1.0
                    {
                        self.vanilla_tokens -= 1.0;
                        spawn_game(vanilla, sim, id, position, velocity, colors, rng);
                    }
                }
                Source::Local(local) => {
                    if sim.full() {
                        return;
                    }
                    let texture = local.texture(rng, look.glyphs.alphabet);
                    let (life, gravity, drag) = motion_params(motion);
                    let lifetime = life * (0.8 + 0.4 * rng.unit());
                    let size = local.size() * (0.8 + 0.4 * rng.unit());
                    let spin = if matches!(motion, TrailMotion::Fall | TrailMotion::Drift) {
                        (rng.unit() - 0.5) * 2.0
                    } else {
                        0.0
                    };
                    sim.spawn(ParticleSpawn {
                        texture,
                        colors: Some(colors.clone()),
                        additive: local.additive(dark),
                        position,
                        velocity,
                        lifetime,
                        size,
                        rotation: rng.unit() * ROTATION_RANGE,
                        spin,
                        gravity,
                        drag,
                        alpha: trail.opacity,
                    });
                }
            }
        }
    }

    pub fn burst(
        &mut self,
        look: &Style,
        position: [f64; 3],
        crit: bool,
        sim: &mut ParticleSim,
        mut vanilla: Option<&mut dyn VanillaSpawner>,
    ) {
        let trail = &look.trail;
        let colors = look.trail_colors();
        let dark = is_dark(colors);
        let rng = &mut self.random;
        if !sim.full() {
            sim.spawn(ParticleSpawn {
                texture: ParticleTexture::Shape(ParticleShape::Twinkle),
                colors: Some(colors.clone()),
                additive: !dark,
                position,
                velocity: [0.0; 3],
                lifetime: if crit { 0.32 } else { 0.22 },
                size: if crit { 1.5 } else { 0.85 },
                rotation: rng.unit() * ROTATION_RANGE,
                spin: 0.0,
                gravity: 0.0,
                drag: 0.0,
                alpha: trail.opacity,
            });
        }
        if crit && !sim.full() {
            sim.spawn(ParticleSpawn {
                texture: ParticleTexture::Shape(ParticleShape::Flare),
                colors: Some(colors.clone()),
                additive: !dark,
                position,
                velocity: [0.0; 3],
                lifetime: 0.26,
                size: 1.8,
                rotation: 0.0,
                spin: 0.0,
                gravity: 0.0,
                drag: 0.0,
                alpha: trail.opacity,
            });
        }
        let ids = if trail.particle.chars().all(java_whitespace) {
            &DEFAULT_IMPACT[..]
        } else {
            self.kinds.update(&trail.particle);
            &self.kinds.ids
        };
        if ids.is_empty() {
            return;
        }
        let count = round(if crit { 30.0 } else { 14.0 } * trail.particle_amount.clamp(0.3, 2.0));
        for _ in 0..count {
            let kind = &ids[rng.index(ids.len())];
            let theta = f64::from(rng.unit()) * std::f64::consts::TAU;
            let up = f64::from(rng.unit()) * 2.0 - 1.0;
            let flat = (1.0 - up * up).sqrt();
            let speed = if crit { 3.4 } else { 2.3 } * (0.45 + rng.unit());
            let (sin, cos) = theta.sin_cos();
            let velocity = [
                (flat * cos) as f32 * speed,
                (up * 0.8) as f32 * speed + 0.7,
                (flat * sin) as f32 * speed,
            ];
            match &kind.source {
                Source::Game(id) => {
                    if let Some(vanilla) = vanilla.as_deref_mut() {
                        // Impacts are discrete events and do not use the shed budget.
                        spawn_game(vanilla, sim, id, position, velocity, colors, rng);
                    }
                }
                Source::Local(local) => {
                    if sim.full() {
                        return;
                    }
                    let texture = local.texture(rng, look.glyphs.alphabet);
                    let size =
                        local.size() * if crit { 1.35 } else { 1.1 } * (0.8 + 0.4 * rng.unit());
                    let lifetime = if crit { 0.75 } else { 0.55 } * (0.75 + 0.5 * rng.unit());
                    sim.spawn(ParticleSpawn {
                        texture,
                        colors: Some(colors.clone()),
                        additive: local.additive(dark),
                        position,
                        velocity,
                        lifetime,
                        size,
                        rotation: rng.unit() * ROTATION_RANGE,
                        spin: (rng.unit() - 0.5) * 4.0,
                        gravity: 3.2,
                        drag: 2.4,
                        alpha: trail.opacity,
                    });
                }
            }
        }
    }
}

#[derive(Default)]
struct Kinds {
    last: String,
    ids: Vec<Kind>,
    all_game: bool,
}

impl Kinds {
    fn update(&mut self, ids: &str) {
        if self.last == ids {
            return;
        }
        self.last.clear();
        self.last.push_str(ids);
        self.ids.clear();
        self.ids.extend(
            ids.split(',')
                .map(|id| id.trim_matches(|c| c <= ' '))
                .filter(|id| !id.is_empty())
                .map(Kind::from_id),
        );
        self.all_game = self.ids.iter().all(Kind::is_game);
    }
}

struct Kind {
    source: Source,
    motion: TrailMotion,
}

enum Source {
    Game(Box<str>),
    Local(LocalTexture),
}

enum LocalTexture {
    Fixed(ParticleTexture),
    Glyph(GlyphAlphabet),
    LookGlyph,
}

static DEFAULT_IMPACT: [Kind; 1] = [Kind {
    source: Source::Local(LocalTexture::Fixed(ParticleTexture::Shape(
        ParticleShape::Spark,
    ))),
    motion: TrailMotion::Burst,
}];

impl Kind {
    fn from_id(id: &str) -> Self {
        let source = match ParticleKind::from_id(id) {
            ParticleKind::Vanilla(id) => Source::Game(id.into()),
            ParticleKind::Custom(name) => Source::Local(LocalTexture::Fixed(
                ParticleTexture::Custom(Arc::from(name)),
            )),
            ParticleKind::Shape(shape) => {
                Source::Local(LocalTexture::Fixed(ParticleTexture::Shape(shape)))
            }
            ParticleKind::Glyph => Source::Local(LocalTexture::LookGlyph),
            ParticleKind::Rune => Source::Local(LocalTexture::Glyph(GlyphAlphabet::Illager)),
        };
        Self {
            source,
            motion: auto_motion(id),
        }
    }

    fn is_game(&self) -> bool {
        matches!(self.source, Source::Game(_))
    }
}

impl LocalTexture {
    fn texture(&self, rng: &mut JavaRandom, look_alphabet: GlyphAlphabet) -> ParticleTexture {
        let alphabet = match self {
            Self::Fixed(texture) => return texture.clone(),
            Self::Glyph(alphabet) => *alphabet,
            Self::LookGlyph => look_alphabet,
        };
        ParticleTexture::Glyph(alphabet.key(rng.index(alphabet.letters()) as i32))
    }

    fn size(&self) -> f32 {
        match self {
            Self::Glyph(_) | Self::LookGlyph => 0.085,
            Self::Fixed(ParticleTexture::Shape(shape)) => match shape {
                ParticleShape::Dot => 0.035,
                ParticleShape::Ember => 0.14,
                ParticleShape::Spark => 0.13,
                ParticleShape::Flare => 0.16,
                ParticleShape::Snowflake => 0.09,
                ParticleShape::Twinkle => 0.17,
                ParticleShape::Star => 0.1,
                ParticleShape::Pixel => 0.06,
                _ => 0.075,
            },
            Self::Fixed(_) => 0.075,
        }
    }

    fn additive(&self, dark: bool) -> bool {
        !dark
            && !matches!(
                self,
                Self::Fixed(ParticleTexture::Shape(
                    ParticleShape::Petal
                        | ParticleShape::Blossom
                        | ParticleShape::Heart
                        | ParticleShape::Snowflake
                        | ParticleShape::Pixel
                ))
            )
    }
}

fn java_whitespace(c: char) -> bool {
    // String.isBlank() and String.trim() deliberately differ, e.g. for NBSP.
    matches!(c, '\u{1c}'..='\u{1f}')
        || (c.is_whitespace() && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}'))
}

fn is_dark(colors: &Gradient) -> bool {
    [0.0, 0.25, 0.5, 0.75, 1.0].into_iter().all(|t| {
        let c = colors.sample(t);
        c.r().max(c.g()).max(c.b()) < 120
    })
}

fn push_past_eye(position: &mut [f64; 3], eye: [f64; 3], reach: f64) {
    let delta: [f64; 3] = std::array::from_fn(|i| position[i] - eye[i]);
    let distance = delta.into_iter().map(|d| d * d).sum::<f64>().sqrt();
    if distance > 1e-4 && distance < reach {
        let scale = reach / distance;
        *position = std::array::from_fn(|i| eye[i] + delta[i] * scale);
    }
}

fn spawn_game(
    vanilla: &mut dyn VanillaSpawner,
    sim: &mut ParticleSim,
    id: &str,
    position: [f64; 3],
    velocity: [f32; 3],
    colors: &Gradient,
    rng: &mut JavaRandom,
) {
    vanilla.spawn(
        VanillaParticle {
            id,
            position,
            velocity: velocity.map(|v| f64::from(v) / 20.0),
            color: colors.sample(rng.unit() * 0.6),
            size: 1.0,
        },
        sim,
    );
}

fn auto_motion(id: &str) -> TrailMotion {
    let name = id.split_once(':').map_or(id, |(_, name)| name);
    let has = |terms: &[&str]| terms.iter().any(|part| name.contains(part));
    if has(&[
        "ember", "flame", "fire", "soul", "smoke", "flare", "sparkle", "dot",
    ]) {
        TrailMotion::Rise
    } else if has(&[
        "petal", "blossom", "snow", "leaves", "leaf", "heart", "ash", "drip", "pixel",
    ]) {
        TrailMotion::Fall
    } else if has(&["spark", "crit"]) {
        TrailMotion::Burst
    } else if has(&["star", "glyph", "rune", "ring", "end_rod", "twinkle"]) {
        TrailMotion::Stay
    } else {
        TrailMotion::Drift
    }
}

fn velocity(rng: &mut JavaRandom, motion: TrailMotion) -> [f32; 3] {
    let [rx, ry, rz] = std::array::from_fn(|_| rng.unit() - 0.5);
    match motion {
        TrailMotion::Rise => [rx * 0.5, 0.35 + rng.unit() * 0.6, rz * 0.5],
        TrailMotion::Fall => [rx * 0.6, -0.05 - rng.unit() * 0.25, rz * 0.6],
        TrailMotion::Drift => [rx * 0.6, ry * 0.6, rz * 0.6],
        TrailMotion::Burst => [rx * 4.0, 0.6 + rng.unit() * 1.6, rz * 4.0],
        _ => [rx * 0.04, ry * 0.04, rz * 0.04],
    }
}

fn motion_params(motion: TrailMotion) -> (f32, f32, f32) {
    // Lifetime, gravity, drag.
    match motion {
        TrailMotion::Rise => (0.8, -0.5, 1.2),
        TrailMotion::Fall => (1.6, 0.35, 1.6),
        TrailMotion::Drift => (1.2, 0.0, 1.2),
        TrailMotion::Burst => (0.45, 7.0, 0.6),
        TrailMotion::Stay => (0.7, 0.0, 3.0),
        TrailMotion::Auto => (0.7, 0.0, 1.2),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{
        color::Argb,
        particle::{ParticleCamera, ParticleQuad},
        style::Trail,
    };
    use super::*;

    const EYE: [f64; 3] = [1000.0, 55.0, -800.0];

    fn look(particle: &str) -> Style {
        Style {
            trail: Trail {
                particle: particle.into(),
                particle_amount: 3.0,
                look_colors: false,
                colors: Gradient::solid(Argb(0xff22_aa55)),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn first_person(dt: f32) -> TrailShed<'static> {
        TrailShed {
            swing: 1.0,
            dt,
            blade: [[0.0; 3], [1.0, 2.0, 0.0]],
            to_world: Some(&|v| std::array::from_fn(|i| EYE[i] + f64::from(v[i]))),
            eye: Some(EYE),
        }
    }

    fn camera() -> ParticleCamera {
        ParticleCamera {
            position: EYE,
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, -1.0],
            near: 0.0,
        }
    }

    #[test]
    fn game_particles_use_first_person_reach_and_throttle_shedding_only() {
        let look = look(" , minecraft:flame,, ");
        let mut fx = TrailParticles::with_seed(734);
        let mut sim = ParticleSim::new(100);
        let mut requests = Vec::new();
        let mut spawner = |p: VanillaParticle<'_>, _: &mut ParticleSim| {
            assert_eq!(p.id, "minecraft:flame");
            assert_eq!(p.color, Argb(0xff22_aa55));
            assert_eq!(p.size, 1.0);
            requests.push((p.position, p.velocity));
            true
        };
        fx.shed(&look, first_person(0.009), &mut sim, Some(&mut spawner));
        fx.shed(&look, first_person(0.23), &mut sim, Some(&mut spawner));
        fx.burst(&look, EYE, true, &mut sim, Some(&mut spawner));
        assert_eq!(sim.count(), 2); // critical twinkle and flare are still local
        assert_eq!(requests.len(), 63);
        // Position and per-tick velocity of the first shed particle from Random(734).
        let (position, velocity) = requests[0];
        for (actual, expected) in
            position
                .into_iter()
                .zip([1_001.520_526_224_699_9, 58.041_052_449_399_714, -800.0])
        {
            assert!((actual - expected).abs() < 1e-12);
        }
        for (actual, expected) in velocity.into_iter().zip([
            0.006_092_028_319_835_662_5,
            0.038_766_330_480_575_56,
            0.004_753_753_542_900_085,
        ]) {
            assert!((actual - expected).abs() < 1e-12);
        }
        assert!(requests[..3].iter().all(|(position, _)| *position != EYE));
        assert!(requests[3..].iter().all(|(position, _)| *position == EYE));
        sim.step(0.05);
        let mut flash = Vec::new();
        sim.render(camera(), &mut |q: ParticleQuad<'_>| {
            flash.push((q.texture.clone(), q.additive))
        });
        assert_eq!(
            flash,
            [
                (ParticleTexture::Shape(ParticleShape::Twinkle), true),
                (ParticleTexture::Shape(ParticleShape::Flare), true),
            ]
        );
    }

    #[test]
    fn local_shedding_carries_fractions_and_uses_the_selected_motion() {
        let look = look("jacaranda:petal");
        let mut fx = TrailParticles::with_seed(211);
        let mut sim = ParticleSim::new(100);
        fx.shed(&look, first_person(0.003), &mut sim, None);
        assert_eq!(sim.count(), 0);
        fx.shed(&look, first_person(0.003), &mut sim, None);
        assert_eq!(sim.count(), 1);
        sim.step(0.125);
        let mut drawn = 0;
        sim.render(camera(), &mut |q: ParticleQuad<'_>| {
            drawn += 1;
            assert_eq!(*q.texture, ParticleTexture::Shape(ParticleShape::Petal));
            assert!(!q.additive);
            assert_eq!(q.color, Argb(0x9322_aa55));
            // The first reference billboard after stepping the local simulator.
            let expected = [
                [0.989_503_8, 1.988_949_9, 0.006_884_736],
                [0.934_159_46, 1.973_981, 0.006_884_736],
                [0.949_128_3, 1.918_636_7, 0.006_884_736],
                [1.004_472_7, 1.933_605_6, 0.006_884_736],
            ];
            for (actual, expected) in q
                .xyz
                .into_iter()
                .flatten()
                .zip(expected.into_iter().flatten())
            {
                assert!((actual - expected).abs() < 2e-7);
            }
        });
        assert_eq!(drawn, 1);
        sim.clear();
        fx.shed(&look, first_person(1.0), &mut sim, None);
        assert_eq!(sim.count(), 12);
    }

    #[test]
    fn blank_impact_particle_uses_sparks_and_a_painted_flash_for_dark_colors() {
        let mut look = look(" \t");
        look.trail.particle_amount = 1.0;
        look.trail.colors = Gradient::solid(Argb(0xff11_2222));
        let mut fx = TrailParticles::with_seed(211);
        let mut sim = ParticleSim::new(100);
        fx.burst(&look, EYE, false, &mut sim, None);
        assert_eq!(sim.count(), 15);
        sim.step(0.04);
        let mut counts = [0; 2];
        sim.render(camera(), &mut |q: ParticleQuad<'_>| {
            assert!(!q.additive);
            match q.texture {
                ParticleTexture::Shape(ParticleShape::Twinkle) => counts[0] += 1,
                ParticleTexture::Shape(ParticleShape::Spark) => counts[1] += 1,
                other => panic!("unexpected impact particle: {other:?}"),
            }
        });
        assert_eq!(counts, [1, 14]);
    }
}
