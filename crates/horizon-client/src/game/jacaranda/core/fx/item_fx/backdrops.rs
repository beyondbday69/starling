//! Camera-facing halos and glyphs attached to the item's projected silhouette.

use std::{
    borrow::Borrow,
    collections::HashMap,
    f32::consts::TAU,
    f64::consts::PI,
    hash::Hash,
    sync::{Arc, LazyLock, Weak},
};

use super::super::super::{
    color::Argb,
    particle::{AlphaMask, QuadKind},
    style::{GlyphMotion, Glyphs, Halo, color_animator},
};
use super::super::{
    frame::FxFrame,
    long_set::LongSet,
    math::{Vec3, bilerp, dot, length, round, sub},
    mesh::Mesh,
    rand,
    shapes::HaloKey,
    sink::{FxQuad, FxSink, FxTexture, Material},
};
use super::{FILLED_ALPHA, corners, farthest_corner, near_depth, projection::FAR_GAP};

const HALO_CELLS: usize = 8;
const HALO_STRIDE: usize = HALO_CELLS + 1;
const REACH_DIRECTIONS: usize = 24;
const EXTREME_DIRECTIONS: usize = 162;
const REACH_CACHE_CAP: usize = 512;
const MASK_CELLS: usize = 16;

#[derive(Clone, Copy, Default)]
struct HaloVertex {
    xyz: Vec3,
    uv: [f32; 2],
    color: Argb,
}

/// Glyph contour measured in the screen plane through the item's center.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphReach {
    distances: [f32; REACH_DIRECTIONS],
    width: f32,
}

pub(super) struct Backdrops {
    halo_grid: [HaloVertex; HALO_STRIDE * HALO_STRIDE],
    reaches: ReachCache<Arc<str>, KeptReach>,
    contours: Contours,
}

impl Default for Backdrops {
    fn default() -> Self {
        Self {
            halo_grid: [HaloVertex::default(); HALO_STRIDE * HALO_STRIDE],
            reaches: ReachCache::default(),
            contours: Contours::default(),
        }
    }
}

impl Backdrops {
    pub(super) fn halo(
        &mut self,
        mesh: &Mesh,
        halo: &Halo,
        frame: &FxFrame,
        sink: &mut dyn FxSink,
        outline_allowance: f32,
    ) {
        let size = mesh.size().min(2.0);
        let pulse = color_animator::pulse(halo.pulse, halo.pulse_speed, frame.time);
        let mut radius = 0.5 * halo.size * size * (0.92 + 0.08 * pulse);
        let behind = if frame.view_known {
            mesh.half_extent_along(frame.ray) + 0.03 * size
        } else {
            0.03
        };
        let center = mesh.center();
        if frame.eye_known {
            let dist = length(sub(center, frame.eye));
            if dist > 1e-4 {
                radius *= (dist + behind) / dist;
            }
        }
        let center: Vec3 = std::array::from_fn(|k| center[k] + frame.ray[k] * behind);
        let [cos, sin] = direction(frame.time * halo.spin * TAU);
        let right: Vec3 = std::array::from_fn(|k| frame.right[k] * cos + frame.up[k] * sin);
        let up: Vec3 = std::array::from_fn(|k| frame.up[k] * cos - frame.right[k] * sin);
        let strength = halo.intensity * pulse;

        let (rows, _) = self.halo_grid.as_chunks_mut::<HALO_STRIDE>();
        for (j, row) in rows.iter_mut().enumerate() {
            let b = j as f32 / HALO_CELLS as f32 * 2.0 - 1.0;
            for (i, vertex) in row.iter_mut().enumerate() {
                let a = i as f32 / HALO_CELLS as f32 * 2.0 - 1.0;
                let u = (a + 1.0) * 0.5;
                let distance = (a * a + b * b).sqrt().min(1.0);
                let color = color_animator::apply(
                    &halo.colors,
                    halo.animation,
                    halo.speed,
                    distance,
                    u,
                    frame.time,
                );
                *vertex = HaloVertex {
                    xyz: std::array::from_fn(|k| center[k] + (right[k] * a + up[k] * b) * radius),
                    uv: [u, 1.0 - (b + 1.0) * 0.5],
                    color: color.mul_alpha(strength),
                };
            }
        }
        self.halo_behind(mesh, center, frame, outline_allowance + FAR_GAP);
        let key = HaloKey::from_halo(halo);
        let normal = frame.forward.map(|x| -x);
        for j in 0..HALO_CELLS {
            for i in 0..HALO_CELLS {
                let g = j * HALO_STRIDE + i;
                let vertices = [g, g + 1, g + HALO_STRIDE + 1, g + HALO_STRIDE]
                    .map(|index| self.halo_grid[index]);
                sink.quad(FxQuad {
                    material: Material::Halo,
                    texture: FxTexture::Halo(key.clone()),
                    xyz: vertices.map(|v| v.xyz),
                    uv: vertices.map(|v| v.uv),
                    colors: vertices.map(|v| v.color),
                    normal,
                    tone: None,
                });
            }
        }
    }

