//! Cutout sheets and their paired back faces; the rest forms the solid shell.

use std::{collections::HashMap, sync::Arc};

use indexmap::IndexMap;

use super::super::super::particle::QuadKind;
use super::super::{
    FxFrame, Mesh, Quad,
    math::{Vec3, bilerp, cross, dot, float_bits, length, midpoint, offset, round, scale, sub},
    rim::{self, RimBox},
};
use super::FILLED_ALPHA;
use super::projection::{FAR_GAP, Fit};

#[derive(Clone, Copy)]
pub(super) struct Group {
    pub base: usize,
    pub partner: Option<usize>,
    /// The back group is not drawn a second time.
    pub depth: f32,
}

#[derive(Default)]
pub(super) struct Parts {
    pub groups: Vec<Group>,
    faces: Vec<Option<usize>>,
    strips: Vec<Option<usize>>,
    by_edge: Vec<(i64, usize, usize)>,
    edges: HashMap<i64, [usize; 2]>,
    pub shell: Vec<usize>,
    pub silhouette: Vec<[bool; 4]>,
}

impl Parts {
    pub fn prepare(&mut self, mesh: &mut Mesh, frame: &FxFrame) {
        self.group_faces(mesh);
        self.by_edge.clear();
        if mesh
            .quads()
            .iter()
            .any(|q| q.kind == QuadKind::Solid && q.see_through)
        {
            for (i, q) in mesh
                .quads()
                .iter()
                .enumerate()
                .filter(|(_, q)| q.kind != QuadKind::Cover)
            {
                self.by_edge.extend((0..4).map(|e| (edge_key(q, e), i, e)));
            }
            self.by_edge.sort_unstable_by_key(|entry| entry.0);
            let mut promoted = false;
            for i in 0..mesh.count() {
                let q = &mesh.quads()[i];
                if q.kind == QuadKind::Solid
                    && q.see_through
                    && self.strip_group(mesh, q).is_none()
                    && !(0..4).any(|e| self.on_box(mesh, i, e))
                {
                    mesh.make_face(i);
                    promoted = true;
                }
            }
            if promoted {
                self.group_faces(mesh);
            }
        }
        self.shell.clear();
        self.strips.clear();
        for (i, q) in mesh.quads().iter().enumerate() {
            let strip = if q.kind == QuadKind::Solid {
                self.strip_group(mesh, q)
            } else {
                None
            };
            self.strips.push(strip);
            if q.kind == QuadKind::Solid && strip.is_none() {
                self.shell.push(i);
            }
        }
        self.build_silhouette(mesh, frame);
    }

    fn group_faces(&mut self, mesh: &Mesh) {
        self.groups.clear();
        self.faces.clear();
        self.faces.resize(mesh.count(), None);
        let quads = mesh.quads();
        for (i, q) in quads.iter().enumerate() {
            if q.kind != QuadKind::Face || self.faces[i].is_some() {
                continue;
            }
            let g = self.groups.len();
            self.faces[i] = Some(g);
            self.groups.push(Group {
                base: i,
                partner: None,
                depth: 0.0,
            });
            for (j, p) in quads.iter().enumerate().skip(i + 1) {
                if p.kind == QuadKind::Face
                    && self.faces[j].is_none()
                    && dot(q.normal, p.normal) > 0.999
                    && separation(q, p).abs() < 1.0e-4
                    && same_rect(q, p)
                {
                    self.faces[j] = Some(g);
                }
            }
        }
        for g in 0..self.groups.len() {
            if self.groups[g].partner.is_some() {
                continue;
            }
            let q = &quads[self.groups[g].base];
            for h in g + 1..self.groups.len() {
                if self.groups[h].partner.is_some() {
                    continue;
                }
                let p = &quads[self.groups[h].base];
                if dot(q.normal, p.normal) > -0.999 || !same_rect(q, p) {
                    continue;
                }
                let t = separation(q, p);
                if t.abs() <= 0.125625 {
                    let (front, back) = if t >= 0.0 { (g, h) } else { (h, g) };
                    self.groups[front].partner = Some(back);
                    self.groups[front].depth = t.abs();
                    self.groups[back].partner = Some(front);
                    self.groups[back].depth = -1.0;
                    break;
                }
            }
        }
    }

