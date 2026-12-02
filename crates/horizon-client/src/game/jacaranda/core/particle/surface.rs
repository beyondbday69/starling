use super::super::style::EmitShape;
use super::{AlphaMask, distance_squared, random::SplitMix};

pub type ToWorld<'a> = dyn Fn([f32; 3]) -> [f64; 3] + 'a;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuadKind {
    Face,
    Solid,
    Cover,
}

#[derive(Clone, Copy, Debug)]
pub struct QuadSurface {
    pub xyz: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
}

/// The particle-facing view of the captured item mesh. UVs address `AlphaMask`.
pub trait EmissionMesh {
    fn bounds(&self) -> Option<[[f32; 3]; 2]>;
    fn quad_count(&self) -> usize;
    fn quad_kind(&self, index: usize) -> QuadKind;
    fn surface(&self, index: usize) -> QuadSurface;
}

pub(super) struct SurfaceSampler<'a> {
    mesh: &'a dyn EmissionMesh,
    mask: &'a dyn AlphaMask,
    to_world: &'a ToWorld<'a>,
    bounds: Option<[[f32; 3]; 2]>,
    center: [f32; 3],
    size: f32,
    candidates: &'a mut Vec<usize>,
    prepared: bool,
}

impl<'a> SurfaceSampler<'a> {
    pub(super) fn new(
        mesh: &'a dyn EmissionMesh,
        mask: &'a dyn AlphaMask,
        to_world: &'a ToWorld<'a>,
        candidates: &'a mut Vec<usize>,
    ) -> Self {
        let bounds = mesh.bounds();
        let (center, size) = bounds.map_or(([0.5; 3], 1.0), |[lo, hi]| {
            let center = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
            let size = (hi[0] - lo[0]).max((hi[1] - lo[1]).max(hi[2] - lo[2]));
            (center, size)
        });
        Self {
            mesh,
            mask,
            to_world,
            bounds,
            center,
            size,
            candidates,
            prepared: false,
        }
    }

    pub(super) fn center(&self) -> [f64; 3] {
        (self.to_world)(self.center)
    }

    pub(super) fn item_scale(&self) -> f32 {
        let Some([lo, hi]) = self.bounds else {
            return 1.0;
        };
        let model = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f32>().sqrt();
        if model < 1e-5 {
            return 1.0;
        }
        let a = (self.to_world)(lo);
        let b = (self.to_world)(hi);
        let world = distance_squared(a, b).sqrt() as f32;
        let size = self.size * (world / model);
        if size > 0.0 {
            (size / 0.6).clamp(0.35, 1.6)
        } else {
            1.0
        }
    }

    pub(super) fn pick_world(&mut self, shape: EmitShape, random: &mut SplitMix) -> [f64; 3] {
        let point = self.pick(shape, random);
        (self.to_world)(point)
    }

    fn pick(&mut self, shape: EmitShape, random: &mut SplitMix) -> [f32; 3] {
        let mesh = self.mesh;
        if shape == EmitShape::Center || mesh.quad_count() == 0 {
            return self.center;
        }
        if shape == EmitShape::Around {
            let d = random.direction();
            let radius = 0.55 * self.size * random.unit().cbrt() as f32;
            return std::array::from_fn(|k| self.center[k] + d[k] * radius);
        }
        if !self.prepared {
            self.prepared = true;
            self.candidates.clear();
            let faces = (0..mesh.quad_count()).filter(|&q| mesh.quad_kind(q) == QuadKind::Face);
            self.candidates.extend(faces);
            if self.candidates.is_empty() {
                self.candidates.extend(
                    (0..mesh.quad_count()).filter(|&q| mesh.quad_kind(q) != QuadKind::Cover),
                );
            }
            // The original sampler tries the first quad when there are only covers,
            // without consuming a random draw for the quad index.
        }
        let tip = shape == EmitShape::Tip;
        let mut best = self.center;
        let mut best_score = f32::NEG_INFINITY;
        for _ in 0..if tip { 24 } else { 14 } {
            let index = if self.candidates.is_empty() {
                0
            } else {
                self.candidates[random.index(self.candidates.len())]
            };
            let quad = mesh.surface(index);
            let s = random.unit() as f32;
            let t = random.unit() as f32;
            let [u, v] = bilinear(quad.uv, s, t);
            if self.mask.alpha(u, v) < 128 {
                continue;
            }
            if shape == EmitShape::Edge {
                let texel = self.mask.texel();
                if [
                    [u + texel, v],
                    [u - texel, v],
                    [u, v + texel],
                    [u, v - texel],
                ]
                .into_iter()
                .all(|[u, v]| self.mask.alpha(u, v) >= 128)
                {
                    continue;
                }
            }
            let point = bilinear(quad.xyz, s, t);
            if !tip {
                return point;
            }
            let score = point[0] + point[1];
            if score > best_score {
                best_score = score;
                best = point;
            }
        }
        best
    }
}

fn bilinear<const N: usize>([a, b, c, d]: [[f32; N]; 4], s: f32, t: f32) -> [f32; N] {
    std::array::from_fn(|k| {
        let top = a[k] + (b[k] - a[k]) * s;
        let bottom = d[k] + (c[k] - d[k]) * s;
        top + (bottom - top) * t
    })
}
