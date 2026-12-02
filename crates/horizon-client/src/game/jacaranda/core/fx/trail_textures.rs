//! Procedural ribbon masks. The moving bands scroll their UVs over these tiles.

use super::super::{color::round, style::TrailShape};

/// Texture slots used by both the ribbon geometry and its renderer.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TrailTexture {
    Soft,
    Flame,
    Frost,
    Smoke,
    Solid,
    Halo,
    Streaks,
    Crystals,
    Stardust,
    Glitter,
    Runes,
    Ragged,
}

impl TrailTexture {
    pub const ALL: [Self; 12] = [
        Self::Soft,
        Self::Flame,
        Self::Frost,
        Self::Smoke,
        Self::Solid,
        Self::Halo,
        Self::Streaks,
        Self::Crystals,
        Self::Stardust,
        Self::Glitter,
        Self::Runes,
        Self::Ragged,
    ];

    pub const fn band(shape: TrailShape) -> Self {
        match shape {
            TrailShape::Flame => Self::Flame,
            TrailShape::Frost => Self::Frost,
            TrailShape::Smoke => Self::Smoke,
            TrailShape::Pixel => Self::Solid,
            TrailShape::Stardust => Self::Stardust,
            TrailShape::Runes => Self::Runes,
            _ => Self::Streaks,
        }
    }

    pub fn make(self) -> TrailPicture {
        match self {
            Self::Soft => sampled(4, 64, true, |_, v| soft_across(v)),
            Self::Flame => flame(),
            Self::Frost => frost(),
            Self::Smoke => smoke(),
            Self::Solid => sampled(4, 16, false, |_, v| if v < 1.0 / 16.0 { 0.0 } else { 1.0 }),
            Self::Halo => halo(),
            Self::Streaks => streaks(),
            Self::Crystals => crystals(),
            Self::Stardust => stardust(),
            Self::Glitter => glitter(),
            Self::Runes => runes(),
            Self::Ragged => ragged(),
        }
    }
}

#[derive(Debug)]
pub struct TrailPicture {
    pub width: usize,
    pub height: usize,
    /// White RGB and a procedural alpha channel, row-major `0xAARRGGBB`.
    pub argb: Vec<u32>,
    pub linear: bool,
}

fn center(index: usize, size: usize) -> f32 {
    (index as f32 + 0.5) / size as f32
}

fn samples<T>(width: usize, height: usize, sample: impl Fn(f32, f32) -> T) -> Vec<T> {
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        let v = center(y, height);
        pixels.extend((0..width).map(|x| sample(center(x, width), v)));
    }
    pixels
}

fn sampled(
    width: usize,
    height: usize,
    linear: bool,
    sample: impl Fn(f32, f32) -> f32,
) -> TrailPicture {
    TrailPicture {
        width,
        height,
        argb: samples(width, height, |u, v| alpha(sample(u, v))),
        linear,
    }
}

fn columns<F: Fn(f32) -> f32>(
    width: usize,
    height: usize,
    sample_column: impl Fn(f32) -> F,
) -> TrailPicture {
    let mut argb = vec![0; width * height];
    for x in 0..width {
        let column = sample_column(center(x, width));
        for y in 0..height {
            argb[y * width + x] = alpha(column(center(y, height)));
        }
    }
    TrailPicture {
        width,
        height,
        argb,
        linear: true,
    }
}

fn picture(width: usize, height: usize, mask: Vec<f32>) -> TrailPicture {
    TrailPicture {
        width,
        height,
        argb: mask.into_iter().map(alpha).collect(),
        linear: true,
    }
}

fn alpha(a: f32) -> u32 {
    (round(a * 255.0).clamp(0, 255) as u32) << 24 | 0x00ff_ffff
}

fn soft_across(v: f32) -> f32 {
    f64::from(v).powf(1.6) as f32
        * if v > 0.88 {
            1.0 - (v - 0.88) * 3.5
        } else {
            1.0
        }
}

fn flame() -> TrailPicture {
    columns(256, 64, |u| {
        let reach = 0.25 + 0.6 * fbm(u * 28.0, 0.0, 14);
        let edge = 1.0 - reach;
        move |v| {
            let m = smoothstep(edge - 0.1, edge + 0.06, v);
            let flicker = 0.65 + 0.35 * fbm(u * 60.0, v * 5.0, 30);
            let mut a = m * flicker * (0.4 + 0.6 * v);
            if v > 0.93 {
                a *= 1.0 - (v - 0.93) * 6.0;
            }
            a
        }
    })
}