    fn on_box(&self, mesh: &Mesh, index: usize, edge: usize) -> bool {
        let q = &mesh.quads()[index];
        let key = edge_key(q, edge);
        let start = self.by_edge.partition_point(|row| row.0 < key);
        let [a, b] = edge_ends(q, edge);
        self.by_edge[start..]
            .iter()
            .take_while(|row| row.0 == key)
            .any(|&(_, i, e)| {
                let p = &mesh.quads()[i];
                let [c, d] = edge_ends(p, e);
                i != index
                    && dot(q.normal, p.normal).abs() < 0.9
                    && ((a == c && b == d) || (a == d && b == c))
            })
    }

    fn strip_group(&self, mesh: &Mesh, q: &Quad) -> Option<usize> {
        self.groups.iter().position(|g| {
            let p = &mesh.quads()[g.base];
            if g.depth <= 0.0 || dot(q.normal, p.normal).abs() > 0.1 {
                return false;
            }
            let o = p.xyz[0];
            let u = sub(p.xyz[1], o);
            let v = sub(p.xyz[3], o);
            let (uu, vv) = (dot(u, u), dot(v, v));
            if uu < 1.0e-12 || vv < 1.0e-12 {
                return false;
            }
            q.xyz.iter().copied().all(|point| {
                let d = sub(point, o);
                (-g.depth - 0.001..=0.001).contains(&dot(d, p.normal))
                    && (-0.001..=1.001).contains(&(dot(d, u) / uu))
                    && (-0.001..=1.001).contains(&(dot(d, v) / vv))
            })
        })
    }

    pub fn owns(&self, group: usize, quad: usize) -> bool {
        let partner = self.groups[group].partner;
        [self.faces[quad], self.strips[quad]]
            .into_iter()
            .flatten()
            .any(|g| g == group || partner == Some(g))
    }

    fn build_silhouette(&mut self, mesh: &Mesh, frame: &FxFrame) {
        self.edges.clear();
        self.silhouette.clear();
        self.silhouette.resize(mesh.count(), [false; 4]);
        for &i in &self.shell {
            let q = &mesh.quads()[i];
            let front = usize::from(faces_camera(q, frame));
            for e in 0..4 {
                let count = self.edges.entry(edge_key(q, e)).or_default();
                count[0] += 1;
                count[1] += front;
            }
        }
        for &i in &self.shell {
            let q = &mesh.quads()[i];
            let front = faces_camera(q, frame);
            for e in 0..4 {
                let [count, fronts] = self.edges[&edge_key(q, e)];
                self.silhouette[i][e] = count == 1 || front && fronts < count;
            }
        }
    }
}

pub(super) fn faces_camera(q: &Quad, f: &FxFrame) -> bool {
    if !f.view_known {
        return true;
    }
    let ray = if f.eye_known {
        let mut center = [0.0; 3];
        for p in q.xyz {
            center = offset(center, p, 0.25);
        }
        sub(center, f.eye)
    } else {
        f.ray
    };
    dot(ray, q.normal) < 0.0
}

pub(super) fn edge_across(q: &Quad, edge: usize, f: &FxFrame) -> Option<Vec3> {
    let a = q.xyz[edge];
    let d = sub(q.xyz[(edge + 1) & 3], a);
    let len = length(d);
    if len < 1.0e-6 {
        return None;
    }
    let ray = if !f.view_known {
        q.normal
    } else if f.eye_known {
        sub(a, f.eye)
    } else {
        f.ray
    };
    let across = cross(ray, d.map(|x| x / len));
    let len = length(across);
    if len < 1.0e-4 * length(ray) {
        return None;
    }
    let across = across.map(|x| x / len);
    Some(if dot(across, sub(midpoint(q.xyz), a)) > 0.0 {
        scale(across, -1.0)
    } else {
        across
    })
}

