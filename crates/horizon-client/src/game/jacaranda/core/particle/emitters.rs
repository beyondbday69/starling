use std::{collections::HashMap, sync::Arc};

use super::super::{
    color::{Argb, Gradient},
    config::Performance,
    style::{EmitShape, Emitter, GlyphAlphabet, Glyphs, Space, Style},
};
use super::{
    AlphaMask, EmissionMesh, ParticleKind, ParticleSim, ParticleSpawn, ParticleTexture, ToWorld,
    distance_squared, random::SplitMix, surface::SurfaceSampler,
};

pub struct EmissionFrame<'a> {
    pub instance: Option<&'a str>,
    pub to_world: Option<&'a ToWorld<'a>>,
    pub dt: f32,
    pub particles: bool,
    pub glyphs: bool,
}

/// A request to the game's particle engine, or to the preview's sprite adapter.
#[derive(Clone, Copy, Debug)]
pub struct VanillaParticle<'a> {
    pub id: &'a str,
    pub position: [f64; 3],
    /// Blocks per game tick, not the simulation's blocks per second.
    pub velocity: [f64; 3],
    pub color: Argb,
    pub size: f32,
}

pub trait VanillaSpawner {
    /// The preview can add its stand-in to `sim` immediately so it shares the
    /// same capacity and draw order; a live spawner uses the game's own engine.
    fn spawn(&mut self, particle: VanillaParticle<'_>, sim: &mut ParticleSim) -> bool;
}

impl<F: FnMut(VanillaParticle<'_>, &mut ParticleSim) -> bool> VanillaSpawner for F {
    fn spawn(&mut self, particle: VanillaParticle<'_>, sim: &mut ParticleSim) -> bool {
        self(particle, sim)
    }
}

pub struct Emitters {
    sim: ParticleSim,
    states: HashMap<Box<str>, State>,
    random: SplitMix,
    candidates: Vec<usize>,
    frame: u64,
    vanilla_tokens: f32,
    vanilla_per_second: i32,
}

#[derive(Default)]
struct State {
    frame: Option<u64>,
    last: Option<[f64; 3]>,
    speed: f32,
    emitters: Vec<Debt>,
    glyphs_owed: f32,
    glyph_fade: Option<Gradient>,
}

#[derive(Default)]
struct Debt {
    owed: f32,
    custom: Option<Arc<str>>,
}

impl Emitters {
    pub fn new(sim: ParticleSim) -> Self {
        Self {
            sim,
            states: HashMap::new(),
            random: SplitMix::new(6_971_747),
            candidates: Vec::new(),
            frame: 0,
            vanilla_tokens: 0.0,
            vanilla_per_second: 120,
        }
    }

    pub fn sim(&self) -> &ParticleSim {
        &self.sim
    }

    pub fn sim_mut(&mut self) -> &mut ParticleSim {
        &mut self.sim
    }

    pub fn vanilla_per_second(&self) -> i32 {
        self.vanilla_per_second
    }

    pub fn begin_frame(&mut self, dt: f32, perf: &Performance) {
        self.frame = self.frame.wrapping_add(1);
        self.vanilla_per_second = perf.max_vanilla_per_second.max(0);
        let rate = self.vanilla_per_second as f32;
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.vanilla_tokens = (self.vanilla_tokens + rate * dt).min((rate / 4.0).max(1.0));
        self.sim.set_capacity(perf.max_particles.max(0) as usize);
        if self.frame.is_multiple_of(64) {
            self.states.retain(|_, s| {
                s.frame
                    .is_some_and(|frame| self.frame.wrapping_sub(frame) <= 240)
            });
        }
    }

    pub fn clear(&mut self) {
        self.states.clear();
        self.sim.clear();
    }

