use super::super::color::{Argb, Gradient};
use super::{ParticleShape, ParticleTexture};

#[derive(Clone, Debug)]
pub struct ParticleSpawn {
    pub texture: ParticleTexture,
    pub colors: Option<Gradient>,
    pub additive: bool,
    pub position: [f64; 3],
    /// Blocks per second.
    pub velocity: [f32; 3],
    pub lifetime: f32,
    pub size: f32,
    /// Radians at birth and turns per second thereafter.
    pub rotation: f32,
    pub spin: f32,
    pub gravity: f32,
    pub drag: f32,
    pub alpha: f32,
}

struct Particle {
    spec: ParticleSpawn,
    age: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ParticleCamera {
    pub position: [f64; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
    /// Zero disables the world pass's near-camera size and opacity fades.
    pub near: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ParticleQuad<'a> {
    pub texture: &'a ParticleTexture,
    pub additive: bool,
    /// Camera-relative corners, with UVs local to the selected texture/sprite.
    pub xyz: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub color: Argb,
}

pub trait ParticleSink {
    fn quad(&mut self, quad: ParticleQuad<'_>);
}

impl<F: FnMut(ParticleQuad<'_>)> ParticleSink for F {
    fn quad(&mut self, quad: ParticleQuad<'_>) {
        self(quad);
    }
}

pub struct ParticleSim {
    capacity: usize,
    particles: Vec<Particle>,
    painted: Vec<(usize, f32)>,
}

impl ParticleSim {
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(16);
        Self {
            capacity,
            particles: Vec::with_capacity(capacity),
            painted: Vec::with_capacity(capacity),
        }
    }

    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity;
        self.particles.truncate(capacity);
        if capacity > self.particles.capacity() {
            self.particles.reserve(capacity - self.particles.len());
        }
        if capacity > self.painted.capacity() {
            self.painted.reserve(capacity - self.painted.len());
        }
    }

    pub fn count(&self) -> usize {
        self.particles.len()
    }

    pub fn full(&self) -> bool {
        self.count() >= self.capacity
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.painted.clear();
    }

    pub fn spawn(&mut self, mut spec: ParticleSpawn) {
        if !self.full() {
            spec.lifetime = spec.lifetime.max(0.05);
            self.particles.push(Particle { spec, age: 0.0 });
        }
    }

    pub fn step(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let mut i = 0;
        while i < self.count() {
            let particle = &mut self.particles[i];
            particle.age += dt;
            let p = &mut particle.spec;
            if particle.age >= p.lifetime {
                self.particles.swap_remove(i);
                continue;
            }
            let keep = f64::from(1.0 - p.drag.min(0.999)).powf(f64::from(dt)) as f32;
            p.velocity = p.velocity.map(|v| v * keep);
            p.velocity[1] -= p.gravity * dt;
            for (x, v) in p.position.iter_mut().zip(p.velocity) {
                *x += f64::from(v * dt);
            }
            p.rotation += p.spin * dt * std::f32::consts::TAU;
            i += 1;
        }
    }

    pub fn render(&mut self, camera: ParticleCamera, sink: &mut impl ParticleSink) {
        self.painted.clear();
        for (i, particle) in self.particles.iter().enumerate() {
            if particle.spec.additive {
                particle.emit(camera, sink);
            } else {
                let depth = (0..3)
                    .map(|k| {
                        (particle.spec.position[k] - camera.position[k])
                            * f64::from(camera.forward[k])
                    })
                    .sum::<f64>() as f32;
                self.painted.push((i, depth));
            }
        }
        // Keep the reference's far-first Shell sort, including how it handles
        // equal depths. Additive particles don't need sorting.
        let n = self.painted.len();
        let mut gap = n / 2;
        while gap > 0 {
            for i in gap..n {
                let paint = self.painted[i];
                let mut j = i;
                while j >= gap && self.painted[j - gap].1 < paint.1 {
                    self.painted[j] = self.painted[j - gap];
                    j -= gap;
                }
                self.painted[j] = paint;
            }
            gap /= 2;
        }
        for &(i, _) in &self.painted {
            self.particles[i].emit(camera, sink);
        }
    }
}

impl Particle {
    fn emit(&self, camera: ParticleCamera, sink: &mut impl ParticleSink) {
        let p = &self.spec;
        let at: [f32; 3] = std::array::from_fn(|k| (p.position[k] - camera.position[k]) as f32);
        let (scale, close) = if camera.near > 0.0 {
            let d = at.iter().map(|v| v * v).sum::<f32>().sqrt();
            let scale = (d / camera.near).clamp(0.2, 1.0);
            let k = ((d - 0.15) / 0.3).clamp(0.0, 1.0);
            (scale, k * k * (3.0 - 2.0 * k))
        } else {
            (1.0, 1.0)
        };
        let t = self.age / p.lifetime;
        let mut fade = (t / 0.12).min(1.0) * ((1.0 - t) / 0.35).min(1.0) * close;
        if p.texture == ParticleTexture::Shape(ParticleShape::Twinkle) {
            let phase = self.age * (11.0 + 4.0 * p.rotation) + p.rotation * 7.0;
            fade *= 0.35 + 0.65 * (0.5 + 0.5 * f64::from(phase).sin() as f32);
        }
        let color = p.colors.as_ref().map_or(Argb::WHITE, |c| c.sample(t));
        let color = color.mul_alpha(fade * p.alpha);
        if color.a() == 0 {
            return;
        }
        let size = p.size * (0.85 + 0.3 * t) * 0.5 * scale;
        let (sin, cos) = f64::from(p.rotation).sin_cos();
        let (sin, cos) = (sin as f32 * size, cos as f32 * size);
        let right: [f32; 3] = std::array::from_fn(|k| camera.right[k] * cos + camera.up[k] * sin);
        let up: [f32; 3] = std::array::from_fn(|k| camera.up[k] * cos - camera.right[k] * sin);
        let xyz = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .map(|[a, b]| std::array::from_fn(|k| at[k] + a * right[k] + b * up[k]));
        sink.quad(ParticleQuad {
            texture: &p.texture,
            additive: p.additive,
            xyz,
            uv: p.texture.corners(),
            color,
        });
    }
}
