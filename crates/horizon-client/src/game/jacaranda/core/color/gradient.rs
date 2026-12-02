use std::{
    hash::{Hash, Hasher},
    sync::{Arc, OnceLock},
};

use serde::{Deserialize, Deserializer, Serialize};

use super::super::format::choices;
use super::{Argb, oklab, round};

const STEPS: usize = 256;

choices! {
    Blend, Oklab, "blend";
    Oklab => ("OKLAB", "oklab"),
    Rgb => ("RGB", "rgb"),
    Hsv => ("HSV", "hsv"),
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Stop {
    pub at: f32,
    pub color: Argb,
}

impl Stop {
    pub fn new(at: f32, color: Argb) -> Self {
        Self { at, color }
    }
}

impl PartialEq for Stop {
    fn eq(&self, other: &Self) -> bool {
        self.color == other.color
            && (self.at.to_bits() == other.at.to_bits() || (self.at.is_nan() && other.at.is_nan()))
    }
}

impl Eq for Stop {}

impl Hash for Stop {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.color.hash(state);
        let bits = if self.at.is_nan() {
            f32::NAN.to_bits()
        } else {
            self.at.to_bits()
        };
        bits.hash(state);
    }
}

#[derive(Debug)]
struct Ramp {
    plain: [Argb; STEPS + 1],
    looped: [Argb; STEPS + 1],
}

/// Particles and cached looks share the stops and computed ramps. Editing a
/// cloned gradient detaches it, so already spawned particles keep their colors.
#[derive(Clone, Debug, Default)]
pub struct Gradient(Arc<GradientData>);

#[derive(Debug, Default, Serialize)]
struct GradientData {
    stops: Vec<Stop>,
    blend: Blend,
    #[serde(skip)]
    ramp: OnceLock<Box<Ramp>>,
}

impl Clone for GradientData {
    fn clone(&self) -> Self {
        Self {
            stops: self.stops.clone(),
            blend: self.blend,
            ramp: OnceLock::new(),
        }
    }
}

impl Serialize for Gradient {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl PartialEq for Gradient {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || (self.blend() == other.blend() && self.stops() == other.stops())
    }
}

impl Eq for Gradient {}

impl Hash for Gradient {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.blend().hash(state);
        self.stops().hash(state);
    }
}

impl<'de> Deserialize<'de> for Gradient {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        Self::read_with_fallback(de, None)
    }
}

impl Gradient {
    pub fn new(stops: Vec<Stop>, blend: Blend) -> Self {
        Self(Arc::new(GradientData {
            stops,
            blend,
            ramp: OnceLock::new(),
        }))
    }

    pub fn solid(color: Argb) -> Self {
        Self::new(vec![Stop::new(0.0, color)], Blend::Oklab)
    }

    pub fn of(colors: &[Argb]) -> Self {
        let divisor = colors.len().saturating_sub(1).max(1) as f32;
        let stops = colors
            .iter()
            .enumerate()
            .map(|(i, &color)| Stop::new(i as f32 / divisor, color))
            .collect();
        Self::new(stops, Blend::Oklab)
    }

    pub fn stops(&self) -> &[Stop] {
        &self.0.stops
    }

    /// The editor can change, reorder or add stops; normalize after editing.
    pub fn stops_mut(&mut self) -> &mut Vec<Stop> {
        &mut self.edit().stops
    }

    pub fn blend(&self) -> Blend {
        self.0.blend
    }

    pub fn set_blend(&mut self, blend: Blend) {
        if self.blend() != blend {
            self.edit().blend = blend;
        }
    }

    fn edit(&mut self) -> &mut GradientData {
        let data = Arc::make_mut(&mut self.0);
        data.ramp.take();
        data
    }

    pub fn is_solid(&self) -> bool {
        self.stops().len() <= 1
    }

    pub fn first(&self) -> Argb {
        self.stops().first().map_or(Argb::WHITE, |s| s.color)
    }

    pub fn last(&self) -> Argb {
        self.stops().last().map_or(Argb::WHITE, |s| s.color)
    }

    pub fn normalize(&mut self) {
        let stops = self.stops_mut();
        for stop in &mut *stops {
            stop.at = if stop.at.is_nan() {
                0.0
            } else {
                stop.at.clamp(0.0, 1.0)
            };
        }
        stops.sort_by(|a, b| a.at.total_cmp(&b.at));
        if stops.is_empty() {
            stops.push(Stop::new(0.0, Argb::WHITE));
        }
    }

    pub fn sample(&self, t: f32) -> Argb {
        let t = if t.is_nan() { 0.0 } else { t };
        match self.stops() {
            [] => Argb::WHITE,
            [only] => only.color,
            [first, ..] if t <= first.at => first.color,
            [.., last] if t >= last.at => last.color,
            _ => self.ramp().plain[ramp_index(t)],
        }
    }