pub(super) fn point_key(p: Vec3) -> i64 {
    packed_point(p.map(|v| v * 64.0))
}

pub(super) fn packed_point(p: Vec3) -> i64 {
    let [x, y, z] = p.map(|v| i64::from(round(v)) & 0x1f_ffff);
    (x << 42) | (y << 21) | z
}

fn edge_ends(q: &Quad, e: usize) -> [i64; 2] {
    [point_key(q.xyz[e]), point_key(q.xyz[(e + 1) & 3])]
}

fn edge_key(q: &Quad, e: usize) -> i64 {
    let [a, b] = edge_ends(q, e);
    a.min(b).wrapping_mul(-7046029254386353131) ^ a.max(b)
}

fn separation(q: &Quad, p: &Quad) -> f32 {
    let mut d = [0.0; 3];
    for (a, b) in q.xyz.into_iter().zip(p.xyz) {
        for axis in 0..3 {
            d[axis] += a[axis] - b[axis];
        }
    }
    dot(d, q.normal) * 0.25
}

fn within_plane(q: &Quad, a: Vec3, b: Vec3) -> f32 {
    let d = sub(a, b);
    let d = offset(d, q.normal, -dot(d, q.normal));
    dot(d, d)
}

fn same_rect(q: &Quad, p: &Quad) -> bool {
    p.xyz
        .into_iter()
        .all(|p| q.xyz.into_iter().any(|v| within_plane(q, p, v) < 1.0e-8))
}

fn match_corners(q: &Quad, p: &Quad) -> [[f32; 2]; 4] {
    q.xyz.map(|a| {
        let mut best = 0;
        let mut dist = f32::MAX;
        for i in 0..4 {
            let d = within_plane(q, p.xyz[i], a);
            if d < dist {
                best = i;
                dist = d;
            }
        }
        p.uv[best]
    })
}

#[derive(Clone, Eq, Hash, PartialEq)]
struct GridKey {
    uv: Arc<[[[i32; 2]; 4]]>,
    cols: usize,
    rows: usize,
    generation: u32,
}

#[derive(Eq, Hash, PartialEq)]
struct BoxesKey {
    grid: GridKey,
    settings: [i32; 5],
}

#[derive(Default)]
pub(super) struct Grids {
    grids: IndexMap<GridKey, Arc<[bool]>>,
    boxes: IndexMap<BoxesKey, Arc<[RimBox]>>,
    members: Vec<[[f32; 2]; 4]>,
    outer: Vec<bool>,
    open: Vec<bool>,
    queue: Vec<usize>,
}

pub(super) struct Grid {
    key: GridKey,
    pub filled: Arc<[bool]>,
    pub origin: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub normal: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub lu: f32,
    pub lv: f32,
    pub uv: [[f32; 2]; 4],
    pub depth: f32,
    pub cols: usize,
    pub rows: usize,
}

