//! Projected front faces, mask-aware occlusion and behind-model depth fitting.

use super::super::super::particle::QuadKind;
use super::super::{
    FxFrame, Mesh, Quad,
    math::{Vec3, cross, dot, length, lerp, midpoint, offset, sub},
};
use super::{farthest_corner, near_depth, pixels, screen_size};
use std::{cell::Cell, ops::RangeInclusive};

pub(super) const FAR_GAP: f32 = 0.002;
const PROJECT_NEAR: f32 = 1.0e-4;
const MAX_CELLS: usize = 16 * 16;
pub(super) type OutlineDepth = [f32; MAX_CELLS];

pub(super) fn empty_outline_depth() -> OutlineDepth {
    [0.0; MAX_CELLS]
}

#[derive(Clone, Copy)]
pub(super) struct Rect {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Rect {
    pub fn empty() -> Self {
        Self {
            min: [f32::MAX; 2],
            max: [-f32::MAX; 2],
        }
    }

    fn include(&mut self, point: [f32; 2]) {
        for (axis, v) in point.into_iter().enumerate() {
            self.min[axis] = self.min[axis].min(v);
            self.max[axis] = self.max[axis].max(v);
        }
    }

    fn overlaps(self, rhs: Self) -> bool {
        (0..2).all(|axis| self.min[axis] <= rhs.max[axis] && self.max[axis] >= rhs.min[axis])
    }

    fn contains(self, p: [f32; 2]) -> bool {
        (0..2).all(|i| self.min[i] <= p[i] && p[i] <= self.max[i])
    }
}

pub(super) fn project(frame: &FxFrame, point: Vec3) -> Option<[f32; 2]> {
    if frame.eye_known {
        let d = sub(point, frame.eye);
        let w = dot(d, frame.forward);
        if w <= PROJECT_NEAR {
            return None;
        }
        Some([dot(d, frame.right) / w, dot(d, frame.up) / w])
    } else {
        Some([dot(point, frame.right), dot(point, frame.up)])
    }
}

fn perspective_bounds(points: &[Vec3], frame: &FxFrame) -> Option<(Rect, f32, f32)> {
    let mut rect = Rect::empty();
    let mut near = f32::MAX;
    let mut far: f32 = 0.0;
    for &p in points {
        let d = sub(p, frame.eye);
        let w = dot(d, frame.forward);
        if w <= PROJECT_NEAR {
            return None;
        }
        rect.include([dot(d, frame.right) / w, dot(d, frame.up) / w]);
        near = near.min(w);
        far = far.max(w);
    }
    Some((rect, near, far))
}

#[derive(Clone, Copy)]
pub(super) struct Projected {
    pub bounds: Rect,
    pub corners: [[f32; 2]; 4],
}

#[derive(Clone, Copy, Default)]
enum Face {
    #[default]
    Back,
    Near,
    Boxed(Projected),
}

#[derive(Default)]
pub(super) struct Screen {
    faces: Vec<Face>,
    near: Vec<usize>,
    cells: usize,
    pub origin: [f32; 2],
    pub step: [f32; 2],
    starts: Vec<usize>,
    owners: Vec<usize>,
    cursor: Vec<usize>,
    depth: Vec<f32>,
    depth_ready: bool,
    seen: Vec<Cell<u32>>,
    stamp: Cell<u32>,
}

impl Screen {
    pub fn build(&mut self, mesh: &Mesh, frame: &FxFrame) {
        self.faces.clear();
        self.near.clear();
        let mut bounds = Rect::empty();
        let mut boxed = 0;
        for (i, q) in mesh.quads().iter().enumerate() {
            let ray = if frame.eye_known {
                sub(q.xyz[0], frame.eye)
            } else {
                frame.ray
            };
            if dot(q.normal, ray) >= 0.0 {
                self.faces.push(Face::Back);
                continue;
            }
            let mut corners = [[0.0; 2]; 4];
            if q.xyz.iter().zip(&mut corners).all(|(&p, out)| {
                project(frame, p).is_some_and(|xy| {
                    *out = xy;
                    true
                })
            }) {
                let mut rect = Rect::empty();
                for xy in corners {
                    rect.include(xy);
                }
                bounds.include(rect.min);
                bounds.include(rect.max);
                boxed += 1;
                self.faces.push(Face::Boxed(Projected {
                    bounds: rect,
                    corners,
                }));
            } else {
                self.faces.push(Face::Near);
                self.near.push(i);
            }
        }
        let size = screen_size(mesh, frame);
        self.cells = if boxed == 0 {
            1
        } else if size < 48.0 {
            2
        } else if size < 96.0 {
            4
        } else if size < 160.0 {
            8
        } else {
            ((boxed as f32).sqrt() as usize * 2).clamp(12, 16)
        };
        if boxed == 0 {
            self.origin = [0.0; 2];
            self.step = [1.0; 2];
        } else {
            self.origin = bounds.min;
            self.step = std::array::from_fn(|i| {
                ((bounds.max[i] - bounds.min[i]) / self.cells as f32).max(1.0e-9)
            });
        }
        let total = self.cells * self.cells;
        self.starts.clear();
        self.starts.resize(total + 1, 0);
        // A compact row-major list of faces per cell, in original mesh order.
        for face in &self.faces {
            if let Face::Boxed(p) = face {
                for cell in self.indices(p.bounds) {
                    self.starts[cell + 1] += 1;
                }
            }
        }
        for k in 0..total {
            self.starts[k + 1] += self.starts[k];
        }
        self.cursor.clear();
        self.cursor.extend_from_slice(&self.starts[..total]);
        self.owners.resize(self.starts[total], 0);
        for (q, face) in self.faces.iter().enumerate() {
            if let Face::Boxed(p) = face {
                for cell in self.indices(p.bounds) {
                    self.owners[self.cursor[cell]] = q;
                    self.cursor[cell] += 1;
                }
            }
        }
        self.depth.clear();
        self.depth.resize(total, 0.0);
        self.depth_ready = false;
        self.seen.resize_with(mesh.count(), Cell::default);
    }