    fn halo_behind(&mut self, mesh: &Mesh, center: Vec3, frame: &FxFrame, reach: f32) {
        if !frame.view_known || mesh.is_empty() {
            return;
        }
        if frame.eye_known {
            let plane = near_depth(center, frame);
            if plane <= 1e-4 {
                return;
            }
            let deep = corners(mesh.min(), mesh.max())
                .into_iter()
                .map(|point| near_depth(point, frame))
                .fold(-f32::MAX, f32::max);
            let scale = (deep + reach) / plane;
            // Move each vertex along its own eye ray, keeping its screen position.
            if scale > 1.0 && scale.is_finite() {
                for vertex in &mut self.halo_grid {
                    vertex.xyz = std::array::from_fn(|k| {
                        frame.eye[k] + (vertex.xyz[k] - frame.eye[k]) * scale
                    });
                }
            }
        } else {
            let shift = farthest_corner(mesh, frame) + reach - dot(center, frame.ray);
            if shift > 0.0 {
                for vertex in &mut self.halo_grid {
                    vertex.xyz = std::array::from_fn(|k| vertex.xyz[k] + frame.ray[k] * shift);
                }
            }
        }
    }

    pub(super) fn glyphs(
        &mut self,
        mesh: &Mesh,
        glyphs: &Glyphs,
        frame: &FxFrame,
        sink: &mut dyn FxSink,
        key: Option<&str>,
        reach: Option<GlyphReach>,
    ) {
        let reach = reach.unwrap_or_else(|| self.kept_reach(mesh, frame, key));
        let hull = GlyphHull::new(reach);
        let width = reach.width;
        let center = mesh.center();
        let speed = glyphs.speed.max(0.05);
        let half = 0.085 * glyphs.size * width;
        let gap = (glyphs.radius - 0.5).max(0.0) * 0.25 * width + half * 1.1;
        let center_dist = if frame.view_known && frame.eye_known {
            length(sub(center, frame.eye))
        } else {
            0.0
        };
        let perspective = center_dist > 1e-4;
        let material = if glyphs.additive {
            Material::Glyph
        } else {
            Material::GlyphPainted
        };
        let normal = frame.forward.map(|x| -x);
        let uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];

        for j in 0..glyphs.count {
            let glyph = Glyph::at(glyphs, &hull, j, frame, speed, width, gap);
            if glyph.alpha <= 0.003 {
                continue;
            }
            let depth = if perspective {
                glyph.depth.max(-0.35 * center_dist)
            } else {
                glyph.depth
            };
            let [x, y] = glyph.xy;
            let point: Vec3 = std::array::from_fn(|k| {
                center[k] + frame.right[k] * x + frame.up[k] * y + frame.ray[k] * depth
            });
            let mut size = half * glyph.scale;
            if perspective {
                let dist = length(sub(point, frame.eye));
                size *= dist / center_dist;
                if frame.view_height > 0.0 {
                    size = size.min(0.035 * dist * frame.view_height);
                }
            }
            let xyz = [[-size, -size], [size, -size], [size, size], [-size, size]].map(|[a, b]| {
                std::array::from_fn(|k| point[k] + frame.right[k] * a + frame.up[k] * b)
            });
            let color = glyphs
                .colors
                .sample(glyph.life)
                .mul_alpha(glyphs.opacity * glyph.alpha);
            sink.quad(FxQuad {
                material,
                texture: FxTexture::Glyph(glyphs.alphabet.key(glyph.index)),
                xyz,
                uv,
                colors: [color; 4],
                normal,
                tone: None,
            });
        }
    }

    pub(super) fn measure_glyph_reach(&mut self, mesh: &Mesh, frame: &FxFrame) -> GlyphReach {
        self.contours.measure(mesh, frame)
    }

    fn kept_reach(&mut self, mesh: &Mesh, frame: &FxFrame, key: Option<&str>) -> GlyphReach {
        let Some(key) = key else {
            return self.measure_glyph_reach(mesh, frame);
        };
        if !frame.view_known || !frame.eye_known || frame.pixel <= 0.0 {
            return self.measure_glyph_reach(mesh, frame);
        }
        let depth = near_depth(mesh.center(), frame);
        if let Some(kept) = self.reaches.get_mut(key) {
            if !kept.matches(mesh, frame, depth) {
                *kept = KeptReach::new(mesh, frame, self.contours.measure(mesh, frame));
            }
            return kept.reach;
        }
        let reach = self.contours.measure(mesh, frame);
        self.reaches
            .insert(Arc::from(key), KeptReach::new(mesh, frame, reach));
        reach
    }
}

