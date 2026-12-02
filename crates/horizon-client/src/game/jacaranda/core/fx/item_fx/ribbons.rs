//! Outline the exposed shell edges and close their ends in screen space.

use std::sync::LazyLock;

use super::super::{
    Material, Quad,
    math::{Vec3, add, cross, dot, length, lerp, midpoint, offset, scale, sub},
};
use super::{
    OutlineInk, View,
    groups::{edge_across, faces_camera, packed_point},
    nearer_than_near, pixels,
    projection::Fit,
};

#[derive(Clone, Copy)]
struct Edge {
    face: usize,
    start: usize,
    across: Vec3,
}

impl Edge {
    fn next(self) -> usize {
        (self.start + 1) & 3
    }

    fn corners(self, quad: &Quad) -> [Vec3; 2] {
        [quad.xyz[self.start], quad.xyz[self.next()]]
    }
}

#[derive(Clone, Copy)]
struct End {
    edge: Edge,
    at_end: bool,
    key: i64,
    next: Option<usize>,
    used: bool,
}

impl End {
    fn corner(self, quad: &Quad) -> Vec3 {
        self.edge.corners(quad)[usize::from(self.at_end)]
    }
    fn other(self, quad: &Quad) -> Vec3 {
        self.edge.corners(quad)[usize::from(!self.at_end)]
    }
    fn t(self) -> f32 {
        if self.at_end { 1.0 } else { 0.0 }
    }
}

#[derive(Default)]
pub(super) struct Ends {
    entries: Vec<End>,
    slots: Vec<Option<usize>>,
}

impl Ends {
    fn add(&mut self, view: &View<'_>, edge: Edge, at_end: bool) {
        let quad = &view.mesh.quads()[edge.face];
        let point = edge.corners(quad)[usize::from(at_end)];
        let unit = view.mesh.size().max(1.0e-6) * 1.0e-4;
        let key = packed_point(sub(point, view.mesh.min()).map(|x| x / unit));
        self.entries.push(End {
            edge,
            at_end,
            key,
            next: None,
            used: false,
        });
    }

    fn link(&mut self) {
        let capacity = (self.entries.len() * 2).max(4).next_power_of_two();
        let mask = capacity - 1;
        self.slots.clear();
        self.slots.resize(capacity, None);
        for i in 0..self.entries.len() {
            let key = self.entries[i].key;
            let mut slot = ((key.wrapping_mul(-7046029254386353131) as u64 >> 40) as usize) & mask;
            while self.slots[slot].is_some_and(|j| self.entries[j].key != key) {
                slot = (slot + 1) & mask;
            }
            self.entries[i].used = false;
            self.entries[i].next = self.slots[slot];
            self.slots[slot] = Some(i);
        }
    }

    fn caps(&mut self, pass: &mut RibbonPass<'_, '_, '_>, width: f32) {
        if self.entries.is_empty() {
            return;
        }
        self.link();
        for &head in &self.slots {
            let mut node = head;
            while let Some(i) = node {
                let a = self.entries[i];
                node = a.next;
                if a.used {
                    continue;
                }
                let mut next = a.next;
                while let Some(j) = next {
                    let b = self.entries[j];
                    next = b.next;
                    if !b.used && (a.edge.face != b.edge.face || a.edge.start != b.edge.start) {
                        self.entries[i].used = true;
                        self.entries[j].used = true;
                        pass.join(a, b, width);
                        break;
                    }
                }
            }
            let mut node = head;
            while let Some(i) = node {
                let end = self.entries[i];
                node = end.next;
                if !end.used {
                    pass.cap(end, width);
                }
            }
        }
    }
}