impl Grids {
    pub fn grid(&mut self, mesh: &Mesh, parts: &Parts, g: usize, frame: &FxFrame) -> Option<Grid> {
        let group = parts.groups[g];
        let q = &mesh.quads()[group.base];
        let origin = q.xyz[0];
        let u = sub(q.xyz[1], origin);
        let v = sub(q.xyz[3], origin);
        let (lu, lv) = (length(u), length(v));
        if lu < 1.0e-5 || lv < 1.0e-5 {
            return None;
        }
        let right = u.map(|x| x / lu);
        let up = offset(v, right, -dot(v, right));
        let up_len = length(up);
        if up_len < 1.0e-6 {
            return None;
        }
        let up = up.map(|x| x / up_len);
        let mask = frame.mask();
        let mut cols = 1;
        let mut rows = 1;
        self.members.clear();
        for (i, p) in mesh.quads().iter().enumerate() {
            if parts.faces[i] != Some(g) {
                continue;
            }
            let uv = match_corners(q, p);
            let cells = |a: usize| {
                let [du, dv] = std::array::from_fn(|i| uv[a][i] - uv[0][i]);
                round((du * du + dv * dv).sqrt() / mask.texel()).clamp(1, 128) as usize
            };
            cols = cols.max(cells(1));
            rows = rows.max(cells(3));
            self.members.push(uv);
        }
        let key = GridKey {
            uv: self
                .members
                .iter()
                .map(|uv| uv.map(|p| p.map(float_bits)))
                .collect(),
            cols,
            rows,
            generation: mask.generation(),
        };
        let filled = if let Some(known) = self.grids.shift_remove(&key) {
            known
        } else {
            let mut filled = vec![false; cols * rows];
            for &uv in &self.members {
                for (i, visible) in filled.iter_mut().enumerate() {
                    if *visible {
                        continue;
                    }
                    let s = (i.rem_euclid(cols) as f32 + 0.5) / cols as f32;
                    let t = ((i / cols) as f32 + 0.5) / rows as f32;
                    let [u, v] = bilerp(uv, s, t);
                    *visible = mask.alpha(u, v) >= FILLED_ALPHA;
                }
            }
            if self.grids.len() >= 256 {
                self.grids.shift_remove_index(0);
            }
            filled.into()
        };
        self.grids.insert(key.clone(), Arc::clone(&filled));
        Some(Grid {
            key,
            filled,
            origin,
            u,
            v,
            normal: q.normal,
            right,
            up,
            lu,
            lv,
            uv: self.members[0],
            depth: group.depth,
            cols,
            rows,
        })
    }

    pub fn boxes(&mut self, grid: &Grid, w: f32, worn: bool) -> Arc<[RimBox]> {
        let cell_u = grid.lu / grid.cols as f32;
        let cell_v = grid.lv / grid.rows as f32;
        let close = if worn { w.max(0.03125) } else { 0.0 };
        let settings = [
            width_step(w / cell_u),
            width_step(w / cell_v),
            0.0012 / cell_u.min(cell_v),
            close / cell_u,
            close / cell_v,
        ];
        let key = BoxesKey {
            grid: grid.key.clone(),
            settings: settings.map(float_bits),
        };
        let boxes = if let Some(known) = self.boxes.shift_remove(&key) {
            known
        } else {
            let [wu, wv, inset, cu, cv] = settings;
            self.outer.clear();
            self.outer.extend_from_slice(&grid.filled);
            let [u, v] = [cu, cv].map(|w| (2.0 * w + 1.0e-4).floor() as usize);
            close_runs(
                &grid.filled,
                &mut self.outer,
                grid.rows,
                grid.cols,
                grid.cols,
                1,
                u,
            );
            close_runs(
                &grid.filled,
                &mut self.outer,
                grid.cols,
                grid.rows,
                1,
                grid.cols,
                v,
            );
            flood(
                &self.outer,
                grid.cols,
                grid.rows,
                &mut self.open,
                &mut self.queue,
            );
            for (cell, &open) in self.outer.iter_mut().zip(&self.open) {
                *cell = !open;
            }
            if self.boxes.len() >= 512 {
                self.boxes.shift_remove_index(0);
            }
            rim::boxes(
                &self.outer,
                grid.cols as i32,
                grid.rows as i32,
                wu,
                wv,
                inset,
            )
        };
        self.boxes.insert(key, Arc::clone(&boxes));
        boxes
    }
}

fn close_runs(
    filled: &[bool],
    out: &mut [bool],
    lines: usize,
    size: usize,
    stride: usize,
    step: usize,
    limit: usize,
) {
    if limit == 0 {
        return;
    }
    for line in 0..lines {
        let base = line * stride;
        let mut at = 0;
        while at < size {
            if filled[base + at * step] {
                at += 1;
                continue;
            }
            let start = at;
            while at < size && !filled[base + at * step] {
                at += 1;
            }
            if start > 0 && at < size && at - start <= limit {
                for i in start..at {
                    out[base + i * step] = true;
                }
            }
        }
    }
}