    pub fn sample_looped(&self, t: f32) -> Argb {
        if self.is_solid() {
            return self.first();
        }
        let t = if t.is_finite() { t - t.floor() } else { 0.0 };
        self.ramp().looped[ramp_index(t)]
    }

    fn ramp(&self) -> &Ramp {
        self.0.ramp.get_or_init(|| {
            Box::new(Ramp {
                plain: std::array::from_fn(|i| self.exact(i as f32 / STEPS as f32)),
                looped: std::array::from_fn(|i| self.exact_looped(i as f32 / STEPS as f32)),
            })
        })
    }

    fn exact(&self, t: f32) -> Argb {
        if t <= self.stops()[0].at {
            return self.first();
        }
        for pair in self.stops().windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if t <= b.at {
                let span = b.at - a.at;
                let f = if span <= 1e-6 { 1.0 } else { (t - a.at) / span };
                return self.mix(a.color, b.color, f);
            }
        }
        self.last()
    }

    fn exact_looped(&self, t: f32) -> Argb {
        let stops = self.stops();
        let first = stops[0];
        let last = stops[stops.len() - 1];
        if t >= first.at && t <= last.at {
            return self.exact(t);
        }
        let span = first.at + 1.0 - last.at;
        let pos = if t < first.at { t + 1.0 } else { t };
        self.mix(
            last.color,
            first.color,
            if span <= 1e-6 {
                0.0
            } else {
                (pos - last.at) / span
            },
        )
    }

    pub fn mix(&self, a: Argb, b: Argb, t: f32) -> Argb {
        match self.blend() {
            Blend::Oklab => oklab::lerp(a, b, t),
            Blend::Rgb => a.lerp(b, t),
            Blend::Hsv => {
                let [h0, s0, v0] = a.to_hsv();
                let [h1, s1, v1] = b.to_hsv();
                let mut dh = h1 - h0;
                if dh > 0.5 {
                    dh -= 1.0;
                } else if dh < -0.5 {
                    dh += 1.0;
                }
                let alpha = f32::from(a.a());
                Argb::from_hsv(
                    h0 + dh * t,
                    s0 + (s1 - s0) * t,
                    v0 + (v1 - v0) * t,
                    round(alpha + (f32::from(b.a()) - alpha) * t),
                )
            }
        }
    }

    pub fn map(&self, mut map: impl FnMut(Argb) -> Argb) -> Self {
        Self::new(
            self.stops()
                .iter()
                .map(|s| Stop::new(s.at, map(s.color)))
                .collect(),
            self.blend(),
        )
    }

    pub(crate) fn read_with_fallback<'de, D: Deserializer<'de>>(
        de: D,
        fallback: Option<Argb>,
    ) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            #[serde(default = "empty_stops")]
            stops: Option<Vec<Stop>>,
            #[serde(default)]
            blend: Blend,
        }
        fn empty_stops() -> Option<Vec<Stop>> {
            Some(Vec::new())
        }
        Ok(match Option::<Wire>::deserialize(de)? {
            Some(Wire {
                stops: Some(stops),
                blend,
            }) => Self::new(stops, blend),
            _ => fallback.map_or_else(Self::default, Self::solid),
        })
    }
}

fn ramp_index(t: f32) -> usize {
    ((t * STEPS as f32 + 0.5) as usize).min(STEPS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_samples_wrapped_gap_and_rebuilds_after_an_edit() {
        let mut gradient = Gradient::new(
            vec![Stop::new(0.75, Argb::BLACK), Stop::new(0.25, Argb::WHITE)],
            Blend::Rgb,
        );
        gradient.normalize();
        assert_eq!(gradient.sample(0.0), Argb::WHITE);
        assert_eq!(gradient.sample(0.9), Argb::BLACK);
        assert_eq!(gradient.sample_looped(0.0), Argb(0xff80_8080));
        assert_eq!(gradient.sample_looped(-0.125), Argb(0xff40_4040));
        gradient.stops_mut()[1].color = Argb::WHITE;
        assert_eq!(gradient.sample_looped(0.0), Argb::WHITE);
    }

    #[test]
    fn hue_gradient_uses_the_shorter_arc() {
        let mut gradient = Gradient::of(&[Argb(0xffff_0080), Argb(0xffff_8000)]);
        gradient.set_blend(Blend::Hsv);
        assert_eq!(gradient.sample(0.5), Argb(0xffff_0000));
        gradient.set_blend(Blend::Rgb);
        assert_eq!(gradient.sample(0.5), Argb(0xffff_4040));
    }
}