    pub fn depths(&mut self, mesh: &Mesh, frame: &FxFrame) {
        if !frame.eye_known || self.depth_ready {
            return;
        }
        for i in 0..self.faces.len() {
            let Face::Boxed(p) = self.faces[i] else {
                continue;
            };
            let q = &mesh.quads()[i];
            let w = q.xyz.map(|point| near_depth(point, frame));
            let wmin = w.into_iter().fold(f32::MAX, f32::min);
            let wmax = w.into_iter().fold(-f32::MAX, f32::max);
            let k = dot(q.normal, sub(q.xyz[0], frame.eye));
            let nf = dot(q.normal, frame.forward);
            let nr = dot(q.normal, frame.right);
            let nu = dot(q.normal, frame.up);
            let [xs, ys] = self.ranges(p.bounds);
            let single = xs.start() == xs.end() && ys.start() == ys.end();
            for j in ys {
                for i in xs.clone() {
                    let cell = j * self.cells + i;
                    let deep = if single {
                        wmax
                    } else {
                        let a0 = self.origin[0] + i as f32 * self.step[0];
                        let b0 = self.origin[1] + j as f32 * self.step[1];
                        let a1 = a0 + self.step[0];
                        let b1 = b0 + self.step[1];
                        let corners = [[a0, b0], [a1, b0], [a1, b1], [a0, b1]];
                        let cut = if corners.into_iter().all(|xy| inside(&p.corners, xy)) {
                            Polygon::quad(corners)
                        } else {
                            let mut poly = Polygon::quad(p.corners);
                            for (axis, edge, sign) in
                                [(0, a0, 1.0), (0, a1, -1.0), (1, b0, 1.0), (1, b1, -1.0)]
                            {
                                poly = poly
                                    .clip(|v| (v[axis] - edge) * sign, Crossing::Axis(axis, edge));
                            }
                            poly
                        };
                        if cut.len == 0 {
                            continue;
                        }
                        let mut best = -f32::MAX;
                        for &[a, b] in cut.points() {
                            if best >= wmax {
                                break;
                            }
                            let den = nf + a * nr + b * nu;
                            let w = if den.abs() < 1.0e-6 { wmax } else { k / den };
                            best = best.max(if w > 0.0 { w } else { wmax });
                        }
                        best.max(wmin).min(wmax)
                    };
                    self.depth[cell] = self.depth[cell].max(deep);
                }
            }
        }
        self.depth_ready = true;
    }

