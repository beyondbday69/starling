//! Port of `punchy.client.api.ClipData`: the read-only clip
//! catalogue entry the public API hands out (`PunchyApi.ClipInfo`)
//! — a clip's name, length, loop mode, bone names, effect tokens,
//! timeline and sound-effect maps, and the names of the pack
//! options (variants) it exists in.
//!
//! The accessors below are the `ClipInfo` vocabulary of the public
//! API (`crate::api::punchy_api`); [`ClipData::from_clip`] is the
//! construction Java's `McEngineBridge.clipData` performs from a
//! resolved clip plus its variant map.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::data::math::TimeKey;

/// One clip's catalogue data (Java's `ClipData`).
#[derive(Clone, Debug, PartialEq)]
pub struct ClipData {
    name: String,
    length: f32,
    loop_mode: String,
    bones: BTreeSet<String>,
    tokens: BTreeSet<String>,
    timeline: BTreeMap<TimeKey, BTreeSet<String>>,
    sounds: BTreeMap<TimeKey, BTreeSet<String>>,
    options: Vec<String>,
}

impl ClipData {
    /// Java's `ClipData` constructor. The sets/maps are copied, as
    /// Java wraps unmodifiable copies.
    pub fn new(
        name: impl Into<String>,
        length: f32,
        loop_mode: impl Into<String>,
        bones: BTreeSet<String>,
        tokens: BTreeSet<String>,
        timeline: BTreeMap<TimeKey, BTreeSet<String>>,
        sounds: BTreeMap<TimeKey, BTreeSet<String>>,
        options: Vec<String>,
    ) -> ClipData {
        ClipData {
            name: name.into(),
            length,
            loop_mode: loop_mode.into(),
            bones,
            tokens,
            timeline,
            sounds,
            options,
        }
    }

    /// The construction of Java's `McEngineBridge.clipData`: tokens
    /// are the clip's own effects plus every timeline effect; the
    /// loop text is `"loop"` / `"hold"` / `"once"`; `options` are
    /// the clip's variant (pack option) names in map order.
    pub fn from_clip(clip: &AnimationClip, options: Vec<String>) -> ClipData {
        let mut tokens: BTreeSet<String> = clip.effects().iter().cloned().collect();
        for effects in clip.timeline_effects().values() {
            tokens.extend(effects.iter().cloned());
        }
        let loop_mode = if clip.is_loop() {
            "loop"
        } else if clip.is_hold_on_last_frame() {
            "hold"
        } else {
            "once"
        };
        ClipData {
            name: clip.name().to_string(),
            length: clip.length(),
            loop_mode: loop_mode.to_string(),
            bones: clip.tracks().keys().cloned().collect(),
            tokens,
            timeline: clip.timeline_effects().clone(),
            sounds: clip.sound_effects().clone(),
            options,
        }
    }

    /// Java's `name()`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Java's `length()`.
    pub fn length(&self) -> f32 {
        self.length
    }

    /// Java's `loop()`: `"loop"`, `"hold"` or `"once"`.
    pub fn loop_mode(&self) -> &str {
        &self.loop_mode
    }

    /// Java's `bones()`: the clip's bone (track) names.
    pub fn bones(&self) -> &BTreeSet<String> {
        &self.bones
    }

    /// Java's `tokens()`: every effect token, clip-level and
    /// timeline.
    pub fn tokens(&self) -> &BTreeSet<String> {
        &self.tokens
    }

    /// Java's `tokens()` as the `HashSet` the Java set view
    /// resembles, for callers that probe membership only.
    pub fn token_set(&self) -> HashSet<String> {
        self.tokens.iter().cloned().collect()
    }

    /// Java's `timeline()`: timeline effects by time.
    pub fn timeline(&self) -> &BTreeMap<TimeKey, BTreeSet<String>> {
        &self.timeline
    }

    /// Java's `sounds()`: sound effects by time.
    pub fn sounds(&self) -> &BTreeMap<TimeKey, BTreeSet<String>> {
        &self.sounds
    }

    /// Java's `options()`: the pack option ids this clip exists in.
    pub fn options(&self) -> &[String] {
        &self.options
    }
}

impl std::fmt::Display for ClipData {
    /// Java's `toString`: `ClipInfo[<name>, <length>s, <loop>]`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ClipInfo[{}, {}s, {}]",
            self.name, self.length, self.loop_mode
        )
    }
}
