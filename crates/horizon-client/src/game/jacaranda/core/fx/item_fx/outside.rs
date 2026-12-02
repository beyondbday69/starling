//! The exterior of an item in screen space. Closing small gaps before filling
//! from the border keeps outlines from tracing enclosed holes in solid models.

use super::super::super::particle::QuadKind;
use super::super::{
    FxFrame, Mesh,
    math::{Vec3, dot, offset},
};
use super::{
    Gaps, View,
    groups::flood,
    near_depth,
    projection::{Screen, opaque_at, project},
};

#[derive(Default)]
pub(super) struct Outside {
    ready: bool,
    origin: [f32; 2],
    step: f32,
    width: usize,
    height: usize,
    cover: Vec<bool>,
    closed: Vec<bool>,
    temp: Vec<bool>,
    open: Vec<bool>,
    queue: Vec<usize>,
}

impl Outside {
    pub fn reset(&mut self) {
        self.ready = false;
    }

    pub fn ensure(&mut self, mesh: &Mesh, frame: &FxFrame, screen: &Screen, gaps: Gaps) {
        if self.ready {
            return;
        }
        self.ready = true;
        let spans = screen.span();
        let step = spans[0].max(spans[1]) / 64.0;
        if step <= 0.0 || !step.is_finite() {
            self.width = 0;
            return;
        }
        let depth = if frame.eye_known {
            near_depth(mesh.center(), frame).max(0.001)
        } else {
            1.0
        };
        let radius = ((gaps.outside / depth / step * 0.5 - 0.01).ceil() as usize).min(8);
        let border = radius + 2;
        let [w, h] = spans.map(|s| ((s / step).ceil() as usize).min(64) + border * 2);
        self.width = w;
        self.height = h;
        self.step = step;
        self.origin = screen.origin.map(|x| x - border as f32 * step);
        self.cover.clear();
        self.cover.resize(w * h, false);
        let [oa, ob] = self.origin;
        for (q, p) in screen.boxes() {
            let quad = &mesh.quads()[q];
            let j0 = ((p.bounds.min[1] - ob) / step - 0.5).ceil() as i32;
            let j1 = ((p.bounds.max[1] - ob) / step - 0.5).floor() as i32;
            for j in j0.max(0)..=j1.min(h as i32 - 1) {
                let b = ob + (j as f32 + 0.5) * step;
                let mut lo = f32::MAX;
                let mut hi = -f32::MAX;
                for v in 0..4 {
                    let [a0, b0] = p.corners[v];
                    let [a1, b1] = p.corners[(v + 1) & 3];
                    if (b - b0) * (b - b1) <= 0.0 && b0 != b1 {
                        let a = a0 + (b - b0) / (b1 - b0) * (a1 - a0);
                        lo = lo.min(a);
                        hi = hi.max(a);
                    }
                }
                if lo > hi {
                    continue;
                }
                let i0 = ((lo - oa) / step - 0.5).ceil() as i32;
                let i1 = ((hi - oa) / step - 0.5).floor() as i32;
                for i in i0.max(0)..=i1.min(w as i32 - 1) {
                    let cell = j as usize * w + i as usize;
                    if self.cover[cell] {
                        continue;
                    }
                    if quad.kind == QuadKind::Face {
                        let a = oa + (i as f32 + 0.5) * step;
                        let pos = std::array::from_fn(|k| {
                            let a_r = a * frame.right[k];
                            let b_u = b * frame.up[k];
                            if frame.eye_known {
                                frame.eye[k] + frame.forward[k] + a_r + b_u
                            } else {
                                a_r + b_u
                            }
                        });
                        if !opaque_at(quad, pos, frame) {
                            continue;
                        }
                    }
                    self.cover[cell] = true;
                }
            }
        }
        self.close(radius);
        flood(&self.closed, w, h, &mut self.open, &mut self.queue);
    }

    fn close(&mut self, radius: usize) {
        let (w, h) = (self.width, self.height);
        self.closed.resize(w * h, false);
        if radius == 0 {
            self.closed.copy_from_slice(&self.cover);
            return;
        }
        self.temp.resize(w * h, false);
        // Separable square dilation then erosion, retaining the sampled cover.
        for (i, out) in self.temp.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            *out =
                (x.saturating_sub(radius)..=(x + radius).min(w - 1)).any(|x| self.cover[y * w + x]);
        }
        for (i, out) in self.closed.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            *out =
                (y.saturating_sub(radius)..=(y + radius).min(h - 1)).any(|y| self.temp[y * w + x]);
        }
        for (i, out) in self.temp.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            *out = x >= radius
                && x + radius < w
                && (x - radius..=x + radius).all(|x| self.closed[y * w + x]);
        }
        for (i, out) in self.closed.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            *out = self.cover[i]
                || (y >= radius
                    && y + radius < h
                    && (y - radius..=y + radius).all(|y| self.temp[y * w + x]));
        }
    }

    pub fn reaches_border(
        &self,
        point: Vec3,
        frame: &FxFrame,
        channel: impl FnOnce() -> bool,
    ) -> bool {
        if self.width == 0 {
            return true;
        }
        let Some(xy) = project(frame, point) else {
            return false;
        };
        let [x, y] = std::array::from_fn(|i| (xy[i] - self.origin[i]) / self.step);
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let Some(cell) = self.cell(i, j) else {
            return true;
        };
        if self.open[cell] {
            return true;
        }
        if !self.cover[cell] {
            return self.closed[cell] && !channel();
        }

        let di = if x - i as f32 >= 0.5 { 1 } else { -1 };
        let dj = if y - j as f32 >= 0.5 { 1 } else { -1 };
        let nearby = [
            self.cell(i + di, j),
            self.cell(i, j + dj),
            self.cell(i + di, j + dj),
        ];
        nearby.into_iter().flatten().any(|n| self.open[n])
            || nearby
                .into_iter()
                .flatten()
                .any(|n| self.closed[n] && !self.cover[n])
                && !channel()
    }

    fn cell(&self, x: i32, y: i32) -> Option<usize> {
        if (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y) {
            Some(y as usize * self.width + x as usize)
        } else {
            None
        }
    }
}

impl View<'_> {
    pub fn outer_at(
        &mut self,
        point: Vec3,
        across: Vec3,
        along: Vec3,
        ignore: Option<usize>,
    ) -> bool {
        if !self.frame.view_known {
            return true;
        }
        self.outside
            .ensure(self.mesh, self.frame, self.screen, self.gaps);
        self.outside.reaches_border(point, self.frame, || {
            let reach = (self.gaps.outside - self.gaps.band_half).max(1.0e-4);
            for s in 1..=4 {
                let q = offset(point, across, reach * s as f32 / 4.0);
                if self.covered(q, ignore) {
                    return self.covered(offset(q, along, self.gaps.outside), ignore)
                        && self.covered(offset(q, along, -self.gaps.outside), ignore);
                }
            }
            false
        })
    }
}