    pub fn depth_ready(&self) -> bool {
        self.depth_ready
    }

    pub fn boxes(&self) -> impl Iterator<Item = (usize, Projected)> + '_ {
        self.faces.iter().enumerate().filter_map(|(i, face)| {
            if let Face::Boxed(rect) = *face {
                Some((i, rect))
            } else {
                None
            }
        })
    }

    pub fn span(&self) -> [f32; 2] {
        self.step.map(|s| s * self.cells as f32)
    }

    fn bounds(&self) -> Rect {
        let span = self.span();
        Rect {
            min: self.origin,
            max: std::array::from_fn(|i| self.origin[i] + span[i]),
        }
    }

    fn cell(&self, axis: usize, coord: f32) -> usize {
        let i = ((coord - self.origin[axis]) / self.step[axis]).floor();
        (i as usize).min(self.cells - 1)
    }

    fn ranges(&self, bounds: Rect) -> [RangeInclusive<usize>; 2] {
        std::array::from_fn(|axis| {
            self.cell(axis, bounds.min[axis])..=self.cell(axis, bounds.max[axis])
        })
    }

    fn indices(&self, bounds: Rect) -> impl Iterator<Item = usize> + use<> {
        let [xs, ys] = self.ranges(bounds);
        let cells = self.cells;
        ys.flat_map(move |y| xs.clone().map(move |x| y * cells + x))
    }

    fn owners(&self, cell: usize) -> &[usize] {
        &self.owners[self.starts[cell]..self.starts[cell + 1]]
    }

    pub fn covered(
        &self,
        mesh: &Mesh,
        frame: &FxFrame,
        point: Vec3,
        ignore: impl Fn(usize) -> bool,
    ) -> bool {
        let Some(xy) = project(frame, point) else {
            return false;
        };
        if !self.bounds().contains(xy) {
            return false;
        }
        let cell = self.cell(1, xy[1]) * self.cells + self.cell(0, xy[0]);
        self.owners(cell).iter().copied().any(|i| {
            let Face::Boxed(p) = self.faces[i] else {
                return false;
            };
            let q = &mesh.quads()[i];
            !ignore(i)
                && p.bounds.contains(xy)
                && inside(&p.corners, xy)
                && (q.kind != QuadKind::Face || opaque_at(q, point, frame))
        })
    }

    fn deepest(&self, rect: Rect, outline: Option<&OutlineDepth>) -> f32 {
        if !rect.overlaps(self.bounds()) {
            return 0.0;
        }
        self.indices(rect).fold(0.0, |depth, cell| {
            depth
                .max(self.depth[cell])
                .max(outline.map_or(0.0, |values| values[cell]))
        })
    }

    pub fn note_outline(&self, outline: &mut OutlineDepth, points: &[Vec3; 4], frame: &FxFrame) {
        if let Some((rect, _, deep)) = perspective_bounds(points, frame)
            && rect.overlaps(self.bounds())
        {
            for cell in self.indices(rect) {
                outline[cell] = outline[cell].max(deep);
            }
        }
    }

    pub fn depth_fit(&self, points: &[Vec3], frame: &FxFrame) -> Option<Fit> {
        let (rect, near, _) = perspective_bounds(points, frame)?;
        Some(Fit::behind(self.deepest(rect, None), near))
    }

