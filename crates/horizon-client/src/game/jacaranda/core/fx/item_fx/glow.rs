//! Additive soft discs along the visible perimeters of sheets and solid models.

use std::collections::HashMap;

use super::super::super::{
    color::Argb,
    style::{Style, color_animator},
};
use super::super::{
    FxFrame, FxQuad, FxSink, FxTexture, HaloKey, Material, Mesh,
    math::{Vec3, dot, length, offset, round, scale, sub},
};
use super::{
    Grids, View, farthest_corner,
    groups::{edge_across, point_key},
    near_depth, nearer_than_near, pixels,
    projection::{FAR_GAP, Fit, OutlineDepth},
    screen_size,
};

#[derive(Clone, Copy)]
pub(super) struct LightDepth<'a> {
    pub outline: Option<&'a OutlineDepth>,
    pub reach: f32,
}

#[derive(Default)]
pub(super) struct GlowScratch {
    coarse: Vec<bool>,
    points: Vec<(Vec3, i64)>,
    duplicates: HashMap<i64, usize>,
}

struct Discs<'a> {
    frame: &'a FxFrame,
    texture: FxTexture,
    inner: f32,
    reach: f32,
    rings: usize,
    colors: [Argb; 6],
    strength: f32,
}

impl<'a> Discs<'a> {
    fn new(mesh: &Mesh, frame: &'a FxFrame, look: &Style) -> Self {
        let glow = &look.glow;
        let mut rings = glow.quality.clamp(1, 6) as usize;
        let size = screen_size(mesh, frame);
        if size < 64.0 {
            rings = 1;
        } else if size < 140.0 {
            rings = rings.min(2);
        }
        let mut colors = [Argb::WHITE; 6];
        for (k, color) in colors[..rings].iter_mut().enumerate() {
            let tone = if rings == 1 {
                0.0
            } else {
                k as f32 / (rings - 1) as f32
            };
            *color = color_animator::apply(
                &glow.colors,
                glow.animation,
                glow.speed,
                tone,
                0.5,
                frame.time,
            );
        }
        let pulse = color_animator::pulse(glow.pulse, glow.pulse_speed, frame.time);
        Self {
            frame,
            rings,
            colors,
            strength: glow.intensity * pulse * 1.6,
            inner: if look.outline.enabled {
                look.outline.width / 16.0
            } else {
                0.0
            },
            reach: glow.radius / 16.0,
            texture: FxTexture::Halo(HaloKey::soft(glow.falloff)),
        }
    }

    fn radius(&self, spacing: f32) -> f32 {
        spacing * 0.5 + self.inner + self.reach
    }

    fn emit(&self, center: Vec3, spacing: f32, weight: f32, fit: Fit, sink: &mut dyn FxSink) {
        let frame = self.frame;
        let weights = (self.rings * (self.rings + 1)) as f32 * 0.5;
        for k in 0..self.rings {
            let d = (k as f32 + 1.0) / self.rings as f32;
            let radius = (spacing * 0.5 + self.inner + self.reach * d).max(1.75 * spacing);
            let share = (self.rings - k) as f32 / weights;
            let alpha = (self.strength * share * spacing / radius).min(1.0) * weight;
            if alpha <= 0.002 {
                continue;
            }
            let xyz = [
                [-radius, -radius],
                [radius, -radius],
                [radius, radius],
                [-radius, radius],
            ]
            .map(|[a, b]| fit.apply(offset(offset(center, frame.right, a), frame.up, b), frame));
            sink.quad(FxQuad {
                material: Material::GlowDisc,
                texture: self.texture.clone(),
                xyz,
                uv: [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                colors: [self.colors[k].mul_alpha(alpha); 4],
                normal: scale(frame.forward, -1.0),
                tone: None,
            });
        }
    }
}

impl GlowScratch {
    pub fn draw(
        &mut self,
        view: &mut View<'_>,
        grids: &mut Grids,
        look: &Style,
        light: LightDepth<'_>,
        sink: &mut dyn FxSink,
    ) {
        let discs = Discs::new(view.mesh, view.frame, look);
        self.sheets(view, grids, &discs, light, sink);
        self.edges(view, &discs, light, sink);
    }

