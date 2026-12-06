//! Port of `punchy.client.animation.data.BoneTrack`: a bone's keyframes, in
//! insertion order and indexed by timestamp.

use super::keyframe::Keyframe;
use super::math::TimeKey;
use std::collections::BTreeMap;

/// One bone's animation track.
#[derive(Clone, Debug)]
pub struct BoneTrack {
    bone_name: String,
    keyframes: Vec<Keyframe>,
    time_index: BTreeMap<TimeKey, Keyframe>,
}

impl BoneTrack {
    pub fn new(bone_name: impl Into<String>) -> Self {
        Self {
            bone_name: bone_name.into(),
            keyframes: Vec::new(),
            time_index: BTreeMap::new(),
        }
    }

    pub fn add_keyframe(&mut self, keyframe: Keyframe) {
        self.time_index
            .insert(TimeKey(keyframe.time_stamp), keyframe.clone());
        self.keyframes.push(keyframe);
    }

    pub fn bone_name(&self) -> &str {
        &self.bone_name
    }

    pub fn keyframes(&self) -> &[Keyframe] {
        &self.keyframes
    }

    /// The timestamp index, as Java's `getTimeIndex`.
    pub fn time_index(&self) -> &BTreeMap<TimeKey, Keyframe> {
        &self.time_index
    }
}
