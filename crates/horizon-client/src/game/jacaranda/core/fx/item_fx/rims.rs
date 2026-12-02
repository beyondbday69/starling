//! Extrude and shade the merged strips around cutout face groups.

use super::super::{
    Material,
    math::{Vec3, cross, dot, length, scale, sub},
};
use super::{
    Grids, OutlineInk, View, corners, farthest_corner,
    groups::Grid,
    pixels,
    projection::{FAR_GAP, Fit},
    screen_size,
};

pub(super) fn draw(
    view: &mut View<'_>,
    grids: &mut Grids,
    drawn: &mut Vec<bool>,
    ink: &mut OutlineInk<'_>,
) {
    let subdivisions = ink.subdivisions();
    let mesh = view.mesh;
    let frame = view.frame;
    let least = if screen_size(mesh, frame) < 96.0 {
        16.0
    } else {
        8.0
    };
    let segment = if subdivisions > 1 {
        0.02_f32
            .max(mesh.size() / (2.0 * subdivisions as f32))
            .max(pixels(mesh, frame, least))
    } else {
        f32::MAX
    };
    let far = if frame.view_known && !frame.eye_known {
        farthest_corner(mesh, frame)
    } else {
        0.0
    };
    for (g, group) in view.parts.groups.iter().enumerate() {
        if group.depth < 0.0 {
            continue;
        }
        let Some(grid) = grids.grid(mesh, view.parts, g, frame) else {
            continue;
        };
        let boxes = grids.boxes(&grid, ink.width, frame.worn);
        if boxes.is_empty() {
            continue;
        }
        let Some(facing) = grid.sheet_factor(frame) else {
            continue;
        };
        let proud = ink.width * ink.look.depth * facing;
        let z = if frame.framed && grid.depth > 1.0e-4 && frame.view_known {
            let front = if frame.eye_known {
                dot(sub(frame.eye, grid.origin), grid.normal) > -grid.depth * 0.5
            } else {
                dot(frame.ray, grid.normal) < 0.0
            };
            if front {
                [-grid.depth * 0.5, 0.0]
            } else {
                [-grid.depth, -grid.depth * 0.5]
            }
        } else {
            [-grid.depth - proud, proud]
        };
        let cull = frame.view_known && (0..mesh.count()).any(|q| !view.parts.owns(g, q));
        let mul_s = |v| v / grid.cols as f32;
        let mul_t = |v| v / grid.rows as f32;
        let count = |extent: f32, axis: f32| (1 + (extent * axis / segment) as usize).min(4);
        let mut pass = RimPass {
            view,
            grid: &grid,
            ink,
            group: g,
            cull,
            far,
            z,
        };
        drawn.clear();
        for material in [Material::Outline, Material::OutlineGlint] {
            if material == Material::OutlineGlint && !pass.ink.glint {
                break;
            }
            for &[l, t, r, b, col, row] in boxes.iter() {
                let (s0, s1, t0, t1) = (mul_s(l), mul_s(r), mul_t(t), mul_t(b));
                let split = [count(s1 - s0, grid.lu), count(t1 - t0, grid.lv)];
                let hit = pass.rim_box([[s0, s1], [t0, t1]], split, [col, row], material);
                if material == Material::Outline {
                    drawn.push(hit);
                }
            }
            if material == Material::Outline && pass.ink.edge > 0.0 {
                let eu = pass.ink.edge / grid.lu;
                let ev = pass.ink.edge / grid.lv;
                for (&[l, t, r, b, col, row], &hit) in boxes.iter().zip(drawn.iter()) {
                    if !hit {
                        continue;
                    }
                    let (s0, s1, t0, t1) = (mul_s(l), mul_s(r), mul_t(t), mul_t(b));
                    if col != 0.0 {
                        let s = if col > 0.0 {
                            [s1, s1 + eu]
                        } else {
                            [s0 - eu, s0]
                        };
                        let t = [
                            if row < 0.0 { t0 - ev } else { t0 },
                            if row > 0.0 { t1 + ev } else { t1 },
                        ];
                        pass.rim_box(
                            [s, t],
                            [1, count(t[1] - t[0], grid.lv)],
                            [col, row],
                            Material::OutlineEdge,
                        );
                    }
                    if row != 0.0 {
                        let t = if row > 0.0 {
                            [t1, t1 + ev]
                        } else {
                            [t0 - ev, t0]
                        };
                        pass.rim_box(
                            [[s0, s1], t],
                            [count(s1 - s0, grid.lu), 1],
                            [col, row],
                            Material::OutlineEdge,
                        );
                    }
                }
            }
        }
    }
}

struct RimPass<'a, 'view, 'sink> {
    view: &'a mut View<'view>,
    grid: &'a Grid,
    ink: &'a mut OutlineInk<'sink>,
    group: usize,
    cull: bool,
    far: f32,
    z: [f32; 2],
}