pub(super) fn flood(
    occupied: &[bool],
    cols: usize,
    rows: usize,
    open: &mut Vec<bool>,
    queue: &mut Vec<usize>,
) {
    open.clear();
    open.resize(cols * rows, false);
    queue.clear();
    let enqueue = |i: usize, open: &mut [bool], queue: &mut Vec<usize>| {
        if !occupied[i] && !open[i] {
            open[i] = true;
            queue.push(i);
        }
    };
    for i in 0..cols * rows {
        if i % cols == 0 || i % cols == cols - 1 || i / cols == 0 || i / cols == rows - 1 {
            enqueue(i, open, queue);
        }
    }
    let mut head = 0;
    while head < queue.len() {
        let i = queue[head];
        head += 1;
        if !i.is_multiple_of(cols) {
            enqueue(i - 1, open, queue);
        }
        if i % cols + 1 < cols {
            enqueue(i + 1, open, queue);
        }
        if i / cols > 0 {
            enqueue(i - cols, open, queue);
        }
        if i / cols + 1 < rows {
            enqueue(i + cols, open, queue);
        }
    }
}

fn width_step(cells: f32) -> f32 {
    if cells <= 1.0e-6 {
        return cells;
    }
    let step = 1.02_f64.ln();
    ((f64::from(cells).ln() / step).round_ties_even() * step).exp() as f32
}

impl Grid {
    pub fn point(&self, [s, t, z]: Vec3) -> Vec3 {
        std::array::from_fn(|i| self.origin[i] + s * self.u[i] + t * self.v[i] + z * self.normal[i])
    }
    pub fn direction(&self, [s, t, z]: Vec3) -> Vec3 {
        std::array::from_fn(|i| s * self.u[i] + t * self.v[i] + z * self.normal[i])
    }
    pub fn sheet_factor(&self, frame: &FxFrame) -> Option<f32> {
        if self.depth > 1.0e-4 || !frame.view_known {
            return Some(1.0);
        }
        let ray = if frame.eye_known {
            std::array::from_fn(|i| self.origin[i] + (self.u[i] + self.v[i]) * 0.5 - frame.eye[i])
        } else {
            frame.ray
        };
        let len = length(ray);
        let facing = if len < 1.0e-6 {
            1.0
        } else {
            dot(ray, self.normal).abs() / len
        };
        if facing < 0.06 {
            return None;
        }
        let t = ((facing - 0.06) / (0.35 - 0.06)).clamp(0.0, 1.0);
        Some(t * t * (3.0 - 2.0 * t))
    }

    pub fn exit_along(&self, point: Vec3, dir: Vec3) -> f32 {
        let q = sub(point, self.origin);
        let (a, b, c) = (
            dot(self.u, self.u),
            dot(self.u, self.v),
            dot(self.v, self.v),
        );
        let det = a * c - b * b;
        if det.abs() < 1.0e-12 {
            return 0.0;
        }
        let (qu, qv, du, dv) = (
            dot(q, self.u),
            dot(q, self.v),
            dot(dir, self.u),
            dot(dir, self.v),
        );
        let s0 = (c * qu - b * qv) / det;
        let t0 = (a * qv - b * qu) / det;
        let ds = (c * du - b * dv) / det;
        let dt = (a * dv - b * du) / det;
        let (hmin, hmax) = if self.depth > 1.0e-4 {
            (-self.depth, 0.0)
        } else {
            (-1.0e-4, 1.0e-4)
        };
        let mut lo: f32 = 0.0;
        let mut hi = f32::MAX;
        for (p, d, min, max) in [
            (dot(q, self.normal), dot(dir, self.normal), hmin, hmax),
            (s0, ds, 0.0, 1.0),
            (t0, dt, 0.0, 1.0),
        ] {
            if d.abs() < 1.0e-9 {
                if p < min || p > max {
                    return 0.0;
                }
            } else {
                let (a, b) = ((min - p) / d, (max - p) / d);
                lo = lo.max(a.min(b));
                hi = hi.min(a.max(b));
                if lo >= hi {
                    return 0.0;
                }
            }
        }
        if hi <= lo {
            return 0.0;
        }
        let start = [s0 + ds * lo, t0 + dt * lo];
        let sizes = [self.cols as i32, self.rows as i32];
        let speeds = [ds, dt];
        let mut cell = std::array::from_fn::<_, 2, _>(|i| {
            ((start[i] * sizes[i] as f32).floor() as i32).clamp(0, sizes[i] - 1)
        });
        let step = speeds.map(|d| if d > 0.0 { 1 } else { -1 });
        let mut next = std::array::from_fn::<_, 2, _>(|i| {
            if speeds[i].abs() > 1.0e-9 {
                lo + ((cell[i] + i32::from(speeds[i] > 0.0)) as f32 / sizes[i] as f32 - start[i])
                    / speeds[i]
            } else {
                f32::MAX
            }
        });
        let periods = std::array::from_fn::<_, 2, _>(|i| {
            if speeds[i].abs() > 1.0e-9 {
                1.0 / (sizes[i] as f32 * speeds[i].abs())
            } else {
                f32::MAX
            }
        });
        let mut exit = 0.0;
        for _ in 0..self.cols + self.rows + 2 {
            let leave = next[0].min(next[1]).min(hi);
            if self.filled[cell[1] as usize * self.cols + cell[0] as usize] {
                exit = leave;
            }
            if leave >= hi {
                break;
            }
            let axis = usize::from(next[0] > next[1]);
            cell[axis] += step[axis];
            if !(0..sizes[axis]).contains(&cell[axis]) {
                break;
            }
            next[axis] += periods[axis];
        }
        exit
    }

