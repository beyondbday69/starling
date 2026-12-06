//! Port of `punchy.client.animation.data.AnimationClip`: a named animation —
//! its bone tracks, its (timeline and sound) effects, and the copy/merge
//! operations the loaders and the API build on. The Java `p32$extras` field
//! is carried as an `Arc<ClipExtras>` (Stage 7), shared by copies exactly as
//! Java's field is shared by `copyOf`.

use super::bone_track::BoneTrack;
use super::math::TimeKey;
use crate::client::api::clip_extras::ClipExtras;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Bound;
use std::sync::Arc;

/// One animation clip.
#[derive(Clone, Debug)]
pub struct AnimationClip {
    name: String,
    length: f32,
    loop_: bool,
    tracks: HashMap<String, BoneTrack>,
    effects: HashSet<String>,
    hold_on_last_frame: bool,
    timeline_effects: BTreeMap<TimeKey, BTreeSet<String>>,
    sound_effects: BTreeMap<TimeKey, BTreeSet<String>>,
    length_defined: bool,
    loop_defined: bool,
    extras: Option<Arc<ClipExtras>>,
}

impl AnimationClip {
    pub fn new(name: impl Into<String>, length: f32, loop_: bool) -> Self {
        Self {
            name: name.into(),
            length,
            loop_,
            tracks: HashMap::new(),
            effects: HashSet::new(),
            hold_on_last_frame: false,
            timeline_effects: BTreeMap::new(),
            sound_effects: BTreeMap::new(),
            length_defined: false,
            loop_defined: false,
            extras: None,
        }
    }

    /// Java's `p32$extras`: the clip's parsed Stage 7 extras, if the
    /// loader read any.
    pub fn extras(&self) -> Option<&ClipExtras> {
        self.extras.as_deref()
    }

    /// The shared extras handle (copies share it, as Java's field).
    pub fn extras_arc(&self) -> Option<Arc<ClipExtras>> {
        self.extras.clone()
    }

    /// Store the clip's extras (the loaders call this at build time).
    pub fn set_extras(&mut self, extras: Option<Arc<ClipExtras>>) {
        self.extras = extras;
    }

    /// Store extras by value (convenience over [`Self::set_extras`]).
    pub fn set_extras_value(&mut self, extras: Option<ClipExtras>) {
        self.extras = extras.map(Arc::new);
    }

    pub fn add_track(&mut self, track: BoneTrack) {
        self.tracks.insert(track.bone_name().to_string(), track);
    }

    pub fn track(&self, bone_name: &str) -> Option<&BoneTrack> {
        self.tracks.get(bone_name)
    }