struct KeptReach {
    reach: GlyphReach,
    count: usize,
    bounds: [Vec3; 2],
    forward: Vec3,
    eye: Vec3,
}

impl KeptReach {
    fn new(mesh: &Mesh, frame: &FxFrame, reach: GlyphReach) -> Self {
        Self {
            reach,
            count: mesh.count(),
            bounds: [mesh.min(), mesh.max()],
            forward: frame.forward,
            eye: frame.eye,
        }
    }

    fn matches(&self, mesh: &Mesh, frame: &FxFrame, depth: f32) -> bool {
        if depth <= 1e-4 || self.count != mesh.count() || self.bounds != [mesh.min(), mesh.max()] {
            return false;
        }
        let size = mesh.size().max(1e-4) / (depth * frame.pixel);
        let tolerance = (12.0 / size).clamp(0.002, 0.25);
        dot(self.forward, frame.forward) >= 1.0 - tolerance * tolerance * 0.5
            && length(sub(frame.eye, self.eye)) <= tolerance * depth
    }
}

/// Access-order eviction. Hits only update a stamp; finding the oldest entry
/// scans the bounded table only when an insertion needs to evict it.
struct ReachCache<K, V> {
    entries: HashMap<K, (u64, V)>,
    stamp: u64,
}

impl<K, V> Default for ReachCache<K, V> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            stamp: 0,
        }
    }
}

impl<K: Clone + Eq + Hash, V> ReachCache<K, V> {
    fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let (stamp, value) = self.entries.get_mut(key)?;
        self.stamp += 1;
        *stamp = self.stamp;
        Some(value)
    }

    fn insert(&mut self, key: K, value: V) {
        if self.entries.len() == REACH_CACHE_CAP {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, (stamp, _))| *stamp)
                .map(|(key, _)| key.clone())
                .expect("full reach cache");
            self.entries.remove(&oldest);
        }
        self.stamp += 1;
        self.entries.insert(key, (self.stamp, value));
    }
}

struct Contour {
    points: Box<[Vec3]>,
    // Keep the identity reserved without keeping the alpha atlas alive.
    _mask: Option<Weak<dyn AlphaMask>>,
}

#[derive(Default)]
struct Contours {
    cache: ReachCache<(i64, Option<usize>), Contour>,
    points: Vec<Vec3>,
    seen: LongSet,
}

impl Contours {
    fn measure(&mut self, mesh: &Mesh, frame: &FxFrame) -> GlyphReach {
        let key = (
            mesh.shape_hash(),
            frame
                .mask
                .as_ref()
                .map(|mask| Arc::as_ptr(mask).cast::<()>() as usize),
        );
        if let Some(contour) = self.cache.get_mut(&key) {
            return GlyphReach::project(&contour.points, mesh, frame);
        }
        self.sample(mesh, frame.mask.as_deref());
        let points = extremes(&self.points);
        let reach = GlyphReach::project(&points, mesh, frame);
        self.cache.insert(
            key,
            Contour {
                points,
                _mask: frame.mask.as_ref().map(Arc::downgrade),
            },
        );
        reach
    }