    pub fn fit(&self, coords: [[f32; 2]; 2], z: [f32; 2], mesh: &Mesh, frame: &FxFrame) -> Fit {
        if !frame.view_known {
            return Fit::None;
        }
        let [s, t] = coords;
        let [zb, zf] = z;
        let ns = round((s[1] - s[0]) * self.cols as f32).max(1);
        let nt = round((t[1] - t[0]) * self.rows as f32).max(1);
        let back = -self.depth;
        let mut best: f32 = if frame.eye_known { 1.0 } else { 0.0 };
        let cap = 2.0 * mesh.size().max(0.05);
        for a in 0..=ns {
            let s = s[0] + (s[1] - s[0]) * a as f32 / ns as f32;
            for b in 0..=nt {
                let t = t[0] + (t[1] - t[0]) * b as f32 / nt as f32;
                for z in [zb, back, back * 0.5, 0.0, zf] {
                    let point = self.point([s, t, z]);
                    let (dir, dist) = if frame.eye_known {
                        let d = sub(point, frame.eye);
                        let len = length(d);
                        if len < 1.0e-5 {
                            continue;
                        }
                        (d.map(|v| v / len), len)
                    } else {
                        (frame.ray, 1.0)
                    };
                    let need = self.exit_along(point, dir);
                    if need > 0.0 {
                        let need = (need + FAR_GAP).min(cap);
                        best = best.max(if frame.eye_known {
                            (dist + need) / dist
                        } else {
                            need
                        });
                    }
                }
            }
        }
        if frame.eye_known {
            Fit::scale(best)
        } else {
            Fit::shift(best)
        }
    }

    pub fn farthest(&self, frame: &FxFrame) -> f32 {
        let (mut c0, mut c1, mut r0, mut r1) = (self.cols, 0, self.rows, 0);
        for (i, &filled) in self.filled.iter().enumerate() {
            if filled {
                let (c, r) = (i % self.cols, i / self.cols);
                c0 = c0.min(c);
                c1 = c1.max(c + 1);
                r0 = r0.min(r);
                r1 = r1.max(r + 1);
            }
        }
        if c1 == 0 {
            return 0.0;
        }
        let mut far = -f32::MAX;
        for s in [c0, c1] {
            for t in [r0, r1] {
                for z in [0.0, -self.depth] {
                    let p =
                        self.point([s as f32 / self.cols as f32, t as f32 / self.rows as f32, z]);
                    far = far.max(if frame.eye_known {
                        length(sub(p, frame.eye))
                    } else {
                        dot(p, frame.ray)
                    });
                }
            }
        }
        far
    }
}