fn frost() -> TrailPicture {
    let (w, h) = (128, 32);
    let mut mask = samples(w, h, |u, v| {
        if v > 0.88 {
            0.95
        } else {
            smoothstep(0.0, 0.25, v) * (0.3 + 0.3 * v) + 0.15 * fbm(u * 24.0, v * 4.0, 12)
        }
    });
    let mut rng = JavaRandom::new(7);
    let half = w / 2;
    for _ in 0..20 {
        let y = 4 + rng.index(h - 7);
        let x0 = rng.index(half);
        let len = 6 + rng.index(14);
        let strength = 0.7 + 0.3 * rng.unit();
        let mid = len as f32 * 0.5;
        for i in 0..len {
            let fade = 1.0 - (i as f32 - mid).abs() / mid;
            for copy in 0..2 {
                let x = (x0 + i) % half + copy * half;
                let a = &mut mask[y * w + x];
                *a = a.max(strength * (0.4 + 0.6 * fade));
            }
        }
    }
    picture(w, h, mask)
}

fn smoke() -> TrailPicture {
    sampled(128, 32, true, |u, v| {
        let envelope = (std::f64::consts::PI * f64::from(v)).sin().powf(0.8) as f32;
        smoothstep(0.15, 0.5, fbm(u * 16.0, v * 3.0, 8)) * envelope
    })
}

fn halo() -> TrailPicture {
    sampled(4, 64, true, |_, v| {
        let d = v - 0.61;
        let s = if d < 0.0 { 0.3 } else { 0.17 };
        f64::from(-(d / s) * (d / s)).exp() as f32
    })
}

fn streaks() -> TrailPicture {
    sampled(128, 64, true, |u, v| {
        let streak = fbm(u * 6.0, v * 22.0, 3);
        (soft_across(v) * (0.62 + 0.6 * smoothstep(0.42, 0.78, streak))).min(1.0)
    })
}

fn crystals() -> TrailPicture {
    let (w, h) = (512, 96);
    let tip = 0.29;
    let mut mask = samples(w, h, |_, v| {
        if v < tip {
            0.35 + 0.55 * smoothstep(0.0, tip, v)
        } else {
            0.0
        }
    });
    let mut rng = JavaRandom::new(19);
    let half = (w / 2) as f32;
    for _ in 0..18 {
        let cx = rng.unit() * half;
        let half_width = 2.5 + rng.unit() * 4.0;
        let height = 0.3 + 0.7 * rng.unit();
        let lean = (rng.unit() - 0.5) * 4.0;
        let strength = 0.75 + 0.25 * rng.unit();
        for (y, row) in mask.chunks_exact_mut(w).enumerate() {
            let up = (center(y, h) - tip) / (1.0 - tip);
            if !(0.0..=height).contains(&up) {
                continue;
            }
            let left = 1.0 - up / height;
            let center = cx + lean * up / height;
            let edge = half_width * left;
            for copy in 0..2 {
                let center = center + copy as f32 * half;
                for (x, a) in row.iter_mut().enumerate() {
                    let dx = (x as f32 + 0.5 - center).abs();
                    if dx < edge + 1.0 {
                        let m = (edge + 1.0 - dx).min(1.0) * strength * (0.7 + 0.3 * left);
                        *a = a.max(m);
                    }
                }
            }
        }
    }
    picture(w, h, mask)
}

fn stardust() -> TrailPicture {
    let (w, h) = (256, 64);
    let mut mask = samples(w, h, |u, v| {
        let across =
            f64::from(v).powf(1.2) as f32 * if v > 0.9 { 1.0 - (v - 0.9) * 6.0 } else { 1.0 };
        let cloud = fbm(u * 10.0, v * 4.0, 5);
        across * (0.3 + 0.7 * smoothstep(0.3, 0.8, cloud))
    });
    specks(&mut mask, w, h, 26, 31, 0.15);
    picture(w, h, mask)
}

fn glitter() -> TrailPicture {
    let (w, h) = (192, 48);
    let mut mask = vec![0.0; w * h];
    specks(&mut mask, w, h, 34, 43, 0.25);
    picture(w, h, mask)
}

