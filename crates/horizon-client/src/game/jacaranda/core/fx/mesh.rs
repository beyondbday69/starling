//! A captured item model. Silhouette UVs address the matching frame's mask,
//! not the item's color atlas.

use std::sync::OnceLock;

use super::super::particle::{EmissionMesh, QuadKind, QuadSurface};
use super::math::{Vec3, dot, float_bits, length, sub};

#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub xyz: [Vec3; 4],
    pub uv: [[f32; 2]; 4],
    pub normal: Vec3,
    pub kind: QuadKind,
    pub see_through: bool,
    pub cell: i32,
}

#[derive(Clone, Debug)]
pub struct Mesh {
    quads: Vec<Quad>,
    min: Vec3,
    max: Vec3,
    hash: OnceLock<i64>,
}

impl Default for Mesh {
    fn default() -> Self {
        Self {
            quads: Vec::new(),
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
            hash: OnceLock::new(),
        }
    }
}

impl Mesh {
    pub fn clear(&mut self) {
        self.quads.clear();
        self.min = [f32::INFINITY; 3];
        self.max = [f32::NEG_INFINITY; 3];
        self.hash.take();
    }

    pub fn count(&self) -> usize {
        self.quads.len()
    }
    pub fn is_empty(&self) -> bool {
        self.quads.is_empty()
    }
    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    pub fn add(
        &mut self,
        xyz: [Vec3; 4],
        uv: [[f32; 2]; 4],
        fallback: Vec3,
        see_through: bool,
        cell: i32,
    ) {
        let mut n = [0.0; 3];
        for (i, &[x, y, z]) in xyz.iter().enumerate() {
            let [xx, yy, zz] = xyz[(i + 1) & 3];
            n[0] += (y - yy) * (z + zz);
            n[1] += (z - zz) * (x + xx);
            n[2] += (x - xx) * (y + yy);
        }
        let len = length(n);
        let normal = if len > 1e-12 {
            n.map(|v| v / len)
        } else {
            let len = length(fallback);
            if len < 1e-9 {
                [0.0, 0.0, 1.0]
            } else {
                fallback.map(|v| v / len)
            }
        };
        let kind = if see_through
            && length(sub(xyz[0], xyz[1])) >= 0.24
            && length(sub(xyz[1], xyz[2])) >= 0.24
        {
            QuadKind::Face
        } else {
            QuadKind::Solid
        };
        self.quads.push(Quad {
            xyz,
            uv,
            normal,
            kind,
            see_through,
            cell,
        });
        for v in xyz {
            for (i, x) in v.into_iter().enumerate() {
                self.min[i] = self.min[i].min(x);
                self.max[i] = self.max[i].max(x);
            }
        }
        self.hash.take();
    }

    pub fn add_cover(&mut self, xyz: [Vec3; 4], normal: Vec3) {
        self.add(xyz, [[0.0; 2]; 4], normal, false, 0);
        self.quads.last_mut().expect("just added a quad").kind = QuadKind::Cover;
    }

    pub fn make_face(&mut self, q: usize) {
        self.quads[q].kind = QuadKind::Face;
        self.hash.take();
    }

    pub fn append(&mut self, other: &Self) {
        if self.is_empty() {
            self.copy_from(other);
        } else if !other.is_empty() {
            self.quads.extend_from_slice(&other.quads);
            self.min = std::array::from_fn(|i| self.min[i].min(other.min[i]));
            self.max = std::array::from_fn(|i| self.max[i].max(other.max[i]));
            self.hash.take();
        }
    }

    pub fn copy_from(&mut self, other: &Self) {
        self.quads.clear();
        self.quads.extend_from_slice(&other.quads);
        self.min = other.min;
        self.max = other.max;
        self.hash.clone_from(&other.hash);
    }

    pub fn center(&self) -> Vec3 {
        if self.is_empty() {
            [0.5; 3]
        } else {
            std::array::from_fn(|i| (self.min[i] + self.max[i]) * 0.5)
        }
    }
    pub fn min(&self) -> Vec3 {
        self.min
    }
    pub fn max(&self) -> Vec3 {
        self.max
    }

    pub fn size(&self) -> f32 {
        if self.is_empty() {
            1.0
        } else {
            let [x, y, z] = sub(self.max, self.min);
            x.max(y.max(z))
        }
    }

    pub fn half_extent_along(&self, direction: Vec3) -> f32 {
        if self.is_empty() {
            0.5
        } else {
            0.5 * dot(direction.map(f32::abs), sub(self.max, self.min))
        }
    }

    pub fn shape_hash(&self) -> i64 {
        *self.hash.get_or_init(|| {
            fn add(h: i64, x: f32, multiplier: i64) -> i64 {
                h.wrapping_mul(multiplier)
                    .wrapping_add(i64::from(float_bits(x)))
            }
            let n = self.count();
            let mut h = n as i64;
            for x in self.min.into_iter().chain(self.max) {
                h = add(h, x, 1_000_003);
            }
            for quad in self.quads.iter().step_by((n / 16).max(1)) {
                let kind = match quad.kind {
                    QuadKind::Face => 0,
                    QuadKind::Solid => 1,
                    QuadKind::Cover => 2,
                };
                h = h
                    .wrapping_mul(31)
                    .wrapping_add(kind + if quad.see_through { 7 } else { 0 });
                for (p, t) in quad.xyz.into_iter().zip(quad.uv) {
                    for x in p {
                        h = add(h, x, 1_000_003);
                    }
                    for x in t {
                        h = add(h, x, 31);
                    }
                }
            }
            h
        })
    }
}

impl EmissionMesh for Mesh {
    fn bounds(&self) -> Option<[Vec3; 2]> {
        (!self.is_empty()).then_some([self.min, self.max])
    }
    fn quad_count(&self) -> usize {
        self.count()
    }
    fn quad_kind(&self, index: usize) -> QuadKind {
        self.quads[index].kind
    }
    fn surface(&self, index: usize) -> QuadSurface {
        let quad = &self.quads[index];
        QuadSurface {
            xyz: quad.xyz,
            uv: quad.uv,
        }
    }
}
