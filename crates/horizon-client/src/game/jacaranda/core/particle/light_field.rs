use std::{collections::HashSet, sync::Arc};

use super::{super::color::Argb, distance_squared};

pub struct LightEmission {
    pub instance: Option<Arc<str>>,
    pub position: [f64; 3],
    pub color: Argb,
    pub level: i32,
    pub radius: f32,
    pub flicker: f32,
    pub time: f32,
    pub own_hand: bool,
}

#[derive(Clone, Debug)]
pub struct LightSource {
    pub position: [f64; 3],
    pub rgb: [f32; 3],
    pub radius: f32,
    pub strength: f32,
    pub level: i32,
    pub instance: Option<Arc<str>>,
    pub own_hand: bool,
}

/// Collects lights from item draws while readers see only the last completed frame.
#[derive(Default)]
pub struct LightField {
    building: Vec<LightSource>,
    done: Vec<LightSource>,
    seen: HashSet<Arc<str>>,
    nearest: Vec<(usize, f64)>,
}

impl LightField {
    pub fn next_frame(&mut self) {
        std::mem::swap(&mut self.done, &mut self.building);
        self.building.clear();
        self.seen.clear();
    }

    pub fn add(&mut self, emission: LightEmission) {
        if emission.level <= 0
            || !emission.radius.is_finite()
            || emission.radius <= 0.0
            || !emission.position.iter().all(|x| x.is_finite())
        {
            return;
        }
        if let Some(id) = &emission.instance
            && !self.seen.insert(Arc::clone(id))
        {
            return;
        }
        let mut waver = 1.0;
        if emission.flicker > 0.0 {
            let seed = emission.instance.as_deref().map_or(0, |id| {
                // Java String.hashCode is defined over UTF-16 code units.
                id.encode_utf16()
                    .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
            });
            let t = f64::from(emission.time);
            let seed = f64::from(seed);
            let noise = ((t * 13.1 + seed).sin() * 0.5
                + (t * 7.3 + seed * 0.7).sin() * 0.3
                + (t * 23.7).sin() * 0.2) as f32;
            waver -= emission.flicker * 0.35 * (0.5 + 0.5 * noise);
        }
        self.building.push(LightSource {
            position: emission.position,
            rgb: emission.color.rgb(),
            radius: emission.radius * (0.9 + 0.1 * waver),
            strength: emission.level as f32 / 15.0 * waver,
            level: emission.level,
            instance: emission.instance,
            own_hand: emission.own_hand,
        });
    }

    pub fn lights(&self) -> &[LightSource] {
        &self.done
    }

    pub fn nearest(
        &mut self,
        at: [f64; 3],
        max: usize,
    ) -> impl ExactSizeIterator<Item = &LightSource> + Clone {
        self.nearest.clear();
        if max > 0 {
            self.nearest.extend(
                self.done
                    .iter()
                    .enumerate()
                    .map(|(i, light)| (i, distance_squared(light.position, at))),
            );
            let order = |a: &(usize, f64), b: &(usize, f64)| {
                a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0))
            };
            if max < self.nearest.len() {
                self.nearest.select_nth_unstable_by(max, order);
                self.nearest.truncate(max);
            }
            self.nearest.sort_unstable_by(order);
        }
        let done = &self.done;
        self.nearest.iter().map(move |&(i, _)| &done[i])
    }

    pub fn level_at(&self, at: [f64; 3]) -> i32 {
        self.done
            .iter()
            .map(|light| {
                let d = distance_squared(light.position, at).sqrt();
                (f64::from(light.level) - d + 0.5).floor() as i32
            })
            .max()
            .unwrap_or(0)
            .clamp(0, 15)
    }
}