pub(super) fn draw(view: &mut View<'_>, ends: &mut Ends, ink: &mut OutlineInk<'_>) {
    if view.parts.shell.is_empty() {
        return;
    }
    let width = ink.width;
    let Some(fit) = Fit::shell(view.mesh, width, view.frame) else {
        return;
    };
    let mut pass = RibbonPass {
        view,
        ink,
        fit,
        material: Material::Outline,
    };
    let step = pixels(pass.view.mesh, pass.view.frame, 3.0);
    for material in [Material::Outline, Material::OutlineGlint] {
        if material == Material::OutlineGlint && !pass.ink.glint {
            break;
        }
        pass.material = material;
        ends.entries.clear();
        for &i in &pass.view.parts.shell {
            pass.face(i, ends, width, step);
        }
        ends.caps(&mut pass, width);
        if material == Material::Outline && pass.ink.edge > 0.0 {
            pass.material = Material::OutlineEdge;
            let reach = width + pass.ink.edge;
            ends.caps(&mut pass, reach);
        }
    }
}

struct RibbonPass<'a, 'view, 'sink> {
    view: &'a mut View<'view>,
    ink: &'a mut OutlineInk<'sink>,
    fit: Fit,
    material: Material,
}

impl RibbonPass<'_, '_, '_> {
    fn face(&mut self, i: usize, ends: &mut Ends, width: f32, step: f32) {
        let f = self.view.frame;
        let quad = &self.view.mesh.quads()[i];
        if !faces_camera(quad, f) {
            return;
        }
        for e in 0..4 {
            if f.view_known && !self.view.parts.silhouette[i][e] {
                continue;
            }
            let Some(across) = edge_across(quad, e, f) else {
                continue;
            };
            let edge = Edge {
                face: i,
                start: e,
                across,
            };
            if !f.view_known {
                self.ribbon(edge, [0.0, 1.0], width);
                continue;
            }
            let [a, b] = edge.corners(quad);
            let d = sub(b, a);
            let len = length(d);
            let n = (len / width.max(step).max(1.0e-4)).ceil().clamp(1.0, 64.0) as usize;
            let mut start = None;
            for k in 0..=n {
                let open = k < n && {
                    let t = (k as f32 + 0.5) / n as f32;
                    let p = offset(offset(a, d, t), across, width * 0.5);
                    !self.view.covered(p, None)
                        && !nearer_than_near(p, f)
                        && self.view.outer_at(p, across, d.map(|x| x / len), None)
                };
                if open {
                    start.get_or_insert(k);
                } else if let Some(start) = start.take() {
                    let lo = if start == 0 {
                        0.0
                    } else {
                        (start as f32 - 0.5) / n as f32
                    };
                    let hi = if k == n {
                        1.0
                    } else {
                        (k as f32 + 0.5) / n as f32
                    };
                    let pieces = (k - start).div_ceil(4).max(1);
                    for p in 0..pieces {
                        self.ribbon(
                            edge,
                            [
                                lo + (hi - lo) * p as f32 / pieces as f32,
                                lo + (hi - lo) * (p + 1) as f32 / pieces as f32,
                            ],
                            width,
                        );
                    }
                    if start == 0 {
                        ends.add(self.view, edge, false);
                    }
                    if k == n {
                        ends.add(self.view, edge, true);
                    }
                }
            }
        }
    }

    fn ribbon(&mut self, edge: Edge, [t0, t1]: [f32; 2], width: f32) {
        let [a, b] = edge.corners(&self.view.mesh.quads()[edge.face]);
        let p = lerp(a, b, t0);
        let q = lerp(a, b, t1);
        let positions = |inner, outer| {
            [
                offset(p, edge.across, inner),
                offset(q, edge.across, inner),
                offset(q, edge.across, outer),
                offset(p, edge.across, outer),
            ]
        };
        let t = [t0, t1, t1, t0];
        self.piece(edge, positions(-super::EDGE_INSET, width), t, None);
        if self.material == Material::Outline && self.ink.edge > 0.0 {
            let sample = self.ink.edge;
            self.material = Material::OutlineEdge;
            self.piece(
                edge,
                positions(width - sample * 0.25, width + sample),
                t,
                None,
            );
            self.material = Material::Outline;
        }
    }

    fn join(&mut self, a: End, b: End, width: f32) {
        let qa = &self.view.mesh.quads()[a.edge.face];
        let qb = &self.view.mesh.quads()[b.edge.face];
        let p = a.corner(qa);
        let m1 = a.edge.across;
        let m2 = b.edge.across;
        if dot(sub(b.other(qb), p), m1) >= 0.0 || dot(sub(a.other(qa), p), m2) >= 0.0 {
            return;
        }
        let mid = add(m1, m2);
        let len = length(mid);
        if len < 1.0e-6
            || self
                .view
                .covered(offset(p, mid.map(|v| v / len), width * 0.5), None)
        {
            return;
        }
        let c = dot(m1, m2);
        let reach = if c < -0.5 {
            width * 0.5
        } else {
            width / (1.0 + c)
        };
        let pts = [
            p,
            offset(p, m1, width),
            offset(p, mid, reach),
            offset(p, m2, width),
        ];
        let held = self.hold_depth(&pts);
        self.piece(a.edge, pts, [a.t(); 4], held);
    }

    fn cap(&mut self, end: End, width: f32) {
        let f = self.view.frame;
        let quad = &self.view.mesh.quads()[end.edge.face];
        let p = end.corner(quad);
        let [a, b] = end.edge.corners(quad);
        let m = end.edge.across;
        let ray = if f.view_known && f.eye_known {
            sub(p, f.eye)
        } else {
            f.ray
        };
        let along = cross(m, ray);
        let len = length(along);
        if len < 1.0e-12 {
            return;
        }
        let mut along = along.map(|v| v / len);
        if dot(along, sub(b, a)) * if end.at_end { 1.0 } else { -1.0 } < 0.0 {
            along = scale(along, -1.0);
        }
        if self.view.covered(offset(p, m, width * 0.5), None) {
            return;
        }
        static ARC: LazyLock<[[f32; 2]; 7]> = LazyLock::new(|| {
            std::array::from_fn(|i| {
                let angle = std::f64::consts::PI * (i as f64 / 6.0 - 0.5);
                [angle.cos() as f32, angle.sin() as f32]
            })
        });
        let mut points = [p; 8];
        for (out, [c, s]) in points.iter_mut().zip(*ARC) {
            *out = offset(offset(p, m, width * c), along, width * s);
        }
        let fit = self.hold_depth(&points);
        for i in (0..6).step_by(2) {
            self.piece(
                end.edge,
                [p, points[i], points[i + 1], points[i + 2]],
                [end.t(); 4],
                fit,
            );
        }
    }

    fn hold_depth(&self, points: &[Vec3]) -> Option<Fit> {
        let f = self.view.frame;
        if f.view_known && f.eye_known {
            self.view.screen.depth_fit(points, f)
        } else {
            None
        }
    }

    fn piece(&mut self, edge: Edge, mut c: [Vec3; 4], mut t: [f32; 4], hold: Option<Fit>) {
        let f = self.view.frame;
        let quad = &self.view.mesh.quads()[edge.face];
        let n = cross(sub(c[1], c[0]), sub(c[3], c[0]));
        let len = length(n);
        if len < 1.0e-12 {
            return;
        }
        let n = n.map(|x| x / len);
        let flip = if !f.view_known {
            dot(n, quad.normal) < 0.0
        } else if f.eye_known {
            dot(n, sub(midpoint(c), f.eye)) > 0.0
        } else {
            dot(n, f.ray) > 0.0
        };
        let fit = if f.view_known && f.eye_known {
            let Some(fit) = hold
                .or_else(|| self.view.screen.depth_fit(&c, f))
                .or_else(|| self.view.screen.cone_fit(self.view.mesh, f, c, n))
            else {
                return;
            };
            fit
        } else {
            self.fit
        };
        if flip {
            c.swap(1, 3);
            t.swap(1, 3);
        }
        let [a, b] = edge.corners(quad);
        let pts = t.map(|t| lerp(a, b, t));
        let uv = t.map(|t| lerp(quad.uv[edge.start], quad.uv[edge.next()], t));
        self.ink.paint(
            self.material,
            c.map(|p| fit.apply(p, f)),
            uv,
            pts,
            quad.normal,
        );
    }
}