    fn sample(&mut self, mesh: &Mesh, mask: Option<&dyn AlphaMask>) {
        self.points.clear();
        self.seen.clear();
        for quad in mesh.quads() {
            if quad.kind == QuadKind::Cover {
                continue;
            }
            if let Some(mask) = mask.filter(|_| quad.see_through) {
                for j in 0..MASK_CELLS {
                    for i in 0..MASK_CELLS {
                        let s = (i as f32 + 0.5) / MASK_CELLS as f32;
                        let t = (j as f32 + 0.5) / MASK_CELLS as f32;
                        let [u, v] = bilerp(quad.uv, s, t);
                        if mask.alpha(u, v) >= FILLED_ALPHA {
                            for c in 0..4 {
                                let s = (i + (c & 1)) as f32 / MASK_CELLS as f32;
                                let t = (j + (c >> 1)) as f32 / MASK_CELLS as f32;
                                self.add_point(bilerp(quad.xyz, s, t));
                            }
                        }
                    }
                }
            } else {
                for point in quad.xyz {
                    self.add_point(point);
                }
            }
        }
    }

    fn add_point(&mut self, point: Vec3) {
        let [x, y, z] = point.map(|p| i64::from(round(p * 4096.0)) & 0x1f_ffff);
        if self.seen.insert(x << 42 | y << 21 | z) {
            self.points.push(point);
        }
    }
}

fn direction(angle: f32) -> [f32; 2] {
    let angle = f64::from(angle);
    [angle.cos() as f32, angle.sin() as f32]
}

static REACH_NORMALS: LazyLock<[[f32; 2]; REACH_DIRECTIONS]> =
    LazyLock::new(|| std::array::from_fn(|k| direction(TAU * k as f32 / REACH_DIRECTIONS as f32)));

static EXTREME_NORMALS: LazyLock<[Vec3; EXTREME_DIRECTIONS]> = LazyLock::new(|| {
    let golden = PI * (3.0 - 5.0_f64.sqrt());
    std::array::from_fn(|i| {
        let y = 1.0 - 2.0 * (i as f64 + 0.5) / EXTREME_DIRECTIONS as f64;
        let radius = (1.0 - y * y).max(0.0).sqrt();
        let angle = golden * i as f64;
        [
            (angle.cos() * radius) as f32,
            y as f32,
            (angle.sin() * radius) as f32,
        ]
    })
});

fn extremes(points: &[Vec3]) -> Box<[Vec3]> {
    if points.len() <= EXTREME_DIRECTIONS {
        return points.into();
    }
    let mut indices = EXTREME_NORMALS.map(|dir| {
        let mut best = 0;
        let mut far = -f32::MAX;
        for (i, &point) in points.iter().enumerate() {
            let d = dot(point, dir);
            if d > far {
                far = d;
                best = i;
            }
        }
        best
    });
    // The chosen points keep their original order, including first-on-tie extrema.
    indices.sort_unstable();
    indices
        .iter()
        .enumerate()
        .filter_map(|(i, &index)| (i == 0 || index != indices[i - 1]).then_some(points[index]))
        .collect()
}

impl GlyphReach {
    fn project(points: &[Vec3], mesh: &Mesh, frame: &FxFrame) -> Self {
        let center = mesh.center();
        let from_eye = sub(center, frame.eye);
        let depth = dot(from_eye, frame.forward);
        let perspective = frame.view_known && frame.eye_known && depth > 0.001;
        let a0 = dot(from_eye, frame.right);
        let b0 = dot(from_eye, frame.up);
        let mut distances = [0.0; REACH_DIRECTIONS];
        for &point in points {
            let (a, b) = if perspective {
                let delta = sub(point, frame.eye);
                let w = dot(delta, frame.forward);
                if w <= 1e-4 {
                    continue;
                }
                let scale = depth / w;
                (
                    dot(delta, frame.right) * scale - a0,
                    dot(delta, frame.up) * scale - b0,
                )
            } else {
                let delta = sub(point, center);
                (dot(delta, frame.right), dot(delta, frame.up))
            };
            for (distance, &[cos, sin]) in distances.iter_mut().zip(REACH_NORMALS.iter()) {
                let r = a * cos + b * sin;
                if r > *distance {
                    *distance = r;
                }
            }
        }
        let sum = distances.iter().sum::<f32>();
        let width = if sum > 1e-5 {
            2.0 * sum / REACH_DIRECTIONS as f32
        } else {
            mesh.size().max(0.001)
        };
        Self { distances, width }
    }
}

struct GlyphHull {
    corners: [[f32; 2]; REACH_DIRECTIONS],
    lengths: [f32; REACH_DIRECTIONS + 1],
}

