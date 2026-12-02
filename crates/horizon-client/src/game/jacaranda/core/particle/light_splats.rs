//! Project colored light onto exposed block boxes, without allocating geometry.

use super::super::color::Argb;
use super::{LightSource, distance_squared};

const THIN_FLOOR: f64 = 0.2;
const LIFT: f32 = 0.004;
pub const MAX_BOXES: usize = 16;

#[derive(Clone, Copy, Debug, Default)]
pub struct BlockBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl BlockBox {
    pub const FULL: Self = Self {
        min: [0.0; 3],
        max: [1.0; 3],
    };
}

pub trait Blocks {
    fn solid(&self, at: [i32; 3]) -> bool;
    fn ambient(&self, at: [i32; 3]) -> f32;

    fn boxes(&self, at: [i32; 3], into: &mut [BlockBox; MAX_BOXES]) -> usize {
        if self.solid(at) {
            into[0] = BlockBox::FULL;
            1
        } else {
            0
        }
    }

    fn brightness(&self, _at: [i32; 3]) -> f32 {
        0.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LightQuad {
    pub xyz: [[f32; 3]; 4],
    pub colors: [Argb; 4],
    pub normal: [i32; 3],
}

pub struct LightSplats;

impl LightSplats {
    /// Noncolliding shapes can receive light if they form a thin, whole-block floor.
    pub fn thin_floor(min: [f64; 3], max: [f64; 3]) -> Option<f32> {
        (min.into_iter().all(|v| v <= 0.001)
            && max[0] >= 0.999
            && max[2] >= 0.999
            && (0.01..=THIN_FLOOR).contains(&max[1]))
        .then_some(max[1] as f32)
    }

    /// Visit the lights in priority order. The budget counts faces with visible
    /// light, not the individual quads emitted when a face is subdivided.
    pub fn build<'a>(
        lights: impl IntoIterator<Item = &'a LightSource>,
        camera: [f64; 3],
        blocks: &impl Blocks,
        strength: f32,
        max_faces: usize,
        sink: &mut impl FnMut(LightQuad),
    ) -> usize {
        let mut pass = Pass {
            blocks,
            camera,
            faces_left: max_faces,
            sink,
        };
        for light in lights {
            if pass.faces_left == 0 {
                break;
            }
            pass.light(light, strength);
        }
        max_faces - pass.faces_left
    }
}

struct Pass<'a, B, S> {
    blocks: &'a B,
    camera: [f64; 3],
    faces_left: usize,
    sink: &'a mut S,
}