    fn sheets(
        &mut self,
        view: &View<'_>,
        grids: &mut Grids,
        discs: &Discs<'_>,
        light: LightDepth<'_>,
        sink: &mut dyn FxSink,
    ) {
        let pixel_span = pixels(view.mesh, view.frame, 3.0);
        for (g, group) in view.parts.groups.iter().enumerate() {
            if group.depth < 0.0 {
                continue;
            }
            let Some(grid) = grids.grid(view.mesh, view.parts, g, view.frame) else {
                continue;
            };
            let Some(sheet) = grid.sheet_factor(view.frame) else {
                continue;
            };
            let cell = grid.lu / grid.cols as f32;
            let step = round(0.0625 / cell.max(1.0e-5)).max(1) as usize;
            let least = pixel_span.max((discs.inner + discs.reach / discs.rings as f32) * 0.4);
            let step = if least > cell * step as f32 {
                step.max((least / cell.max(1.0e-5)).ceil() as usize)
            } else {
                step
            };
            let cc = grid.cols.div_ceil(step);
            let cr = grid.rows.div_ceil(step);
            let coarse: &[bool] = if step == 1 {
                &grid.filled
            } else {
                self.coarse.clear();
                self.coarse.resize(cc * cr, false);
                for (i, &visible) in grid.filled.iter().enumerate() {
                    if visible {
                        self.coarse[(i / grid.cols) / step * cc + (i % grid.cols) / step] = true;
                    }
                }
                &self.coarse
            };
            let spacing = cell * step as f32;
            let far = grid.farthest(view.frame);
            let mid = -grid.depth * 0.5;
            for r in 0..cr {
                for c in 0..cc {
                    let i = r * cc + c;
                    if !coarse[i]
                        || !(c == 0
                            || r == 0
                            || c + 1 == cc
                            || r + 1 == cr
                            || !coarse[i - 1]
                            || !coarse[i + 1]
                            || !coarse[i - cc]
                            || !coarse[i + cc])
                    {
                        continue;
                    }
                    let s = ((c as f32 + 0.5) * step as f32 / grid.cols as f32).min(1.0);
                    let t = ((r as f32 + 0.5) * step as f32 / grid.rows as f32).min(1.0);
                    let center = grid.point([s, t, mid]);
                    if let Some(fit) = fit_disc(view, center, discs.radius(spacing), far, light) {
                        discs.emit(center, spacing, sheet, fit, sink);
                    }
                }
            }
        }
    }

    fn edges(
        &mut self,
        view: &mut View<'_>,
        discs: &Discs<'_>,
        light: LightDepth<'_>,
        sink: &mut dyn FxSink,
    ) {
        if view.parts.shell.is_empty() {
            return;
        }
        let mut spacing = 0.0625_f32
            .max(pixels(view.mesh, view.frame, 2.5))
            .max((discs.inner + discs.reach / discs.rings as f32) * 0.4)
            .max((discs.inner + discs.reach) * 0.5);
        let only_outer = discs.inner > 0.0 && view.frame.outline && view.frame.view_known;
        while !self.edge_points(view, spacing, only_outer) {
            spacing *= 2.0;
        }
        self.duplicates.clear();
        for &(_, key) in &self.points {
            *self.duplicates.entry(key).or_default() += 1;
        }
        let far = farthest_corner(view.mesh, view.frame);
        for &(p, key) in &self.points {
            if let Some(fit) = fit_disc(view, p, discs.radius(spacing), far, light) {
                let weight = 1.0 / self.duplicates[&key] as f32;
                discs.emit(p, spacing, weight, fit, sink);
            }
        }
    }

    fn edge_points(&mut self, view: &mut View<'_>, spacing: f32, only_outer: bool) -> bool {
        self.points.clear();
        let f = view.frame;
        let depth = if f.view_known && f.eye_known {
            near_depth(view.mesh.center(), f).max(0.001)
        } else {
            1.0
        };
        for &i in &view.parts.shell {
            let quad = &view.mesh.quads()[i];
            for (e, on) in view.parts.silhouette[i].into_iter().enumerate() {
                if !on {
                    continue;
                }
                let a = quad.xyz[e];
                let d = sub(quad.xyz[(e + 1) & 3], a);
                let len = length(d);
                let steps = round(len / spacing).max(1);
                let across = f.view_known.then(|| edge_across(quad, e, f)).flatten();
                for k in 0..steps {
                    let p = offset(a, d, (k as f32 + 0.5) / steps as f32);
                    if let Some(m) = across
                        && view.covered(offset(p, m, spacing * 0.5), None)
                    {
                        continue;
                    }
                    if f.view_known && nearer_than_near(p, f) {
                        continue;
                    }
                    if only_outer
                        && let Some(m) = across
                        && !view.outer_at(offset(p, m, spacing * 0.5), m, d.map(|x| x / len), None)
                    {
                        continue;
                    }
                    let key = if f.view_known {
                        let [sa, sb] = if f.eye_known {
                            let d = sub(p, f.eye);
                            let w = dot(d, f.forward).max(1.0e-4);
                            [dot(d, f.right) / w * depth, dot(d, f.up) / w * depth]
                        } else {
                            [dot(p, f.right), dot(p, f.up)]
                        };
                        i64::from(round(sa / spacing)) << 32 | i64::from(round(sb / spacing) as u32)
                    } else {
                        point_key(p)
                    };
                    self.points.push((p, key));
                    // This pass will be discarded at the reference's adaptive
                    // spacing threshold, so stop as soon as it is exceeded.
                    if self.points.len() > 640 && spacing < 0.5 {
                        return false;
                    }
                }
            }
        }
        true
    }
}

fn fit_disc(
    view: &View<'_>,
    center: Vec3,
    radius: f32,
    far: f32,
    light: LightDepth<'_>,
) -> Option<Fit> {
    let f = view.frame;
    if !f.view_known {
        return Some(Fit::None);
    }
    if !f.eye_known {
        return Some(Fit::shift((far - dot(center, f.ray) + FAR_GAP).max(0.0)));
    }
    let plane = near_depth(center, f);
    if plane < 2.0 * radius {
        return None;
    }
    if view.screen.depth_ready() {
        Some(
            view.screen
                .disc_fit(center, radius, plane, f, light.outline, light.reach),
        )
    } else {
        Some(Fit::scale(
            ((far + FAR_GAP) / plane)
                .min(1.0 + 2.0 * view.mesh.size().max(0.05) / plane)
                .max(1.0),
        ))
    }
}