    pub fn disc_fit(
        &self,
        center: Vec3,
        radius: f32,
        plane: f32,
        frame: &FxFrame,
        outline: Option<&OutlineDepth>,
        reach: f32,
    ) -> Fit {
        let d = sub(center, frame.eye);
        let a = dot(d, frame.right) / plane;
        let b = dot(d, frame.up) / plane;
        let r = radius / plane;
        let grow = if outline.is_none() {
            reach / plane
        } else {
            0.0
        };
        let deep = self.deepest(
            Rect {
                min: [a - r - grow, b - r - grow],
                max: [a + r + grow, b + r + grow],
            },
            outline,
        );
        let deep = if deep > 0.0 && outline.is_none() {
            deep + reach
        } else {
            deep
        };
        Fit::behind(deep, plane)
    }

    /// If a strip crosses the projection plane, clip model faces against the
    /// eye-to-strip cone rather than using unbounded projected coordinates.
    pub fn cone_fit(
        &self,
        mesh: &Mesh,
        frame: &FxFrame,
        quad: [Vec3; 4],
        normal: Vec3,
    ) -> Option<Fit> {
        let d0 = sub(quad[0], frame.eye);
        let denom = dot(normal, d0);
        if denom.abs() < 1.0e-5 * length(d0).max(1.0e-6) {
            return None;
        }
        let middle = sub(midpoint(quad), frame.eye);
        let cone = std::array::from_fn::<_, 4, _>(|i| {
            let n = cross(sub(quad[i], frame.eye), sub(quad[(i + 1) & 3], frame.eye));
            if dot(n, middle) < 0.0 {
                n.map(|x| -x)
            } else {
                n
            }
        });
        let mut best: f32 = 0.0;
        let mut clip = |index: usize| {
            let mut poly = Polygon::quad(mesh.quads()[index].xyz);
            for p in cone {
                poly = poly.clip(|v| dot(p, sub(v, frame.eye)), Crossing::Plane);
                if poly.len == 0 {
                    return;
                }
            }
            for &p in poly.points() {
                best = best.max(dot(normal, sub(p, frame.eye)) / denom);
            }
        };
        if let Some((rect, _, _)) = perspective_bounds(&quad, frame) {
            for &q in &self.near {
                clip(q);
            }
            let mut stamp = self.stamp.get().wrapping_add(1);
            if stamp == 0 {
                for s in &self.seen {
                    s.set(0);
                }
                stamp = 1;
            }
            self.stamp.set(stamp);
            for q in self
                .indices(rect)
                .flat_map(|cell| self.owners(cell).iter().copied())
            {
                if self.seen[q].replace(stamp) == stamp {
                    continue;
                }
                if let Face::Boxed(p) = self.faces[q]
                    && p.bounds.overlaps(rect)
                {
                    clip(q);
                }
            }
        } else {
            for (q, face) in self.faces.iter().enumerate() {
                if !matches!(face, Face::Back) {
                    clip(q);
                }
            }
        }
        Some(Fit::scale(
            (best + FAR_GAP / length(middle).max(1.0e-4)).max(1.0),
        ))
    }
}

fn inside(corners: &[[f32; 2]; 4], [a, b]: [f32; 2]) -> bool {
    let mut sign = 0;
    for i in 0..4 {
        let [x, y] = corners[i];
        let [xx, yy] = corners[(i + 1) & 3];
        let t = (xx - x) * (b - y) - (yy - y) * (a - x);
        if t == 0.0 {
            continue;
        }
        let next = if t > 0.0 { 1 } else { -1 };
        if sign != 0 && sign != next {
            return false;
        }
        sign = next;
    }
    sign != 0
}

pub(super) fn opaque_at(quad: &Quad, point: Vec3, frame: &FxFrame) -> bool {
    let o = quad.xyz[0];
    let (start, dir) = if frame.eye_known {
        (frame.eye, sub(point, frame.eye))
    } else {
        (point, frame.ray)
    };
    let den = dot(quad.normal, dir);
    if den.abs() < 1.0e-9 {
        return true;
    }
    let k = dot(quad.normal, sub(o, start)) / den;
    let p = sub(offset(start, dir, k), o);
    let a = sub(quad.xyz[1], o);
    let b = sub(quad.xyz[3], o);
    let (aa, bb, ab, pa, pb) = (dot(a, a), dot(b, b), dot(a, b), dot(p, a), dot(p, b));
    let det = aa * bb - ab * ab;
    if det.abs() < 1.0e-12 {
        return true;
    }
    let s = (pa * bb - pb * ab) / det;
    let t = (pb * aa - pa * ab) / det;
    let [uv0, uv1, _, uv3] = quad.uv;
    let [u, v] = std::array::from_fn(|i| uv0[i] + (uv1[i] - uv0[i]) * s + (uv3[i] - uv0[i]) * t);
    frame.mask().alpha(u, v) >= super::FILLED_ALPHA
}