impl<B: Blocks, S: FnMut(LightQuad)> Pass<'_, B, S> {
    fn light(&mut self, source: &LightSource, strength: f32) {
        let radius = source.radius.max(1.0);
        let r = radius.ceil() as i32;
        let center = source.position.map(|p| p.floor() as i32);
        let power = strength * source.strength * (1.0 - 0.75 * self.blocks.ambient(center));
        if power <= 0.01 {
            return;
        }
        let reach_squared = (f64::from(radius) + 0.9).powi(2);
        let range = |k: usize| center[k].saturating_sub(r)..=center[k].saturating_add(r);
        let mut boxes = [BlockBox::default(); MAX_BOXES];
        let mut near = [BlockBox::default(); MAX_BOXES];
        for x in range(0) {
            for y in range(1) {
                for z in range(2) {
                    let at = [x, y, z];
                    let middle = at.map(|p| f64::from(p) + 0.5);
                    if distance_squared(middle, source.position) > reach_squared {
                        continue;
                    }
                    let n = self.blocks.boxes(at, &mut boxes).min(MAX_BOXES);
                    if n == 0 {
                        continue;
                    }
                    let power = power * (1.0 - 0.65 * self.blocks.brightness(at).clamp(0.0, 1.0));
                    for (i, &bounds) in boxes[..n].iter().enumerate() {
                        for (axis, sign) in [(1, 1), (1, -1), (0, 1), (0, -1), (2, 1), (2, -1)] {
                            let face = Face::new(at, bounds, axis, sign);
                            let along = face.light_along(source);
                            if along <= 0.0
                                || face.covered_within(&boxes[..n], i)
                                || face.covered_by_neighbor(self.blocks, &mut near)
                            {
                                continue;
                            }
                            if self.draw_face(source, face, along, radius, power) {
                                self.faces_left -= 1;
                                if self.faces_left == 0 {
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn draw_face(
        &mut self,
        source: &LightSource,
        face: Face,
        along: f64,
        radius: f32,
        power: f32,
    ) -> bool {
        let cells = if along < 0.4 {
            4
        } else if along < 0.8 {
            3
        } else if along < 1.6 {
            2
        } else {
            1
        };
        let row = cells + 1;
        let [u, v] = face.tangent;
        let step = |axis: usize, i: usize| {
            let lo = face.bounds.min[axis];
            lo + (face.bounds.max[axis] - lo) * i as f32 / cells as f32
        };
        let mut xyz = [[0.0; 3]; 25];
        let mut colors = [Argb::TRANSPARENT; 25];
        let mut lit = [false; 25];
        let mut any = false;
        let r2 = f64::from(radius * radius);
        let [r, g, b] = source.rgb;
        let mut base = face.block.map(f64::from);
        base[face.axis] += f64::from(face.plane) + f64::from(face.sign as f32 * LIFT);
        for j in 0..=cells {
            let y = base[v] + f64::from(step(v, j));
            for i in 0..=cells {
                let mut p = base;
                p[u] += f64::from(step(u, i));
                p[v] = y;
                let idx = j * row + i;
                xyz[idx] = std::array::from_fn(|k| (p[k] - self.camera[k]) as f32);
                let d2 = distance_squared(source.position, p);
                let alpha = if d2 < r2 {
                    let d = d2.sqrt();
                    let facing = (((source.position[face.axis] - p[face.axis])
                        * f64::from(face.sign))
                        / d.max(1e-4))
                    .max(0.0) as f32;
                    let fall = 1.0 - d as f32 / radius;
                    let fall = fall * fall * (3.0 - 2.0 * fall);
                    power * fall * (0.35 + 0.65 * facing)
                } else {
                    0.0
                };
                lit[idx] = alpha > 0.004;
                any |= lit[idx];
                colors[idx] = Argb::of_float(alpha.min(1.0), r, g, b);
            }
        }
        if !any {
            return false;
        }
        let mut normal = [0; 3];
        normal[face.axis] = face.sign;
        let outward = (face.axis != 1) == (face.sign > 0);
        for j in 0..cells {
            for i in 0..cells {
                let a = j * row + i;
                let mut corners = [a, a + 1, a + row + 1, a + row];
                if corners.iter().any(|&c| lit[c]) {
                    if !outward {
                        corners.reverse();
                    }
                    (self.sink)(LightQuad {
                        xyz: corners.map(|c| xyz[c]),
                        colors: corners.map(|c| colors[c]),
                        normal,
                    });
                }
            }
        }
        true
    }
}

#[derive(Clone, Copy)]
struct Face {
    block: [i32; 3],
    bounds: BlockBox,
    axis: usize,
    sign: i32,
    tangent: [usize; 2],
    plane: f32,
}

impl Face {
    fn new(block: [i32; 3], bounds: BlockBox, axis: usize, sign: i32) -> Self {
        let tangent = match axis {
            0 => [1, 2],
            1 => [0, 2],
            _ => [0, 1],
        };
        let plane = (if sign > 0 { bounds.max } else { bounds.min })[axis];
        Self {
            block,
            bounds,
            axis,
            sign,
            tangent,
            plane,
        }
    }

    fn light_along(self, source: &LightSource) -> f64 {
        let plane = f64::from(self.block[self.axis]) + f64::from(self.plane);
        (source.position[self.axis] - plane) * f64::from(self.sign)
    }

    fn covered_within(self, boxes: &[BlockBox], own: usize) -> bool {
        boxes.iter().enumerate().any(|(i, &bounds)| {
            i != own && (self.near_side(bounds) - self.plane).abs() < 0.001 && self.spans(bounds)
        })
    }

    fn covered_by_neighbor(self, blocks: &impl Blocks, near: &mut [BlockBox; MAX_BOXES]) -> bool {
        if (self.sign > 0 && self.plane < 0.999) || (self.sign < 0 && self.plane > 0.001) {
            return false;
        }
        let mut at = self.block;
        let Some(k) = at[self.axis].checked_add(self.sign) else {
            return false;
        };
        at[self.axis] = k;
        let n = blocks.boxes(at, near).min(MAX_BOXES);
        near[..n].iter().any(|&bounds| {
            let touches = if self.sign > 0 {
                self.near_side(bounds) <= 0.001
            } else {
                self.near_side(bounds) >= 0.999
            };
            touches && self.spans(bounds)
        })
    }

    fn near_side(self, bounds: BlockBox) -> f32 {
        (if self.sign > 0 {
            bounds.min
        } else {
            bounds.max
        })[self.axis]
    }

    fn spans(self, bounds: BlockBox) -> bool {
        self.tangent.into_iter().all(|k| {
            bounds.min[k] <= self.bounds.min[k] + 0.001
                && bounds.max[k] >= self.bounds.max[k] - 0.001
        })
    }
}