    pub fn tracks(&self) -> &HashMap<String, BoneTrack> {
        &self.tracks
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    pub fn is_loop(&self) -> bool {
        self.loop_
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_hold_on_last_frame(&mut self, hold_on_last_frame: bool) {
        self.hold_on_last_frame = hold_on_last_frame;
    }

    pub fn is_hold_on_last_frame(&self) -> bool {
        self.hold_on_last_frame
    }

    pub fn set_length_defined(&mut self, length_defined: bool) {
        self.length_defined = length_defined;
    }

    pub fn is_length_defined(&self) -> bool {
        self.length_defined
    }

    pub fn set_loop_defined(&mut self, loop_defined: bool) {
        self.loop_defined = loop_defined;
    }

    pub fn is_loop_defined(&self) -> bool {
        self.loop_defined
    }

    pub fn add_effect(&mut self, effect: &str) {
        if !effect.is_empty() {
            self.effects.insert(effect.to_string());
        }
    }

    pub fn has_effect(&self, effect: &str) -> bool {
        !effect.is_empty() && self.effects.contains(effect)
    }

    pub fn effects(&self) -> &HashSet<String> {
        &self.effects
    }

    pub fn add_timeline_effect(&mut self, time: f32, effect: &str) {
        if !effect.is_empty() {
            self.timeline_effects
                .entry(TimeKey(time))
                .or_default()
                .insert(effect.to_string());
        }
    }

    pub fn add_sound_effect(&mut self, time: f32, effect: &str) {
        if !effect.is_empty() {
            self.sound_effects
                .entry(TimeKey(time))
                .or_default()
                .insert(effect.to_string());
        }
    }

    /// Sound effects in `(start, end]`, with both bounds clamped at zero, as
    /// Java's `getSoundEffectsBetween`.
    pub fn sound_effects_between(&self, start: f32, end: f32) -> Vec<(f32, &BTreeSet<String>)> {
        if self.sound_effects.is_empty() {
            return Vec::new();
        }
        let start = start.max(0.0);
        let end = end.max(0.0);
        if end < start {
            return Vec::new();
        }
        self.sound_effects
            .range((
                Bound::Excluded(TimeKey(start)),
                Bound::Included(TimeKey(end)),
            ))
            .map(|(time, effects)| (time.0, effects))
            .collect()
    }

    pub fn sound_effects_at(&self, time: f32) -> Option<&BTreeSet<String>> {
        self.sound_effects.get(&TimeKey(time))
    }

    pub fn has_effect_any(&self, effect: &str) -> bool {
        if effect.is_empty() {
            return false;
        }
        if self.effects.contains(effect) {
            return true;
        }
        self.timeline_effects
            .values()
            .any(|effects| effects.contains(effect))
    }

    pub fn is_effect_active(&self, effect: &str, time: f32) -> bool {
        if effect.is_empty() {
            return false;
        }
        if self.effects.contains(effect) {
            return true;
        }
        self.timeline_effects
            .range(..=TimeKey(time))
            .any(|(_, effects)| effects.contains(effect))
    }

    pub fn active_effects(&self, time: f32) -> HashSet<String> {
        let mut set = self.effects.clone();
        for effects in self
            .timeline_effects
            .range(..=TimeKey(time))
            .map(|(_, e)| e)
        {
            set.extend(effects.iter().cloned());
        }
        set
    }

    pub fn timeline_effects_up_to(&self, time: f32) -> Vec<(f32, &BTreeSet<String>)> {
        self.timeline_effects
            .range(..=TimeKey(time))
            .map(|(time, effects)| (time.0, effects))
            .collect()
    }

    pub fn timeline_effects(&self) -> &BTreeMap<TimeKey, BTreeSet<String>> {
        &self.timeline_effects
    }

    pub fn has_effect_triggered_between(
        &self,
        effect: &str,
        start_exclusive: f32,
        end_inclusive: f32,
    ) -> bool {
        if effect.is_empty() || self.timeline_effects.is_empty() {
            return false;
        }
        if end_inclusive < start_exclusive {
            return self.has_effect_triggered_between(effect, start_exclusive, f32::MAX)
                || self.has_effect_triggered_between(effect, f32::NEG_INFINITY, end_inclusive);
        }
        self.timeline_effects
            .range((
                Bound::Excluded(TimeKey(start_exclusive)),
                Bound::Included(TimeKey(end_inclusive)),
            ))
            .any(|(_, effects)| effects.contains(effect))
    }

    /// The last time at or before `time` the effect triggers, or NaN.
    pub fn last_effect_time(&self, effect: &str, time: f32) -> f32 {
        if effect.is_empty() || self.timeline_effects.is_empty() {
            return f32::NAN;
        }
        let mut found = f32::NAN;
        for (at, effects) in self.timeline_effects.range(..=TimeKey(time)) {
            if effects.contains(effect) {
                found = at.0;
            }
        }
        found
    }

    pub fn sound_effects(&self) -> &BTreeMap<TimeKey, BTreeSet<String>> {
        &self.sound_effects
    }

    /// A deep copy, as Java's `copyOf` (the extras handle is shared,
    /// as Java's `p32$extras` field is).
    pub fn copy_of(source: &AnimationClip) -> AnimationClip {
        source.clone()
    }

    /// Java's `merge`: the overlay's tracks replace the base's per bone, the
    /// overlay's defined length/loop win, and both clips' effects combine.
    pub fn merge(
        base: Option<&AnimationClip>,
        overlay: Option<&AnimationClip>,
    ) -> Option<AnimationClip> {
        let (Some(base), Some(overlay)) = (base, overlay) else {
            return base.or(overlay).map(Self::copy_of);
        };
        let name = if !overlay.name().trim().is_empty() {
            overlay.name().to_string()
        } else {
            base.name().to_string()
        };
        let length = if overlay.is_length_defined() {
            overlay.length()
        } else {
            base.length()
        };
        let loop_ = if overlay.is_loop_defined() {
            overlay.is_loop()
        } else {
            base.is_loop()
        };
        let mut clip = AnimationClip::new(name, length, loop_);
        clip.set_length_defined(base.is_length_defined() || overlay.is_length_defined());
        clip.set_loop_defined(base.is_loop_defined() || overlay.is_loop_defined());
        clip.set_hold_on_last_frame(if overlay.is_loop_defined() {
            overlay.is_hold_on_last_frame()
        } else {
            base.is_hold_on_last_frame()
        });
        for track in base.tracks().values() {
            clip.add_track(track.clone());
        }
        for track in overlay.tracks().values() {
            clip.add_track(track.clone());
        }
        for effect in base.effects() {
            clip.add_effect(effect);
        }
        for effect in overlay.effects() {
            clip.add_effect(effect);
        }
        for (time, effects) in base.timeline_effects() {
            for effect in effects {
                clip.add_timeline_effect(time.0, effect);
            }
        }
        for (time, effects) in overlay.timeline_effects() {
            for effect in effects {
                clip.add_timeline_effect(time.0, effect);
            }
        }
        for (time, effects) in base.sound_effects() {
            for effect in effects {
                clip.add_sound_effect(time.0, effect);
            }
        }
        for (time, effects) in overlay.sound_effects() {
            for effect in effects {
                clip.add_sound_effect(time.0, effect);
            }
        }
        Some(clip)
    }
}