    pub fn emit(
        &mut self,
        look: &Style,
        mesh: &dyn EmissionMesh,
        frame: EmissionFrame<'_>,
        mask: &dyn AlphaMask,
        vanilla: Option<&mut dyn VanillaSpawner>,
    ) {
        let particles = look.particles.enabled && !look.particles.emitters.is_empty();
        let world_glyphs = look.glyphs.enabled && look.glyphs.space == Space::World && frame.glyphs;
        let (Some(id), Some(to_world)) = (frame.instance, frame.to_world) else {
            return;
        };
        if !(particles || world_glyphs)
            || !frame.particles
            || frame.dt <= 0.0
            || !frame.dt.is_finite()
        {
            return;
        }
        // Borrow the id on a hit: item draws can repeat for the same instance.
        let state = match self.states.get_mut(id) {
            Some(state) => state,
            None => self.states.entry(id.into()).or_default(),
        };
        if state.frame == Some(self.frame) {
            return;
        }
        state.frame = Some(self.frame);
        let sampler = SurfaceSampler::new(mesh, mask, to_world, &mut self.candidates);
        let center = sampler.center();
        if let Some(last) = state.last.replace(center) {
            let moved = distance_squared(center, last).sqrt() as f32;
            let speed = if moved > 4.0 { 0.0 } else { moved / frame.dt };
            state.speed = state.speed * 0.7 + speed * 0.3;
        }
        let moving = state.speed > 0.12;
        let mut pass = Emission {
            sim: &mut self.sim,
            random: &mut self.random,
            vanilla_tokens: &mut self.vanilla_tokens,
            scale: sampler.item_scale(),
            sampler,
            vanilla,
        };
        if particles {
            let emitters = &look.particles.emitters;
            if state.emitters.len() != emitters.len() {
                state.emitters.clear();
                state.emitters.resize_with(emitters.len(), Debt::default);
            }
            for (emitter, debt) in emitters.iter().zip(&mut state.emitters) {
                if emitter.only_moving && !moving {
                    debt.owed = 0.0;
                    continue;
                }
                debt.owed += emitter.rate * frame.dt;
                let count = debt.owed as u32;
                debt.owed -= count as f32;
                if count > 0 {
                    let kind = ParticleKind::from_id(&emitter.particle);
                    for _ in 0..count.min(12) {
                        pass.spawn(emitter, kind, &mut debt.custom);
                    }
                }
            }
        }
        if world_glyphs {
            let glyphs = &look.glyphs;
            state.glyphs_owed += glyphs.count as f32 * 0.45 * glyphs.speed.max(0.1) * frame.dt;
            let count = (state.glyphs_owed as u32).min(8);
            state.glyphs_owed -= count as f32;
            if count > 0 && !pass.sim.full() {
                let colors = if glyphs.colors.is_solid() {
                    let first = glyphs.colors.first();
                    match &mut state.glyph_fade {
                        Some(fade) if fade.first() == first => fade,
                        slot => slot.insert(Gradient::of(&[first, first.with_alpha(0)])),
                    }
                } else {
                    &glyphs.colors
                };
                for _ in 0..count {
                    if pass.sim.full() {
                        break;
                    }
                    pass.spawn_glyph(glyphs, colors);
                }
            }
        }
    }
}

struct Emission<'a, 'v> {
    sim: &'a mut ParticleSim,
    random: &'a mut SplitMix,
    vanilla_tokens: &'a mut f32,
    scale: f32,
    sampler: SurfaceSampler<'a>,
    vanilla: Option<&'v mut dyn VanillaSpawner>,
}

impl Emission<'_, '_> {
    fn spawn(&mut self, e: &Emitter, kind: ParticleKind<'_>, custom: &mut Option<Arc<str>>) {
        let mut position = self.sampler.pick_world(e.shape, self.random);
        let k = self.scale;
        if e.spread > 0.0 {
            let r = e.spread * k * self.random.unit().cbrt() as f32;
            for (at, d) in position.iter_mut().zip(self.random.direction()) {
                *at += f64::from(d * r);
            }
        }
        let d = self.random.direction();
        let speed = e.speed * k * (0.6 + 0.8 * self.random.unit() as f32);
        let velocity = d.map(|v| v * speed);
        let texture = match kind {
            ParticleKind::Vanilla(id) => {
                if let Some(vanilla) = self.vanilla.as_deref_mut()
                    && *self.vanilla_tokens >= 1.0
                {
                    *self.vanilla_tokens -= 1.0;
                    vanilla.spawn(
                        VanillaParticle {
                            id,
                            position,
                            velocity: velocity.map(|v| f64::from(v) / 20.0),
                            color: e.colors.sample(self.random.unit() as f32),
                            size: e.size,
                        },
                        self.sim,
                    );
                }
                return;
            }
            _ if self.sim.full() => return,
            ParticleKind::Shape(shape) => ParticleTexture::Shape(shape),
            ParticleKind::Glyph => self.glyph(GlyphAlphabet::Enchanting),
            ParticleKind::Rune => self.glyph(GlyphAlphabet::Illager),
            ParticleKind::Custom(name) => {
                let name = match custom {
                    Some(kept) if &**kept == name => kept.clone(),
                    slot => Arc::clone(slot.insert(Arc::from(name))),
                };
                ParticleTexture::Custom(name)
            }
        };
        let lifetime = e.lifetime * (0.75 + 0.5 * self.random.unit() as f32);
        let size = 0.12 * e.size * k * (0.8 + 0.4 * self.random.unit() as f32);
        let rotation = (self.random.unit() * std::f64::consts::TAU) as f32;
        let spin = e.spin * self.random.sign();
        self.sim.spawn(ParticleSpawn {
            texture,
            colors: Some(e.colors.clone()),
            additive: e.additive,
            position,
            velocity,
            lifetime,
            size,
            rotation,
            spin,
            gravity: e.gravity * k,
            drag: e.drag,
            alpha: 1.0,
        });
    }

    fn spawn_glyph(&mut self, g: &Glyphs, colors: &Gradient) {
        let position = self.sampler.pick_world(EmitShape::Edge, self.random);
        let [x, y, z] = self.random.direction();
        let k = self.scale;
        let speed = 0.06 * k * g.speed.max(0.1);
        let lifetime = 2.6 / g.speed.max(0.2) * (0.8 + 0.4 * self.random.unit() as f32);
        let texture = self.glyph(g.alphabet);
        self.sim.spawn(ParticleSpawn {
            texture,
            colors: Some(colors.clone()),
            additive: g.additive,
            position,
            velocity: [x * speed, y.abs() * speed + 0.03 * k, z * speed],
            lifetime,
            size: 0.11 * g.size * k,
            rotation: 0.0,
            spin: 0.0,
            gravity: -0.06 * k,
            drag: 0.3,
            alpha: g.opacity,
        });
    }

    fn glyph(&mut self, alphabet: GlyphAlphabet) -> ParticleTexture {
        ParticleTexture::Glyph(alphabet.key(self.random.index(alphabet.letters()) as i32))
    }
}