impl GlyphHull {
    fn new(reach: GlyphReach) -> Self {
        let normals = &*REACH_NORMALS;
        // Intersect consecutive support lines; their normals are one step apart.
        let sin = normals[1][1];
        let corners: [[f32; 2]; REACH_DIRECTIONS] = std::array::from_fn(|k| {
            let next = (k + 1) % REACH_DIRECTIONS;
            let [c1, s1] = normals[k];
            let [c2, s2] = normals[next];
            let h1 = reach.distances[k];
            let h2 = reach.distances[next];
            [(h1 * s2 - s1 * h2) / sin, (c1 * h2 - h1 * c2) / sin]
        });
        let mut lengths = [0.0; REACH_DIRECTIONS + 1];
        for k in 0..REACH_DIRECTIONS {
            let prev = (k + REACH_DIRECTIONS - 1) % REACH_DIRECTIONS;
            let dx = corners[k][0] - corners[prev][0];
            let dy = corners[k][1] - corners[prev][1];
            lengths[k + 1] = lengths[k] + (dx * dx + dy * dy).sqrt();
        }
        Self { corners, lengths }
    }

    fn offset(&self, mut s: f32, out: f32) -> [f32; 2] {
        let total = self.lengths[REACH_DIRECTIONS];
        s -= s.floor();
        if total < 1e-6 {
            return REACH_NORMALS[0].map(|axis| 0.0 + axis * out);
        }
        let at = s * total;
        let mut k = 0;
        while k < REACH_DIRECTIONS - 1 && self.lengths[k + 1] < at {
            k += 1;
        }
        let prev = (k + REACH_DIRECTIONS - 1) % REACH_DIRECTIONS;
        let len = self.lengths[k + 1] - self.lengths[k];
        let w = if len < 1e-6 {
            0.0
        } else {
            (at - self.lengths[k]) / len
        };
        std::array::from_fn(|i| {
            let a = self.corners[prev][i];
            a + (self.corners[k][i] - a) * w + REACH_NORMALS[k][i] * out
        })
    }
}

struct Glyph {
    xy: [f32; 2],
    depth: f32,
    scale: f32,
    alpha: f32,
    life: f32,
    index: i32,
}

impl Glyph {
    fn at(
        look: &Glyphs,
        hull: &GlyphHull,
        j: i32,
        frame: &FxFrame,
        speed: f32,
        width: f32,
        gap: f32,
    ) -> Self {
        let time = frame.time;
        let seed = rand::seed(frame.seed, i64::from(j + 1));
        let offset = rand::unit(seed, 1);
        let period = 2.8 / speed;
        let cycles = time / period + offset;
        let cycle = cycles.floor() as i64;
        let t = cycles - cycle as f32;
        let cycle_seed = rand::seed(seed, cycle);
        let mut glyph = Self {
            xy: [0.0; 2],
            depth: -0.06 * width,
            scale: 1.0,
            alpha: 1.0,
            life: t,
            index: rand::below(cycle_seed, 7, 26),
        };
        match look.motion {
            GlyphMotion::Orbit => {
                let at = j as f32 / look.count.max(1) as f32 + time * speed * 0.06;
                let wave = sin(at * TAU * 2.0 + offset * TAU);
                glyph.xy = hull.offset(at, gap * (1.0 + 0.25 * wave));
                glyph.depth = wave * gap - 0.06 * width;
                glyph.alpha = 0.7 + 0.3 * sin(time * 1.7 + j as f32 * 1.3);
                glyph.index = rand::below(rand::seed(seed, at.floor() as i64), 7, 26);
                glyph.life = 0.5;
            }
            GlyphMotion::Swirl => {
                let out = gap * (1.0 + 2.2 * f64::from(1.0 - t).powf(0.8) as f32);
                glyph.xy = hull.offset(rand::unit(cycle_seed, 2) + t * 0.25, out);
                glyph.alpha = smooth(t / 0.2) * smooth((1.0 - t) / 0.25);
                glyph.scale = 0.7 + 0.5 * (1.0 - t);
            }
            GlyphMotion::Drift => {
                let k = offset * 40.0;
                let at = offset + sin(time * 0.05 * speed + k) * 0.35;
                let out = gap * (1.0 + 0.6 * sin(time * 0.37 * speed + k * 1.7));
                glyph.xy = hull.offset(at, out);
                glyph.depth = sin(time * 0.23 * speed + k * 0.6) * gap * 0.5 - 0.06 * width;
                glyph.alpha = (0.55 + 0.45 * sin(time * 0.8 + k))
                    * (smooth(t / 0.15) * smooth((1.0 - t) / 0.15) * 0.5 + 0.5);
            }
            GlyphMotion::Rise => {
                let out = gap * (0.8 + 0.4 * rand::unit(cycle_seed, 3)) + t * 0.04 * width;
                glyph.xy = hull.offset(rand::unit(cycle_seed, 2), out);
                glyph.xy[1] += t * 0.08 * width;
                glyph.alpha = (PI * f64::from(t)).sin().powf(1.3) as f32;
                glyph.scale = 0.8 + 0.35 * t;
            }
        }
        glyph
    }
}

