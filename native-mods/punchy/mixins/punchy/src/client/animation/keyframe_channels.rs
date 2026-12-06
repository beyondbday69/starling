//! Port of `punchy.client.animation.KeyframeChannels`: per-channel
//! (position / rotation / scale) sorted keyframe lists over a bone track's
//! time index, with binary-search neighbour lookups.
//!
//! The Java class caches the split by the identity of the track's `TreeMap`;
//! the Rust port builds the split when asked (the same values, no cache), and
//! `forget` is kept as the cache-clearing entry point later stages call.

use super::data::bone_track::BoneTrack;
use super::data::keyframe::Keyframe;
use super::data::math::TimeKey;
use std::collections::BTreeMap;

pub const POSITION: usize = 0;
pub const ROTATION: usize = 1;
pub const SCALE: usize = 2;

/// The three channels' `(time, keyframe)` lists, in time order.
pub struct KeyframeChannels {
    times: [Vec<f32>; 3],
    keys: [Vec<Keyframe>; 3],
}

fn has_position(key: &Keyframe) -> bool {
    key.position.is_some() || key.position_expression.is_some()
}

fn has_rotation(key: &Keyframe) -> bool {
    key.rotation_euler.is_some() || key.rotation_expression.is_some()
}

fn has_scale(key: &Keyframe) -> bool {
    key.scale.is_some() || key.scale_expression.is_some()
}

impl KeyframeChannels {
    pub fn new(index: &BTreeMap<TimeKey, Keyframe>) -> Self {
        let mut channels = Self {
            times: [Vec::new(), Vec::new(), Vec::new()],
            keys: [Vec::new(), Vec::new(), Vec::new()],
        };
        for (time, key) in index {
            if has_position(key) {
                channels.push(POSITION, time.0, key);
            }
            if has_rotation(key) {
                channels.push(ROTATION, time.0, key);
            }
            if has_scale(key) {
                channels.push(SCALE, time.0, key);
            }
        }
        channels
    }

    fn push(&mut self, channel: usize, time: f32, key: &Keyframe) {
        self.times[channel].push(time);
        self.keys[channel].push(key.clone());
    }

    /// The last keyframe of `channel` at or before `time`, if any.
    pub fn previous(&self, time: f32, channel: usize) -> Option<&Keyframe> {
        let times = &self.times[channel];
        let mut i: i64 = 0;
        let mut j: i64 = times.len() as i64 - 1;
        while i <= j {
            let k = (i + j) >> 1;
            if times[k as usize] <= time {
                i = k + 1;
            } else {
                j = k - 1;
            }
        }
        if j < 0 {
            None
        } else {
            Some(&self.keys[channel][j as usize])
        }
    }

    /// The first keyframe of `channel` at or after `time`, if any.
    pub fn next(&self, time: f32, channel: usize) -> Option<&Keyframe> {
        let times = &self.times[channel];
        let mut i: i64 = 0;
        let mut j: i64 = times.len() as i64 - 1;
        while i <= j {
            let k = (i + j) >> 1;
            if times[k as usize] >= time {
                j = k - 1;
            } else {
                i = k + 1;
            }
        }
        if i as usize >= times.len() {
            None
        } else {
            Some(&self.keys[channel][i as usize])
        }
    }
}

/// Java's static `previous` over a track's time index.
pub fn previous(track: &BoneTrack, time: f32, channel: usize) -> Option<Keyframe> {
    KeyframeChannels::new(track.time_index())
        .previous(time, channel)
        .cloned()
}

/// Java's static `next` over a track's time index.
pub fn next(track: &BoneTrack, time: f32, channel: usize) -> Option<Keyframe> {
    KeyframeChannels::new(track.time_index())
        .next(time, channel)
        .cloned()
}

/// Clears the channel cache. The Rust port keeps no cache, so this only
/// exists for parity with the Java call sites.
pub fn forget() {}