/// Stack-only convex polygon clipping. A clipped quad has at most eight
/// corners after four half-space cuts; spare slots cover boundary duplicates.
#[derive(Clone, Copy)]
struct Polygon<const N: usize> {
    array: [[f32; N]; 12],
    len: usize,
}

#[derive(Clone, Copy)]
enum Crossing {
    Axis(usize, f32),
    Plane,
}

impl<const N: usize> Polygon<N> {
    fn quad(quad: [[f32; N]; 4]) -> Self {
        let mut array = [[0.0; N]; 12];
        array[..4].copy_from_slice(&quad);
        Self { array, len: 4 }
    }
    fn points(&self) -> &[[f32; N]] {
        &self.array[..self.len]
    }
    fn clip(&self, side: impl Fn([f32; N]) -> f32, crossing: Crossing) -> Self {
        let mut out = Self {
            array: [[0.0; N]; 12],
            len: 0,
        };
        for (i, &a) in self.points().iter().enumerate() {
            let b = self.array[(i + 1) % self.len];
            let (da, db) = (side(a), side(b));
            if da >= 0.0 && out.len < out.array.len() {
                out.array[out.len] = a;
                out.len += 1;
            }
            if (da >= 0.0) != (db >= 0.0) && out.len < out.array.len() {
                let t = match crossing {
                    Crossing::Axis(axis, edge) => (edge - a[axis]) / (b[axis] - a[axis]),
                    Crossing::Plane => da / (da - db),
                };
                out.array[out.len] = lerp(a, b, t);
                out.len += 1;
            }
        }
        out
    }
}

#[derive(Clone, Copy)]
pub(super) enum Fit {
    None,
    Scale(f32),
    Shift(f32),
}

impl Fit {
    pub fn scale(s: f32) -> Self {
        if s == 1.0 { Self::None } else { Self::Scale(s) }
    }
    pub fn shift(s: f32) -> Self {
        if s == 0.0 { Self::None } else { Self::Shift(s) }
    }
    pub fn behind(deep: f32, near: f32) -> Self {
        if deep <= 0.0 {
            Self::None
        } else {
            Self::scale(((deep + FAR_GAP) / near).max(1.0))
        }
    }
    pub fn apply(self, p: Vec3, frame: &FxFrame) -> Vec3 {
        match self {
            Self::None => p,
            Self::Scale(s) => offset(frame.eye, sub(p, frame.eye), s),
            Self::Shift(s) => offset(p, frame.ray, s),
        }
    }
    pub fn shell(mesh: &Mesh, reach: f32, frame: &FxFrame) -> Option<Self> {
        if !frame.view_known {
            return Some(Self::None);
        }
        let lo = mesh.min().map(|x| x - reach);
        let hi = mesh.max().map(|x| x + reach);
        if frame.eye_known {
            let nearest =
                std::array::from_fn(|i| lo[i].max(hi[i].min(frame.eye[i])) - frame.eye[i]);
            let near = length(nearest);
            if near < 0.001 {
                return None;
            }
            Some(Self::scale(
                ((farthest_corner(mesh, frame) + FAR_GAP) / near).max(1.0),
            ))
        } else {
            let near = dot(
                std::array::from_fn(|i| if frame.ray[i] >= 0.0 { lo[i] } else { hi[i] }),
                frame.ray,
            );
            Some(Self::shift(
                (farthest_corner(mesh, frame) - near + FAR_GAP).max(0.0),
            ))
        }
    }
}
