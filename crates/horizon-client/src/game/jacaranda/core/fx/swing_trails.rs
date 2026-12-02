//! Sampled blade ribbons; these quads are not part of the attached item mesh.

use std::{collections::HashMap, sync::Arc};

use super::super::{
    color::{Argb, Gradient, round},
    style::{Style, TrailShape},
};
use super::trail_textures::TrailTexture;

const CAPACITY: usize = 64;
const STEP: f64 = 0.035;
const PIECE: f64 = 0.03;
const MAX_PIECES: usize = 10;
const CELL: f64 = 0.085;
const BOLT: f64 = 0.018;
const KINKS: f64 = 110.0;
const MAX_KINKS: i32 = 24;
const HASH_AGE: u64 = -7_046_029_254_386_353_131i64 as u64;
const HASH_LANE: u64 = -4_417_276_706_812_531_889i64 as u64;

#[derive(Clone, Copy, Debug)]
pub struct TrailQuad {
    /// Same space as the sampled blade; the sink can rebase world corners to
    /// the camera and narrow to `f32` without losing the blade's width.
    pub xyz: [[f64; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub argb: [Argb; 4],
    pub additive: bool,
    pub texture: TrailTexture,
}

pub trait TrailSink {
    fn quad(&mut self, quad: TrailQuad);
}

impl<F: FnMut(TrailQuad)> TrailSink for F {
    fn quad(&mut self, quad: TrailQuad) {
        self(quad);
    }
}

#[derive(Default)]
pub struct SwingTrails {
    trails: HashMap<Box<str>, History>,
}

impl SwingTrails {
    /// Record the grip and tip in a stable space for this instance (such as
    /// world coordinates), with `now` measured in seconds.
    pub fn sample(&mut self, key: &str, blade: [[f64; 3]; 2], now: f64, look: &Arc<Style>) {
        let trail = match self.trails.get_mut(key) {
            Some(trail) => trail,
            None => self
                .trails
                .entry(key.into())
                .or_insert_with(|| History::new(look)),
        };
        if !Arc::ptr_eq(&trail.look, look) {
            trail.look = look.clone();
        }
        trail.push(blade, now);
    }

    pub fn forget(&mut self, now: f64) {
        self.trails
            .retain(|_, trail| now - trail.seen <= 2.0 && now >= trail.seen - 1.0);
    }

    pub fn clear(&mut self) {
        self.trails.clear();
    }

    pub fn swing(&self, key: &str) -> f32 {
        self.trails
            .get(key)
            .filter(|trail| trail.count >= 2)
            .map_or(0.0, |trail| {
                speed_gain(trail.at(0).speed.max(trail.at(1).speed)) as f32
            })
    }

    pub fn render(&self, key: &str, sink: &mut dyn TrailSink, now: f64) {
        let Some(history) = self
            .trails
            .get(key)
            .filter(|t| t.count >= 2 && t.look.trail.enabled)
        else {
            return;
        };
        let look = &history.look;
        let trail = &look.trail;
        let ribbon = Ribbon {
            now,
            life: f64::from(trail.length).max(0.05),
            width: f64::from(trail.width).clamp(0.05, 1.0),
            opacity: trail.opacity,
            colors: look.trail_colors(),
        };
        let (layers, edge): (&[Layer], _) = match trail.shape {
            TrailShape::Arc => (&[HALO, SOFT_BAND], Some(EDGE)),
            TrailShape::Streak => (&[THIN_HALO, EDGE, CORE], None),
            TrailShape::Flame => (&[FLAME_HALO, FLAME_BAND, FLAME_INNER], Some(EDGE)),
            TrailShape::Frost => (&[HALO, FROST_BAND, CRYSTALS], Some(COLD_EDGE)),
            TrailShape::Lightning => {
                ribbon.lightning(sink, history);
                return;
            }
            TrailShape::Smoke => (&[SMOKE_BAND, RIM], None),
            TrailShape::Pixel => {
                ribbon.pixels(sink, history);
                return;
            }
            TrailShape::Stardust => (&[HALO, STARDUST_BAND, GLITTER], Some(EDGE)),
            TrailShape::Runes => (&[HALO, RUNE_GLOW, RUNE_BAND], Some(EDGE)),
        };
        for &layer in layers {
            ribbon.band(sink, history, layer, 1.0);
        }
        if trail.tracer
            && let Some(edge) = edge
        {
            ribbon.band(sink, history, edge, 1.0);
            ribbon.band(sink, history, CORE, 1.0);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Sample {
    blade: [[f64; 3]; 2],
    time: f64,
    speed: f32,
}

struct History {
    samples: [Sample; CAPACITY],
    head: usize,
    count: usize,
    seen: f64,
    look: Arc<Style>,
}

impl History {
    fn new(look: &Arc<Style>) -> Self {
        Self {
            samples: [Sample::default(); CAPACITY],
            head: CAPACITY - 1,
            count: 0,
            seen: 0.0,
            look: look.clone(),
        }
    }

    fn index(&self, back: usize) -> usize {
        (self.head + CAPACITY - back) % CAPACITY
    }

    fn at(&self, back: usize) -> &Sample {
        &self.samples[self.index(back)]
    }

    fn push(&mut self, blade: [[f64; 3]; 2], now: f64) {
        let tip = blade[1];
        if self.count > 0 && (now < self.at(0).time || now - self.at(0).time > 0.5) {
            self.count = 0;
            self.head = CAPACITY - 1;
        }
        self.seen = now;
        // Coalesce against the second-last tip. Keep the latest pose and time
        // for slow motions without filling the ring with nearly equal samples.
        let replace = self.count >= 2 && distance_squared(tip, self.at(1).blade[1]) < STEP * STEP;
        let speed = if self.count > 0 {
            let previous = self.at(usize::from(replace));
            (distance_squared(tip, previous.blade[1]).sqrt() / (now - previous.time).max(0.001))
                as f32
        } else {
            0.0
        };
        let sample = Sample {
            blade,
            time: now,
            speed,
        };
        if replace {
            self.samples[self.head] = sample;
            return;
        }
        self.head = (self.head + 1) % CAPACITY;
        self.samples[self.head] = sample;
        self.count = (self.count + 1).min(CAPACITY);
        self.smooth();
    }

    fn smooth(&mut self) {
        // Work from newest to oldest, using the already-smoothed newer neighbor.
        for back in 1..self.count - 1 {
            let index = self.index(back);
            let [near, far] = [self.at(back - 1).blade, self.at(back + 1).blade];
            for (end, at) in self.samples[index].blade.iter_mut().enumerate() {
                for (i, coord) in at.iter_mut().enumerate() {
                    *coord += ((near[end][i] + far[end][i]) * 0.5 - *coord) * 0.2;
                }
            }
        }
    }

    fn segments(&self, now: f64, life: f64) -> impl Iterator<Item = Segment<'_>> {
        (0..self.count - 1)
            .take_while(move |&back| (now - self.at(back).time) / life < 1.0)
            .filter_map(|back| {
                let [a, b] = [self.at(back), self.at(back + 1)];
                let fast = [speed_gain(a.speed), speed_gain(b.speed)];
                (fast[0].max(fast[1]) > 0.01).then(|| Segment {
                    points: [
                        self.at(back.saturating_sub(1)),
                        a,
                        b,
                        self.at((back + 2).min(self.count - 1)),
                    ],
                    fast,
                })
            })
    }
}

fn distance_squared([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> f64 {
    let (x, y, z) = (ax - bx, ay - by, az - bz);
    x * x + y * y + z * z
}

struct Segment<'a> {
    points: [&'a Sample; 4],
    fast: [f64; 2],
}

#[derive(Clone, Copy)]
struct CurvePoint {
    blade: [[f64; 3]; 2],
    time: f64,
    fast: f64,
}

impl CurvePoint {
    fn along(self, t: f64) -> [f64; 3] {
        let [base, tip] = self.blade;
        std::array::from_fn(|k| base[k] + (tip[k] - base[k]) * t)
    }
}

impl Segment<'_> {
    fn at(&self, s: f64) -> CurvePoint {
        let [before, a, b, after] = self.points;
        let blade = std::array::from_fn(|end| {
            std::array::from_fn(|i| {
                catmull_rom(
                    before.blade[end][i],
                    a.blade[end][i],
                    b.blade[end][i],
                    after.blade[end][i],
                    s,
                )
            })
        });
        CurvePoint {
            blade,
            time: a.time + (b.time - a.time) * s,
            fast: self.fast[0] + (self.fast[1] - self.fast[0]) * s,
        }
    }

    fn pieces(self) -> impl Iterator<Item = [CurvePoint; 2]> {
        let [_, a, b, _] = self.points;
        let count = ((distance_squared(a.blade[1], b.blade[1]).sqrt() / PIECE).ceil() as usize)
            .clamp(1, MAX_PIECES);
        let mut near = self.at(0.0);
        (1..=count).map(move |p| {
            let far = self.at(p as f64 / count as f64);
            [std::mem::replace(&mut near, far), far]
        })
    }
}

#[derive(Clone, Copy)]
struct Layer {
    inner: f64,
    beyond: f64,
    line: f64,
    texture: TrailTexture,
    painted: f32,
    added: f32,
    hot: f32,
    white: f32,
    narrows: bool,
    scroll: f32,
}

impl Layer {
    const fn band(
        inner: f64,
        texture: TrailTexture,
        painted: f32,
        added: f32,
        hot: f32,
        scroll: f32,
    ) -> Self {
        Self {
            inner,
            beyond: 0.0,
            line: 0.0,
            texture,
            painted,
            added,
            hot,
            white: 0.0,
            narrows: true,
            scroll,
        }
    }

    const fn line(line: f64, painted: f32, added: f32, hot: f32, white: f32) -> Self {
        Self {
            line,
            white,
            narrows: false,
            ..Self::band(0.0, TrailTexture::Soft, painted, added, hot, 0.0)
        }
    }

    const fn halo(inner: f64, beyond: f64, added: f32) -> Self {
        Self {
            beyond,
            narrows: false,
            ..Self::band(inner, TrailTexture::Halo, 0.0, added, 0.35, 0.0)
        }
    }

    fn bounds(self, width: f64, age: f64) -> [f64; 2] {
        if self.line > 0.0 {
            [1.0 - self.line, 1.0]
        } else {
            let narrow = if self.narrows { 1.0 - 0.45 * age } else { 1.0 };
            [
                1.0 - (width * self.inner).min(1.0) * narrow,
                1.0 + width * self.beyond * narrow,
            ]
        }
    }
}

const HALO: Layer = Layer::halo(0.55, 0.35, 0.3);
const THIN_HALO: Layer = Layer::halo(0.3, 0.22, 0.32);
const SOFT_BAND: Layer = Layer::band(
    1.0,
    TrailTexture::band(TrailShape::Arc),
    0.62,
    0.6,
    0.15,
    0.55,
);
const EDGE: Layer = Layer::line(0.07, 0.7, 0.95, 0.5, 0.3);
const CORE: Layer = Layer::line(0.07 * 0.4, 0.5, 1.0, 0.6, 0.8);
const FLAME_HALO: Layer = Layer::halo(0.7, 0.4, 0.38);
const FLAME_BAND: Layer = Layer::band(
    1.15,
    TrailTexture::band(TrailShape::Flame),
    0.5,
    0.85,
    0.25,
    0.9,
);
const FLAME_INNER: Layer = Layer::band(
    0.6,
    TrailTexture::band(TrailShape::Flame),
    0.3,
    0.7,
    0.55,
    1.7,
);
const FROST_BAND: Layer = Layer::band(
    1.0,
    TrailTexture::band(TrailShape::Frost),
    0.6,
    0.45,
    0.15,
    0.25,
);
const CRYSTALS: Layer = Layer {
    beyond: 0.42,
    white: 0.35,
    narrows: false,
    ..Layer::band(0.12, TrailTexture::Crystals, 0.8, 0.6, 0.4, 0.0)
};
const COLD_EDGE: Layer = Layer::line(0.07, 0.8, 1.0, 0.7, 0.3);
const STORM_HALO: Layer = Layer::halo(0.8, 0.45, 0.4);
const GLOW_BAND: Layer = Layer::band(0.8, TrailTexture::Soft, 0.15, 0.3, 0.3, 0.0);
const SMOKE_BAND: Layer = Layer::band(
    1.3,
    TrailTexture::band(TrailShape::Smoke),
    1.0,
    0.22,
    0.0,
    0.35,
);
const RIM: Layer = Layer {
    beyond: 0.12,
    white: 0.35,
    narrows: false,
    ..Layer::band(0.15, TrailTexture::Ragged, 0.55, 0.85, 0.55, 0.8)
};
const STARDUST_BAND: Layer = Layer::band(
    1.0,
    TrailTexture::band(TrailShape::Stardust),
    0.55,
    0.7,
    0.25,
    0.12,
);
const GLITTER: Layer = Layer {
    white: 0.6,
    ..Layer::band(0.95, TrailTexture::Glitter, 0.35, 1.0, 0.7, -0.22)
};
const RUNE_GLOW: Layer = Layer::band(1.0, TrailTexture::Streaks, 0.22, 0.25, 0.2, 0.4);
const RUNE_BAND: Layer = Layer {
    white: 0.3,
    ..Layer::band(
        0.9,
        TrailTexture::band(TrailShape::Runes),
        0.55,
        1.0,
        0.35,
        0.3,
    )
};

struct Ribbon<'a> {
    now: f64,
    life: f64,
    width: f64,
    opacity: f32,
    colors: &'a Gradient,
}

impl Ribbon<'_> {
    fn age(&self, at: CurvePoint) -> f64 {
        ((self.now - at.time) / self.life).clamp(0.0, 1.0)
    }

    fn band(&self, sink: &mut dyn TrailSink, trail: &History, layer: Layer, gain: f32) {
        let phase = self.now * f64::from(layer.scroll);
        let phase = (phase - phase.floor()) * 0.5;
        for points in trail
            .segments(self.now, self.life)
            .flat_map(Segment::pieces)
        {
            let age = points.map(|p| self.age(p));
            if age[0] >= 1.0 {
                continue;
            }
            let xyz = corners(points, age.map(|t| layer.bounds(self.width, t)));
            // Set the moving half-tile window, including backward-scrolling
            // layers, here rather than depending on renderer texture wrapping.
            let u = age.map(|t| {
                if layer.scroll != 0.0 {
                    (t * 0.5 + phase) as f32
                } else {
                    t as f32
                }
            });
            let uv = texcoords(u, [0.0, 1.0]);
            for (additive, opacity) in [(false, layer.painted), (true, layer.added)] {
                if opacity > 0.0 {
                    let color = |i: usize| {
                        let t = age[i];
                        let fast = points[i].fast as f32;
                        let fade = (1.0 - t).powf(1.6) as f32;
                        let c = if additive {
                            let hot = (1.0 - smoothstep(0.0, 0.3, t)) as f32;
                            self.colors
                                .sample(t as f32)
                                .lighten((layer.hot * hot + layer.white).min(1.0))
                        } else {
                            let offset = if layer.line > 0.0 { 0.15 } else { 0.35 };
                            let c = self.colors.sample((offset + t * 0.65).min(1.0) as f32);
                            if layer.white > 0.0 {
                                c.lighten(layer.white * 0.5)
                            } else {
                                c
                            }
                        };
                        c.with_alpha(alpha(opacity * (self.opacity * fade * fast * gain)))
                    };
                    let (a, b) = (color(0), color(1));
                    sink.quad(TrailQuad {
                        xyz,
                        uv,
                        argb: [a, a, b, b],
                        additive,
                        texture: layer.texture,
                    });
                }
            }
        }
    }

    fn pixels(&self, sink: &mut dyn TrailSink, trail: &History) {
        let mut distance = 0.0;
        let width = (self.width * 0.8).min(1.0);
        for points @ [near, far] in trail
            .segments(self.now, self.life)
            .flat_map(Segment::pieces)
        {
            let age = self.age(near);
            if age < 1.0 && distance % CELL <= 0.0697 {
                let column = (distance / CELL).floor() as i64;
                let stepped = ((1.0 - age) * 4.0).ceil() / 4.0;
                let rows = (stepped * 3.0).ceil() as usize;
                let fast = near.fast.min(far.fast) as f32;
                for row in 0..rows {
                    let outer = 1.0 - width * row as f64 / 3.0;
                    let inner = 1.0 - width * (row + 1) as f64 / 3.0 + width * 0.03;
                    let xyz = corners(points, [[inner, outer]; 2]);
                    let uv = texcoords([0.5; 2], [0.2, 1.0]);
                    let h = (column as u64)
                        .wrapping_mul(HASH_AGE)
                        .wrapping_add((row as u64).wrapping_mul(HASH_LANE));
                    let shade = 0.65 + 0.35 * (((h ^ (h >> 29)) >> 7) & 255) as f32 / 255.0;
                    let color = self
                        .colors
                        .sample(((1.0 - stepped) as f32 + row as f32 * 0.12).min(1.0));
                    for (additive, gain) in [(false, 0.65), (true, 0.55)] {
                        let c = if additive { color.lighten(0.15) } else { color };
                        let a = gain * self.opacity * stepped as f32 * shade * fast;
                        sink.quad(TrailQuad {
                            xyz,
                            uv,
                            argb: [c.with_alpha(alpha(a)); 4],
                            additive,
                            texture: TrailTexture::Solid,
                        });
                    }
                }
            }
            distance += distance_squared(near.blade[1], far.blade[1]).sqrt();
        }
    }

    fn lightning(&self, sink: &mut dyn TrailSink, trail: &History) {
        let tick = (self.now * 16.0).floor() as i64;
        let flash = flicker(tick);
        self.band(sink, trail, STORM_HALO, flash);
        self.band(sink, trail, GLOW_BAND, flash);
        for index in 0..3 {
            let bolt = Bolt {
                tick,
                index,
                width: self.width,
            };
            let half = if index == 2 { BOLT * 0.6 } else { BOLT };
            let strength = if index == 2 { 0.65 } else { 1.0 } * flash;
            for segment in trail.segments(self.now, self.life) {
                let [_, a, b, _] = segment.points;
                let (ta, tb) = (a.time, b.time);
                let mut near = segment.at(0.0);
                // Kinks are anchored to the trail's sample clock, not to the
                // lengths or piece splits used by the smooth bands.
                if ta - tb > 1e-6 {
                    let mut k = (ta * KINKS).floor() as i64;
                    let mut made = 0;
                    while k as f64 / KINKS > tb && made < MAX_KINKS {
                        let s = (ta - k as f64 / KINKS) / (ta - tb);
                        if s > 1e-6 && s < 0.999_999 {
                            let far = segment.at(s);
                            let from = bolt.along(far.time);
                            self.stroke(
                                sink,
                                [near, far],
                                [bolt.along(near.time), from],
                                half,
                                [strength; 2],
                            );
                            if let Some(reach) = bolt.fork_reach(k) {
                                let end = (ta - (k as f64 - 1.6) / KINKS) / (ta - tb);
                                if end < 1.0 {
                                    let tip = segment.at(end.max(0.0));
                                    self.stroke(
                                        sink,
                                        [far, tip],
                                        [from, from + reach],
                                        half * 0.6,
                                        [strength * 0.85, 0.0],
                                    );
                                }
                            }
                            near = far;
                            made += 1;
                        }
                        let Some(previous) = k.checked_sub(1) else {
                            break;
                        };
                        k = previous;
                    }
                }
                let far = segment.at(1.0);
                self.stroke(
                    sink,
                    [near, far],
                    [bolt.along(near.time), bolt.along(far.time)],
                    half,
                    [strength; 2],
                );
            }
        }
    }

    fn stroke(
        &self,
        sink: &mut dyn TrailSink,
        points: [CurvePoint; 2],
        along: [f64; 2],
        half: f64,
        strengths: [f32; 2],
    ) {
        let age = points.map(|p| self.age(p));
        if age[0] >= 1.0 {
            return;
        }
        let xyz = corners(points, along.map(|a| [a - half, a + half]));
        let uv = texcoords([0.5; 2], [0.5, 1.0]);
        for (additive, gain) in [(false, 0.7), (true, 1.0)] {
            let color = |i: usize| {
                let t = age[i];
                let fade = (1.0 - t).powf(1.2) as f32 * points[i].fast as f32 * strengths[i];
                let c = if additive {
                    self.colors.sample((t * 0.4) as f32).lighten(0.65)
                } else {
                    self.colors.sample((0.2 + t * 0.5).min(1.0) as f32)
                };
                c.with_alpha(alpha(gain * self.opacity * fade))
            };
            let (a, b) = (color(0), color(1));
            sink.quad(TrailQuad {
                xyz,
                uv,
                argb: [a, a, b, b],
                additive,
                texture: TrailTexture::Solid,
            });
        }
    }
}

fn corners(
    [a, b]: [CurvePoint; 2],
    [[inner_a, outer_a], [inner_b, outer_b]]: [[f64; 2]; 2],
) -> [[f64; 3]; 4] {
    [
        a.along(inner_a),
        a.along(outer_a),
        b.along(outer_b),
        b.along(inner_b),
    ]
}

fn texcoords([a, b]: [f32; 2], [inner, outer]: [f32; 2]) -> [[f32; 2]; 4] {
    [[a, inner], [a, outer], [b, outer], [b, inner]]
}

fn alpha(a: f32) -> i32 {
    round(a.clamp(0.0, 1.0) * 255.0)
}

struct Bolt {
    tick: i64,
    index: u64,
    width: f64,
}

impl Bolt {
    fn fork_reach(&self, k: i64) -> Option<f64> {
        const MIX: u64 = -2_960_836_687_051_489_901i64 as u64;
        let h = (k as u64).wrapping_mul(MIX)
            ^ (self.tick as u64).wrapping_mul(HASH_AGE)
            ^ (self.index + 7).wrapping_mul(HASH_LANE);
        let h = (h ^ (h >> 32)).wrapping_mul(MIX);
        let h = h ^ (h >> 32);
        let chance = ((h >> 8) & 65_535) as f32 / 65_535.0;
        (chance <= 0.32).then_some(self.width * if (h >> 30) & 1 == 0 { 0.28 } else { -0.28 })
    }

    fn along(&self, time: f64) -> f64 {
        let k = time * KINKS;
        let k0 = k.floor() as i64;
        let f = k - k0 as f64;
        let a = self.kink(k0);
        1.0 - self.width * (a + (self.kink(k0.wrapping_add(1)) - a) * f)
    }

    fn kink(&self, k: i64) -> f64 {
        let h = (k as u64).wrapping_mul(HASH_AGE)
            ^ (self.tick as u64).wrapping_mul(HASH_LANE)
            ^ (self.index + 1).wrapping_mul(1_609_587_929_392_839_161);
        let h = (h ^ (h >> 33)).wrapping_mul(-49_064_778_989_728_563i64 as u64);
        0.08 + 0.55 * (((h ^ (h >> 33)) >> 11) & 1_048_575) as f64 / 1_048_575.0
    }
}

fn flicker(tick: i64) -> f32 {
    let h = (tick as u64).wrapping_mul(HASH_AGE);
    let h = (h ^ (h >> 31)).wrapping_mul(-4_658_895_280_553_007_687i64 as u64);
    let r = (((h ^ (h >> 29)) >> 11) & 65_535) as f32 / 65_535.0;
    if r < 0.14 { 1.7 } else { 0.6 + 0.5 * r }
}

fn catmull_rom(p0: f64, p1: f64, p2: f64, p3: f64, s: f64) -> f64 {
    let s2 = s * s;
    let s3 = s2 * s;
    0.5 * (2.0 * p1
        + (-p0 + p2) * s
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * s2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * s3)
}

fn speed_gain(speed: f32) -> f64 {
    smoothstep(2.5, 6.0, f64::from(speed))
}

fn smoothstep(a: f64, b: f64, at: f64) -> f64 {
    let t = ((at - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_matches_the_reference_ribbons() {
        let samples = [
            [6.91, 0.30, 0.1, 1.10, 0.05],
            [6.98, 0.40, 0.2, 0.82, 0.51],
            [7.035, 0.45, 0.25, 0.71, 0.77],
            [7.095, 0.44, 0.22, 0.69, 0.81],
            [7.145, 0.36, 0.28, 0.31, 1.01],
            [7.198, 0.41, 0.21, -0.11, 0.94],
            [7.242, 0.40, 0.14, -0.32, 0.88],
            [7.292, 0.52, 0.17, -0.13, 0.93],
        ];
        // Count and digest of emitted Java quads (xyz, uv, tint, blend, texture)
        // for a moving blade, then for the same ribbon with its tail expired.
        let expected = [
            (
                TrailShape::Arc,
                [(336, 0x92c0_6274_0487_c99d), (203, 0x9881_cf38_bb55_c659)],
            ),
            (
                TrailShape::Streak,
                [(240, 0x6425_8812_24ae_4230), (145, 0xf0c5_f8b5_76b4_cbad)],
            ),
            (
                TrailShape::Flame,
                [(432, 0x344b_0978_a8a2_b7e9), (261, 0x6136_94aa_6c60_1a80)],
            ),
            (
                TrailShape::Frost,
                [(432, 0x4fcb_f937_6405_89d7), (261, 0xe26c_842e_5063_a10c)],
            ),
            (
                TrailShape::Lightning,
                [(408, 0xe25e_2d04_cd7a_b066), (251, 0x4a4b_eb1d_eb89_bea0)],
            ),
            (
                TrailShape::Smoke,
                [(192, 0x84ea_2c42_80f8_2509), (116, 0x4186_6db9_2766_7b71)],
            ),
            (
                TrailShape::Pixel,
                [(178, 0xbb7f_8300_44ff_c8b4), (76, 0xfc2c_54c8_6b57_19b1)],
            ),
            (
                TrailShape::Stardust,
                [(432, 0x93b0_02bd_3401_9abb), (261, 0x315d_a5f8_7c4a_e388)],
            ),
            (
                TrailShape::Runes,
                [(432, 0xa06a_4ce7_5c63_6d7f), (261, 0x7163_4275_1977_491e)],
            ),
        ];
        for (shape, expected) in expected {
            let look = Arc::new(Style {
                trail: super::super::super::style::Trail {
                    enabled: true,
                    shape,
                    look_colors: false,
                    colors: Gradient::of(&[
                        Argb(0xff22_88a4),
                        Argb(0xff50_002e),
                        Argb(0xffed_b335),
                    ]),
                    length: 0.31,
                    width: 0.74,
                    opacity: 0.77,
                    ..Default::default()
                },
                ..Default::default()
            });
            let mut trails = SwingTrails::default();
            for [time, bx, by, tx, ty] in samples {
                trails.sample("hand", [[bx, by, -0.13], [tx, ty, -0.26]], time, &look);
            }
            for (now, expected) in [7.311, 7.435].into_iter().zip(expected) {
                let mut count = 0;
                let mut digest = 0xcbf2_9ce4_8422_2325u64;
                trails.render(
                    "hand",
                    &mut |q: TrailQuad| {
                        count += 1;
                        let mut add = |bits| {
                            digest = (digest ^ u64::from(bits)).wrapping_mul(0x0100_0000_01b3)
                        };
                        for x in q.xyz.into_iter().flatten() {
                            add((x as f32).to_bits());
                        }
                        for uv in q.uv.into_iter().flatten() {
                            add(uv.to_bits());
                        }
                        for color in q.argb {
                            add(color.0);
                        }
                        add(u32::from(q.additive));
                        add(q.texture as u32);
                    },
                    now,
                );
                assert_eq!((count, digest), expected, "{shape:?} at {now}");
            }
        }
    }

    #[test]
    fn world_space_history_keeps_width_and_forgets_old_swings() {
        let look = Arc::new(Style {
            trail: super::super::super::style::Trail {
                enabled: true,
                tracer: false,
                ..Default::default()
            },
            ..Default::default()
        });
        let mut trails = SwingTrails::default();
        let blade = |x| {
            [
                [29_999_999.0, x, -30_000_000.0],
                [29_999_999.5, x, -30_000_000.0],
            ]
        };
        let sample = |trails: &mut SwingTrails, x, now| trails.sample("hand", blade(x), now, &look);
        sample(&mut trails, 0.0, 1.0);
        assert_eq!(trails.swing("hand"), 0.0);
        sample(&mut trails, 0.4, 1.05);
        assert_eq!(trails.swing("hand"), 1.0);
        let mut quads = Vec::<TrailQuad>::new();
        trails.render("hand", &mut |q| quads.push(q), 1.05);
        assert_eq!(quads.len(), 30); // ten capped pieces; one halo and two band passes
        let [inner, outer, ..] = quads[0].xyz;
        assert!((outer[0] - inner[0] - 0.315).abs() < 1e-8);

        // Returning close to the second-last tip replaces the latest sample.
        sample(&mut trails, 0.02, 1.06);
        assert_eq!(trails.swing("hand"), 0.0);
        assert_no_quads(&trails, 1.06);
        sample(&mut trails, 0.6, 1.09);
        assert_eq!(trails.swing("hand"), 1.0);
        sample(&mut trails, 0.8, 1.7); // reseed after a gap over half a second
        assert_no_quads(&trails, 1.7);
        sample(&mut trails, 1.1, 1.73);
        assert_eq!(trails.swing("hand"), 1.0);
        trails.forget(3.8);
        assert_eq!(trails.swing("hand"), 0.0);
        assert_no_quads(&trails, 1.73);
    }

    fn assert_no_quads(trails: &SwingTrails, now: f64) {
        trails.render(
            "hand",
            &mut |_: TrailQuad| panic!("unexpected trail quad"),
            now,
        );
    }
}