fn specks(mask: &mut [f32], w: usize, h: usize, count: usize, seed: u64, from: f32) {
    let mut rng = JavaRandom::new(seed);
    let half = w / 2;
    for _ in 0..count {
        let x0 = rng.index(half);
        let y0 = (h as f32 * (from + (1.0 - from) * rng.unit().sqrt())) as i32 - 1;
        let y0 = y0.clamp(1, h as i32 - 2);
        let strength = 0.7 + 0.3 * rng.unit();
        let arm = if rng.unit() < 0.35 {
            2 + rng.index(3)
        } else {
            1
        };
        for copy in 0..2 {
            let cx = x0 + copy * half;
            put(mask, w, cx, y0, strength);
            for d in 1..=arm {
                let a = strength
                    * if arm == 1 {
                        0.45
                    } else {
                        0.8 * (1.0 - (d as f32 - 1.0) / arm as f32)
                    };
                put(mask, w, (cx + d) % w, y0, a);
                put(mask, w, (cx + w - d) % w, y0, a);
                put(mask, w, cx, y0 + d as i32, a);
                put(mask, w, cx, y0 - d as i32, a);
            }
        }
    }
}

fn put(mask: &mut [f32], w: usize, x: usize, y: i32, a: f32) {
    if y >= 0
        && let Some(pixel) = mask.get_mut(y as usize * w + x)
    {
        *pixel = pixel.max(a);
    }
}

fn runes() -> TrailPicture {
    const STROKES: [[i32; 4]; 12] = [
        [0, 0, 0, 4],
        [2, 0, 2, 4],
        [1, 0, 1, 4],
        [0, 0, 2, 0],
        [0, 2, 2, 2],
        [0, 4, 2, 4],
        [0, 0, 2, 2],
        [2, 2, 0, 4],
        [0, 2, 2, 4],
        [0, 1, 1, 0],
        [1, 4, 2, 3],
        [0, 3, 2, 1],
    ];
    let (w, h) = (320, 48);
    let mut mask = samples(w, h, |_, v| soft_across(v) * 0.22);
    let cells = 10;
    let cell_width = w / 2 / cells;
    let mut rng = JavaRandom::new(23);
    let top = (h as f32 * 0.42) as i32;
    let bottom = (h as f32 * 0.88) as i32;
    for cell in 0..cells {
        let left = cell * cell_width + cell_width / 4;
        let right = cell * cell_width + cell_width * 3 / 4;
        let count = 2 + rng.index(3);
        let dot = rng.unit() < 0.45;
        let x = |i: usize| left as f32 + ((right - left) * i) as f32 / 2.0;
        let y = |i| top as f32 + ((bottom - top) * i) as f32 / 4.0;
        let mut used = 0u16;
        for _ in 0..count {
            let stroke = rng.index(STROKES.len());
            if used & (1 << stroke) == 0 {
                used |= 1 << stroke;
                let [x0, y0, x1, y1] = STROKES[stroke];
                line(
                    &mut mask,
                    w,
                    h,
                    [x(x0 as usize), y(y0)],
                    [x(x1 as usize), y(y1)],
                    1.9,
                );
            }
        }
        if dot {
            let at = [x(rng.index(3)), top as f32 - 4.0];
            line(&mut mask, w, h, at, at, 1.6);
        }
    }
    picture(w, h, mask)
}

fn line(mask: &mut [f32], w: usize, h: usize, [x0, y0]: [f32; 2], [x1, y1]: [f32; 2], radius: f32) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = f64::from(dx).hypot(f64::from(dy)) as f32;
    let min_x = (x0.min(x1) - radius - 1.0).floor() as i32;
    let max_x = (x0.max(x1) + radius + 1.0).ceil() as i32;
    let min_y = (y0.min(y1) - radius - 1.0).floor() as i32;
    let max_y = (y0.max(y1) + radius + 1.0).ceil() as i32;
    for y in min_y.max(0)..=max_y.min(h as i32 - 1) {
        for x in min_x..=max_x {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = if len < 1e-4 {
                0.0
            } else {
                (((px - x0) * dx + (py - y0) * dy) / (len * len)).clamp(0.0, 1.0)
            };
            let d = f64::from(px - (x0 + dx * t)).hypot(f64::from(py - (y0 + dy * t))) as f32;
            let m = (radius + 0.5 - d).clamp(0.0, 1.0);
            if m > 0.0 {
                for copy in 0..2 {
                    let xx = (x + copy * (w / 2) as i32).rem_euclid(w as i32);
                    put(mask, w, xx as usize, y, m);
                }
            }
        }
    }
}