impl RimPass<'_, '_, '_> {
    fn rim_box(
        &mut self,
        coords: [[f32; 2]; 2],
        [ns, nt]: [usize; 2],
        [col, row]: [f32; 2],
        material: Material,
    ) -> bool {
        let [[s0, s1], [t0, t1]] = coords;
        let [zb, zf] = self.z;
        let g = self.grid;
        if self.cull && material != Material::OutlineEdge {
            let p = g.point([(s0 + s1) * 0.5, (t0 + t1) * 0.5, (zb + zf) * 0.5]);
            let u = g.lu.max(1.0e-9);
            let v = g.lv.max(1.0e-9);
            let across = std::array::from_fn(|i| col * g.u[i] / u + row * g.v[i] / v);
            let len = length(across).max(1.0e-9);
            let along = if col != 0.0 && row == 0.0 {
                g.v.map(|x| x / v)
            } else {
                g.u.map(|x| x / u)
            };
            let ignore = Some(self.group);
            if self.view.covered(p, ignore)
                || !self
                    .view
                    .outer_at(p, across.map(|x| x / len), along, ignore)
            {
                return false;
            }
        }

        let [ds, dt, dz] = [s1 - s0, t1 - t0, zf - zb];
        let frame = self.view.frame;
        let pts = corners([s0, t0, zb], [s1, t1, zf]).map(|p| g.point(p));
        let fit = if frame.framed && g.depth > 1.0e-4 {
            Fit::None
        } else if self.cull && frame.view_known && !frame.eye_known {
            let near = pts
                .into_iter()
                .map(|p| dot(p, frame.ray))
                .fold(f32::MAX, f32::min);
            Fit::shift((self.far - near + FAR_GAP).max(0.0))
        } else if frame.view_known
            && frame.eye_known
            && self.view.screen.depth_ready()
            && let Some(fit) = self.view.screen.depth_fit(&pts, frame)
        {
            fit
        } else {
            g.fit(coords, self.z, self.view.mesh, frame)
        };

        for (p, u, v, count, normal) in [
            (
                [s0, t0, zf],
                [ds, 0.0, 0.0],
                [0.0, dt, 0.0],
                [ns, nt],
                g.normal,
            ),
            (
                [s0, t0, zb],
                [ds, 0.0, 0.0],
                [0.0, dt, 0.0],
                [ns, nt],
                scale(g.normal, -1.0),
            ),
            (
                [s0, t0, zb],
                [ds, 0.0, 0.0],
                [0.0, 0.0, dz],
                [ns, 1],
                scale(g.up, -1.0),
            ),
            ([s0, t1, zb], [ds, 0.0, 0.0], [0.0, 0.0, dz], [ns, 1], g.up),
            (
                [s0, t0, zb],
                [0.0, dt, 0.0],
                [0.0, 0.0, dz],
                [nt, 1],
                scale(g.right, -1.0),
            ),
            (
                [s1, t0, zb],
                [0.0, dt, 0.0],
                [0.0, 0.0, dz],
                [nt, 1],
                g.right,
            ),
        ] {
            let seen = !frame.view_known
                || if frame.eye_known {
                    dot(normal, sub(g.point(p), frame.eye)) < 1.0e-4
                } else {
                    dot(normal, frame.ray) < -0.001
                };
            if seen {
                self.piece([p, u, v], count, normal, fit, material);
            }
        }
        true
    }

    fn piece(
        &mut self,
        [p, u, v]: [Vec3; 3],
        [nu, nv]: [usize; 2],
        normal: Vec3,
        fit: Fit,
        material: Material,
    ) {
        let grid = self.grid;
        let reverse = dot(cross(grid.direction(u), grid.direction(v)), normal) < 0.0;
        let [uv0, uv1, _, uv3] = grid.uv;
        let at = |a: f32, b: f32| std::array::from_fn(|i| p[i] + u[i] * a + v[i] * b);
        for j in 0..nv {
            let b0 = j as f32 / nv as f32;
            let b1 = (j + 1) as f32 / nv as f32;
            for i in 0..nu {
                let a0 = i as f32 / nu as f32;
                let a1 = (i + 1) as f32 / nu as f32;
                let mut coords = [at(a0, b0), at(a1, b0), at(a1, b1), at(a0, b1)];
                if reverse {
                    coords.swap(1, 3);
                }
                let uv = coords.map(|[s, t, _]| {
                    std::array::from_fn(|i| uv0[i] + s * (uv1[i] - uv0[i]) + t * (uv3[i] - uv0[i]))
                });
                let points = coords.map(|p| grid.point(p));
                let xyz = points.map(|p| fit.apply(p, self.view.frame));
                self.ink.paint(material, xyz, uv, points, normal);
            }
        }
    }
}