fn sin(angle: f32) -> f32 {
    f64::from(angle).sin() as f32
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::super::super::super::{
        color::Gradient,
        style::{ColorAnimation, GlyphAlphabet, HaloShape},
    };
    use super::*;

    struct Cutout;

    impl AlphaMask for Cutout {
        fn alpha(&self, u: f32, v: f32) -> u8 {
            if v > 0.17 + u * 0.65 && u > 0.12 {
                25
            } else {
                26
            }
        }

        fn texel(&self) -> f32 {
            1.0 / 16.0
        }
    }

    fn fixture() -> (Mesh, FxFrame, Gradient) {
        let mut mesh = Mesh::default();
        let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let front = [0.0, 0.0, 1.0];
        mesh.add(
            [
                [-0.25, -0.375, 0.25],
                [1.75, -0.375, 0.625],
                [1.75, 0.875, 0.6875],
                [-0.25, 0.875, 0.125],
            ],
            uv,
            front,
            true,
            3,
        );
        mesh.add(
            [
                [0.25, 0.125, -0.25],
                [0.875, 0.125, -0.125],
                [0.875, 0.5, -0.125],
                [0.25, 0.5, -0.25],
            ],
            uv,
            front,
            false,
            4,
        );
        mesh.add_cover(
            [
                [-1.5, 0.0, 0.0],
                [1.75, 0.0, -0.5],
                [1.75, 1.0, -0.5],
                [-1.5, 1.0, 0.0],
            ],
            front,
        );
        let mut frame = FxFrame {
            time: -1.75,
            seed: -0x0123_4567_89ab_cdef,
            pixel: 0.004,
            view_height: 0.13,
            mask: Some(Arc::new(Cutout)),
            ..FxFrame::default()
        };
        frame.view([0.21, -0.11, -1.0], [0.0, 1.0, 0.0]);
        let colors = Gradient::of(&[Argb(0x80fe_b982), Argb(0xe066_32ff), Argb(0xff10_2844)]);
        (mesh, frame, colors)
    }

    fn perspective(mesh: &Mesh, frame: &mut FxFrame) {
        frame.eye_known = true;
        frame.eye = [0.45, -0.25, 4.0];
        frame.ray(sub(mesh.center(), frame.eye));
    }

    fn glyph_look(colors: Gradient) -> Glyphs {
        Glyphs {
            count: 9,
            radius: 1.5,
            size: 1.4,
            speed: 1.45,
            alphabet: GlyphAlphabet::Nordic,
            colors,
            ..Glyphs::default()
        }
    }

    fn assert_point(actual: Vec3, expected: Vec3) {
        for (a, b) in actual.into_iter().zip(expected) {
            assert!((a - b).abs() < 2e-6, "{actual:?} != {expected:?}");
        }
    }

    #[test]
    fn halo_grid_clears_the_outline_in_both_view_modes() {
        let (mesh, mut frame, colors) = fixture();
        let halo = Halo {
            shape: HaloShape::Ring,
            thickness: 0.285,
            spin: -0.625,
            animation: ColorAnimation::Shimmer,
            colors,
            ..Halo::default()
        };
        let allowance = 0.61 / 16.0 * (1.0 + 1.33) + 0.125 + FAR_GAP;
        // First grid quad from the original ItemFx in orthographic and perspective views.
        let mut fx = Backdrops::default();
        for (persp, corner) in [
            (false, [-0.110_242, -2.021_936, -0.933_356_5]),
            (true, [-0.619_088_6, -2.430_618, -0.995_258_8]),
        ] {
            if persp {
                perspective(&mesh, &mut frame);
            }
            let mut quads = Vec::new();
            fx.halo(&mesh, &halo, &frame, &mut |q| quads.push(q), allowance);
            assert_eq!(quads.len(), 64);
            let q = &quads[0];
            assert_eq!(q.material, Material::Halo);
            let FxTexture::Halo(key) = &q.texture else {
                panic!("expected halo texture");
            };
            assert_eq!(key.shape, HaloShape::Ring);
            assert_eq!(key.thickness100, 29);
            assert_eq!(
                q.uv,
                [[0.0, 1.0], [0.125, 1.0], [0.125, 0.875], [0.0, 0.875]]
            );
            assert_eq!(
                q.colors,
                [0x9810_2844, 0x9846_586e, 0x9846_586e, 0x9810_2844].map(Argb)
            );
            assert_point(q.xyz[0], corner);
            assert_eq!(q.normal, frame.forward.map(|v| -v));
            assert!(q.tone.is_none());
        }
    }

    #[test]
    fn glyph_motions_follow_the_projected_cutout() {
        let (mesh, mut frame, colors) = fixture();
        perspective(&mesh, &mut frame);
        let mut fx = Backdrops::default();
        let mut glyphs = glyph_look(colors);
        // Opposite corners and colors from Java's cutout, with the view-height cap active.
        for (motion, a, b, argb) in [
            (
                GlyphMotion::Rise,
                [2.758_626_7, 0.736_786_4, 0.722_502_1],
                [2.796_345_5, 0.774_263_9, 0.726_300_4],
                0xbf60_33f2,
            ),
            (
                GlyphMotion::Orbit,
                [0.851_937, -1.291_972, -0.031_406_37],
                [0.889_987_1, -1.254_165_3, -0.027_574_63],
                0x7c66_32ff,
            ),
            (
                GlyphMotion::Swirl,
                [1.063_213_1, 2.675_735_2, 0.153_180_8],
                [1.107_705_8, 2.719_943_8, 0.157_661_4],
                0xc060_33f2,
            ),
            (
                GlyphMotion::Drift,
                [2.403_122, 0.303_788_7, 0.880_032_2],
                [2.437_108_5, 0.337_558_1, 0.883_454_8],
                0x4860_33f2,
            ),
        ] {
            glyphs.motion = motion;
            glyphs.additive = motion != GlyphMotion::Drift;
            let mut quads = Vec::new();
            fx.glyphs(&mesh, &glyphs, &frame, &mut |q| quads.push(q), None, None);
            assert_eq!(quads.len(), 9, "{motion:?}");
            let q = &quads[0];
            assert_eq!(
                q.material,
                if glyphs.additive {
                    Material::Glyph
                } else {
                    Material::GlyphPainted
                }
            );
            assert_eq!(q.texture, FxTexture::Glyph(456));
            assert_eq!(q.uv, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
            assert_eq!(q.colors, [Argb(argb); 4]);
            assert_point(q.xyz[0], a);
            assert_point(q.xyz[2], b);
        }
    }

    #[test]
    fn glyph_reach_reuses_nearby_views_and_respects_supplied_geometry() {
        let (mesh, mut frame, colors) = fixture();
        frame.time = 0.0;
        perspective(&mesh, &mut frame);
        let glyphs = Glyphs {
            motion: GlyphMotion::Orbit,
            ..glyph_look(colors)
        };
        let mut fx = Backdrops::default();
        let baseline = fx.measure_glyph_reach(&mesh, &frame);
        for (shift, reach, corner) in [
            (0.0, None, [2.671_398_2, -0.227_081_3, 0.513_612_9]),
            (0.05, None, [2.671_520_2, -0.226_959_9, 0.513_625_2]),
            (0.5, None, [2.628_763_4, -0.321_197_2, 0.515_072_6]),
            (0.0, Some(baseline), [2.672_626, -0.225_861_2, 0.513_736_55]),
        ] {
            frame.eye[0] += shift;
            let mut first: Option<FxQuad> = None;
            fx.glyphs(
                &mesh,
                &glyphs,
                &frame,
                &mut |q| {
                    first.get_or_insert(q);
                },
                Some("item"),
                reach,
            );
            assert_point(first.unwrap().xyz[0], corner);
        }
    }
}