fn ragged() -> TrailPicture {
    columns(128, 48, |u| {
        let tear = fbm(u * 24.0, 0.0, 12);
        let spike = fbm(u * 64.0, 3.0, 32);
        let outer = 0.58 + 0.3 * tear + 0.12 * smoothstep(0.55, 0.8, spike);
        move |v| {
            let a = smoothstep(0.25, 0.5, v) * (1.0 - smoothstep(outer - 0.05, outer + 0.02, v));
            a * (0.75 + 0.25 * fbm(u * 40.0, v * 6.0, 20))
        }
    })
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn fbm(x: f32, y: f32, period: i32) -> f32 {
    let (mut sum, mut amplitude, mut norm) = (0.0, 0.5, 0.0);
    for octave in 0..4 {
        let frequency = 1 << octave;
        sum += amplitude
            * noise(
                x * frequency as f32,
                y * frequency as f32,
                period * frequency,
            );
        norm += amplitude;
        amplitude *= 0.5;
    }
    sum / norm
}

fn noise(x: f32, y: f32, period: i32) -> f32 {
    let (x0, y0) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let [a, b, c, d] = [
        hash(x0, y0, period),
        hash(x0 + 1, y0, period),
        hash(x0, y0 + 1, period),
        hash(x0 + 1, y0 + 1, period),
    ];
    let ab = a + (b - a) * sx;
    ab + (c + (d - c) * sx - ab) * sy
}

fn hash(x: i32, y: i32, period: i32) -> f32 {
    let xx = x.rem_euclid(period) as u32;
    let h = xx
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 65_535) as f32 / 65_535.0
}

/// The 48-bit LCG documented for `java.util.Random`. Trail masks have fixed
/// seeds and trail emitters use the same draws with a fresh seed.
pub(super) struct JavaRandom(u64);

impl JavaRandom {
    const MULTIPLIER: u64 = 0x5_deec_e66d;
    const MASK: u64 = (1 << 48) - 1;

    pub(super) fn new(seed: u64) -> Self {
        Self((seed ^ Self::MULTIPLIER) & Self::MASK)
    }

    fn bits(&mut self, count: u32) -> u32 {
        self.0 = self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(11) & Self::MASK;
        (self.0 >> (48 - count)) as u32
    }

    pub(super) fn unit(&mut self) -> f32 {
        self.bits(24) as f32 / (1u32 << 24) as f32
    }

    pub(super) fn index(&mut self, len: usize) -> usize {
        debug_assert!((1..=i32::MAX as usize).contains(&len));
        let len = len as u32;
        if len.is_power_of_two() {
            return ((u64::from(self.bits(31)) * u64::from(len)) >> 31) as usize;
        }
        let limit = ((1u32 << 31) / len) * len;
        loop {
            let bits = self.bits(31);
            if bits < limit {
                return (bits % len) as usize;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_masks_match_the_reference_atlas() {
        // Captured with TrailTextures.make on the JVM: dimensions, filtering,
        // and a rolling digest over the row-major packed pixel values.
        let expected = [
            (4, 64, true, 0x966b_3be7_b85c_1625),
            (256, 64, true, 0xb908_2248_a11e_e325),
            (128, 32, true, 0x47f2_1b63_d961_5325),
            (128, 32, true, 0x7499_30b7_2561_5325),
            (4, 16, false, 0xa47f_71ef_780d_7fe5),
            (4, 64, true, 0x7532_40ba_985c_1625),
            (128, 64, true, 0x848d_7931_f4a0_8325),
            (512, 96, true, 0x520e_d0fc_9018_6325),
            (256, 64, true, 0x38d7_cdd1_211e_e325),
            (192, 48, true, 0xfb52_fa5b_b650_4f25),
            (320, 48, true, 0xb8ab_be45_c02f_1725),
            (128, 48, true, 0xebee_10af_4d80_eb25),
        ];
        for (texture, expected) in TrailTexture::ALL.into_iter().zip(expected) {
            let p = texture.make();
            assert_eq!(p.argb.len(), p.width * p.height);
            let digest = p.argb.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &c| {
                (hash ^ u64::from(c)).wrapping_mul(0x0100_0000_01b3)
            });
            assert_eq!(
                (p.width, p.height, p.linear, digest),
                expected,
                "{texture:?}"
            );
        }
    }
}
