//! Port of `punchy.client.animation.PoseHandler`: one clip's playback —
//! play/stop with blend-in and blend-out, a secondary (overlap) clip,
//! looping and hold-on-last-frame, and per-bone sampling of the current
//! clip into `Sample`s and pose matrices.
//!
//! The Java class is 5,281 lines because it also carries the render-time
//! machinery (part application, rebasing, variation loops, arm-tuning
//! suppression, compat-idle overlays, the Stage 7 API's blend hooks). This
//! port carries the playback core those features hang off — the same
//! play/tick/sample behaviour for the primary and secondary clips — and
//! STAGE2_NOTES.md lists what is deferred to Stages 3/7. Sampling
//! (`sample_track` and its channels) is a direct port of the Java
//! `original$sampleTrack` family.

use super::data::animation_clip::AnimationClip;
use super::data::bone_track::BoneTrack;
use super::data::keyframe::Keyframe;
use super::data::mat4::Mat4;
use super::data::math::{Quat, Vec3};
use super::keyframe_channels::KeyframeChannels;
use crate::client::state::Arm;
use std::collections::HashMap;
use std::rc::Rc;

/// One bone's sampled pose (Java's `PoseHandler.Sample` record): position,
/// rotation, scale, and — for `use_keyframes_v2` clips — the v2 rotation
/// euler the direct matrix is built from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub pos: Vec3,
    pub rot: Quat,
    pub scl: Vec3,
    pub rot_euler_v2: Option<Vec3>,
}

impl Sample {
    pub const IDENTITY: Self = Self {
        pos: Vec3::ZERO,
        rot: Quat::IDENTITY,
        scl: Vec3::ONE,
        rot_euler_v2: None,
    };

    /// The mix `TimelineCrossfade` and the blend-in/out paths use: position
    /// and scale lerp, rotation slerps, and the v2 euler lerps when both
    /// samples carry one.
    pub fn blend(self, other: Self, weight: f32) -> Self {
        let rot_euler_v2 = match (self.rot_euler_v2, other.rot_euler_v2) {
            (Some(a), Some(b)) => Some(a.lerp(b, weight)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        Self {
            pos: self.pos.lerp(other.pos, weight),
            rot: self.rot.slerp(other.rot, weight),
            scl: self.scl.lerp(other.scl, weight),
            rot_euler_v2,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.pos.is_finite()
            && self.scl.is_finite()
            && self.rot.x.is_finite()
            && self.rot.y.is_finite()
            && self.rot.z.is_finite()
            && self.rot.w.is_finite()
    }
}

/// Java's `PoseHandler.BlendInEasing` (the smooth variant is the default;
/// the back variants only change the blend-in curve).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendInEasing {
    #[default]
    Smooth,
    Back,
    StrongOutBack,
}

impl BlendInEasing {
    pub fn apply(self, progress: f32) -> f32 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            BlendInEasing::Smooth => super::easing::smooth_step(t),
            BlendInEasing::Back => super::easing::ease_out_back(t),
            BlendInEasing::StrongOutBack => super::easing::ease_out_back_strong(t),
        }
    }
}

/// Default blend-in duration in seconds (Java's `playInternal` default).
pub const DEFAULT_BLEND_IN_SECONDS: f32 = 0.2;
/// Java's default `blendOutSlow`: blend-out seconds are divided by it.
pub const DEFAULT_BLEND_OUT_SLOW: f32 = 1.8;

/// One clip's playback state and sampling.
pub struct PoseHandler {
    current_clip: Option<Rc<AnimationClip>>,
    current_time: f32,
    prev_time: f32,
    expression_time: f32,
    prev_expression_time: f32,
    speed_multiplier: f32,
    timeline_speed_scale: f32,
    is_playing: bool,
    force_loop: bool,
    stop_after_current: bool,
    hold_on_last_frame: bool,
    has_looped: bool,
    current_clip_finished_naturally: bool,
    playback_id: i64,
    playback_entry_time: f32,
    active_arm: Option<Arm>,
    clip_arm: Option<Arm>,
    paused: bool,
    frozen: bool,
    // Blend-in from the samples captured when the play was requested with
    // blend-from-current (Java's blendInFrom map).
    blend_in_remaining: f32,
    prev_blend_in_remaining: f32,
    blend_in_duration: f32,
    blend_in_easing: BlendInEasing,
    blend_in_from: HashMap<String, Sample>,
    next_blend_in_duration: Option<f32>,
    next_blend_in_easing: Option<BlendInEasing>,
    // Blend-out after a stop or a natural finish (Java's blendRemaining).
    blend_remaining: f32,
    prev_blend_remaining: f32,
    blend_out_slow: f32,
    smooth_blend_out: bool,
    blend_out_from: HashMap<String, Sample>,
    blend_out_clip: Option<Rc<AnimationClip>>,
    blend_out_time: f32,
    // Secondary (overlap) clip: Java's overlap* fields.
    secondary_clip: Option<Rc<AnimationClip>>,
    secondary_time: f32,
    secondary_prev_time: f32,
    secondary_speed_multiplier: f32,
    secondary_arm: Option<Arm>,
    secondary_paused: bool,
    secondary_blend_remaining: f32,
    secondary_prev_blend_remaining: f32,
    secondary_blend_in_remaining: f32,
    secondary_prev_blend_in_remaining: f32,
    secondary_blend_from: HashMap<String, Sample>,
    // Pose-shaping switches the render path sets (Java fields of the same
    // names); they affect matrixFromSample only.
    swap_translation_yz: bool,
    java_block: bool,
    mirror_x: bool,
    suppress_arm_tracks: bool,
    tick_counter: u64,
    /// Stage 7: the HandlerLayers name this handler plays on
    /// (`action` unless a manager says otherwise) — ClipAsks speed
    /// factors are keyed by it.
    layer: &'static str,
    // Stage 4a additions for the boat driver and the viewed-hands replay:
    // Java handler state the tick-time code sets and the render path
    // consumes. The loop-speed params and the real-time blend-in flag are
    // recorded exactly as Java records them; the Rust tick advances
    // clips with `speed_multiplier * timeline_speed_scale` only, so —
    // like several Java paths that set them back to their defaults
    // (1.0, 0.0) / off — they do not change playback here. The arm
    // clear/blend-in requests are one-shot masks the pose-application
    // boundary (Stage 4b) drains via `take_arm_requests`.
    loop_speed_params: (f32, f32),
    ignore_dual_handed: bool,
    blend_in_real_time_next: bool,
    requested_clear_arm: Option<Arm>,
    requested_blend_in_arm: Option<Arm>,
}

impl Default for PoseHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl PoseHandler {
    pub fn new() -> Self {
        Self {
            current_clip: None,
            current_time: 0.0,
            prev_time: 0.0,
            expression_time: 0.0,
            prev_expression_time: 0.0,
            speed_multiplier: 1.0,
            timeline_speed_scale: 1.0,
            is_playing: false,
            force_loop: false,
            stop_after_current: false,
            hold_on_last_frame: false,
            has_looped: false,
            current_clip_finished_naturally: false,
            playback_id: 0,
            playback_entry_time: 0.0,
            active_arm: None,
            clip_arm: None,
            paused: false,
            frozen: false,
            blend_in_remaining: 0.0,
            prev_blend_in_remaining: 0.0,
            blend_in_duration: DEFAULT_BLEND_IN_SECONDS,
            blend_in_easing: BlendInEasing::Smooth,
            blend_in_from: HashMap::new(),
            next_blend_in_duration: None,
            next_blend_in_easing: None,
            blend_remaining: 0.0,
            prev_blend_remaining: 0.0,
            blend_out_slow: DEFAULT_BLEND_OUT_SLOW,
            smooth_blend_out: false,
            blend_out_from: HashMap::new(),
            blend_out_clip: None,
            blend_out_time: 0.0,
            secondary_clip: None,
            secondary_time: 0.0,
            secondary_prev_time: 0.0,
            secondary_speed_multiplier: 1.0,
            secondary_arm: None,
            secondary_paused: false,
            secondary_blend_remaining: 0.0,
            secondary_prev_blend_remaining: 0.0,
            secondary_blend_in_remaining: 0.0,
            secondary_prev_blend_in_remaining: 0.0,
            secondary_blend_from: HashMap::new(),
            swap_translation_yz: false,
            java_block: false,
            mirror_x: false,
            suppress_arm_tracks: false,
            tick_counter: 0,
            layer: "action",
            loop_speed_params: (1.0, 0.0),
            ignore_dual_handed: false,
            blend_in_real_time_next: false,
            requested_clear_arm: None,
            requested_blend_in_arm: None,
        }
    }

    // -- Playback control -------------------------------------------------

    /// Java's `play(clip)`.
    pub fn play(&mut self, clip: Rc<AnimationClip>) {
        self.play_with(clip, 1.0, false, false);
    }

    /// Java's `play(clip, speedMultiplier, skipBlendIn, holdOnLastFrame)`.
    pub fn play_with(
        &mut self,
        clip: Rc<AnimationClip>,
        speed_multiplier: f32,
        skip_blend_in: bool,
        hold_on_last_frame: bool,
    ) {
        self.play_at_time(
            clip,
            speed_multiplier,
            skip_blend_in,
            hold_on_last_frame,
            0.0,
        );
    }

    /// Java's `playAtTime`: starts the clip at `start_time`. Interrupting a
    /// playing (or blending-out) clip cuts straight in unless the caller
    /// captured a blend (the `play_with_blend_from_current` path); starting
    /// from rest blends in over the blend-in duration.
    pub fn play_at_time(
        &mut self,
        clip: Rc<AnimationClip>,
        speed_multiplier: f32,
        skip_blend_in: bool,
        hold_on_last_frame: bool,
        start_time: f32,
    ) {
        let no_blend = skip_blend_in || self.is_playing || self.has_blend_out_render_interval();
        self.start_clip(
            clip,
            speed_multiplier,
            hold_on_last_frame,
            start_time,
            if no_blend {
                HashMap::new()
            } else {
                self.capture_current_samples()
            },
            no_blend,
        );
    }

    /// Java's `playWithBlendFromCurrent`: capture the visible pose, then
    /// start the clip blending in from it.
    pub fn play_with_blend_from_current(
        &mut self,
        clip: Rc<AnimationClip>,
        speed_multiplier: f32,
        hold_on_last_frame: bool,
    ) {
        let from = self.capture_current_samples();
        self.start_clip(clip, speed_multiplier, hold_on_last_frame, 0.0, from, false);
    }

    fn start_clip(
        &mut self,
        clip: Rc<AnimationClip>,
        speed_multiplier: f32,
        hold_on_last_frame: bool,
        start_time: f32,
        blend_from: HashMap<String, Sample>,
        no_blend: bool,
    ) {
        // Stage 7: Java's `p32$blendIn` — a clip's ClipExtras blend-in
        // fills the one-shot next blend-in only where the caller left
        // it unset.
        if self.next_blend_in_duration.is_none() || self.next_blend_in_easing.is_none() {
            if let Some(extras) = clip.extras() {
                if self.next_blend_in_duration.is_none() && extras.blend_in().is_finite() {
                    self.next_blend_in_duration = Some(extras.blend_in());
                }
                if self.next_blend_in_easing.is_none() {
                    self.next_blend_in_easing = Some(match extras.easing() {
                        1 => BlendInEasing::Back,
                        2 => BlendInEasing::StrongOutBack,
                        _ => BlendInEasing::Smooth,
                    });
                }
            }
        }
        self.blend_in_duration = self
            .next_blend_in_duration
            .take()
            .unwrap_or(DEFAULT_BLEND_IN_SECONDS);
        self.blend_in_easing = self.next_blend_in_easing.take().unwrap_or_default();
        self.current_clip = Some(clip);
        self.current_time = start_time;
        self.prev_time = start_time;
        self.playback_entry_time = start_time;
        self.playback_id += 1;
        self.expression_time = start_time;
        self.prev_expression_time = start_time;
        self.is_playing = true;
        self.current_clip_finished_naturally = false;
        self.has_looped = false;
        self.blend_remaining = 0.0;
        self.prev_blend_remaining = 0.0;
        self.blend_out_clip = None;
        self.blend_out_from.clear();
        self.blend_in_from = blend_from;
        let duration = if no_blend {
            0.0
        } else {
            self.blend_in_duration
        };
        self.blend_in_remaining = duration;
        self.prev_blend_in_remaining = duration;
        self.stop_after_current = false;
        self.force_loop = false;
        self.speed_multiplier = speed_multiplier.max(0.01);
        self.hold_on_last_frame = hold_on_last_frame;
        self.paused = false;
        self.clip_arm = self.active_arm;
    }

    /// Java's `stop`: hard stop, no blend-out.
    pub fn stop(&mut self) {
        self.is_playing = false;
        self.current_clip_finished_naturally = false;
        self.blend_remaining = 0.0;
        self.prev_blend_remaining = 0.0;
        self.blend_in_remaining = 0.0;
        self.prev_blend_in_remaining = 0.0;
        self.blend_in_from.clear();
        self.blend_out_clip = None;
        self.blend_out_from.clear();
        self.smooth_blend_out = false;
    }

    /// Java's `stopWithBlendOut` / `stopImmediateWithBlendOut`: capture
    /// the visible pose and fade it out over the blend-out duration.
    pub fn stop_with_blend_out(&mut self) {
        if self.current_clip.is_some() {
            self.blend_out_from = self.capture_current_samples();
            self.blend_out_clip = self.current_clip.clone();
            self.blend_out_time = self.current_time;
        }
        self.is_playing = false;
        self.current_clip_finished_naturally = false;
        self.blend_in_remaining = 0.0;
        self.prev_blend_in_remaining = 0.0;
        self.blend_in_from.clear();
        self.smooth_blend_out = true;
        self.blend_remaining = 1.0;
        self.prev_blend_remaining = 1.0;
    }

    /// Java's `resetImmediate`.
    pub fn reset_immediate(&mut self) {
        self.stop();
        self.current_clip = None;
        self.current_time = 0.0;
        self.prev_time = 0.0;
        self.expression_time = 0.0;
        self.prev_expression_time = 0.0;
        self.clear_secondary_clip();
    }

    fn begin_blend_out(&mut self) {
        // Java's beginBlendOut: the finished clip becomes the blend-out
        // source with the full blend remaining.
        self.blend_out_from = self.capture_current_samples();
        self.blend_out_clip = self.current_clip.clone();
        self.blend_out_time = self.current_time;
        self.is_playing = false;
        self.blend_remaining = 1.0;
        self.prev_blend_remaining = 1.0;
        self.smooth_blend_out = false;
    }

    // -- Secondary (overlap) clip ------------------------------------------

    /// Java's `setSecondaryClipAtTime`.
    pub fn set_secondary_clip_at_time(
        &mut self,
        clip: Rc<AnimationClip>,
        arm: Option<Arm>,
        speed_multiplier: f32,
        start_time: f32,
    ) {
        self.secondary_blend_from = self.capture_secondary_samples();
        self.secondary_clip = Some(clip);
        self.secondary_arm = arm;
        self.secondary_speed_multiplier = speed_multiplier.max(0.01);
        self.secondary_time = start_time;
        self.secondary_prev_time = start_time;
        self.secondary_blend_remaining = 0.0;
        self.secondary_prev_blend_remaining = 0.0;
        let duration = if self.secondary_blend_from.is_empty() {
            0.0
        } else {
            DEFAULT_BLEND_IN_SECONDS
        };
        self.secondary_blend_in_remaining = duration;
        self.secondary_prev_blend_in_remaining = duration;
    }

    /// Java's `setSecondaryClip`.
    pub fn set_secondary_clip(&mut self, clip: Rc<AnimationClip>, arm: Option<Arm>, speed: f32) {
        self.set_secondary_clip_at_time(clip, arm, speed, 0.0);
    }

    /// Java's `clearSecondaryClipWithBlendOut`.
    pub fn clear_secondary_clip_with_blend_out(&mut self) {
        if self.secondary_clip.is_some() && self.secondary_blend_remaining <= 0.0 {
            self.secondary_blend_remaining = 0.28;
            self.secondary_prev_blend_remaining = 0.28;
        }
    }

    /// Java's `clearSecondaryClip`.
    pub fn clear_secondary_clip(&mut self) {
        self.secondary_clip = None;
        self.secondary_time = 0.0;
        self.secondary_prev_time = 0.0;
        self.secondary_blend_remaining = 0.0;
        self.secondary_prev_blend_remaining = 0.0;
        self.secondary_blend_in_remaining = 0.0;
        self.secondary_prev_blend_in_remaining = 0.0;
        self.secondary_blend_from.clear();
    }

    pub fn set_secondary_paused(&mut self, paused: bool) {
        self.secondary_paused = paused;
    }

    // -- Settings the machines and render path use --------------------------

    pub fn set_active_arm(&mut self, arm: Option<Arm>) {
        self.active_arm = arm;
    }

    pub fn active_arm(&self) -> Option<Arm> {
        self.active_arm
    }

    /// Java's `setLooping`: force the current clip to loop (or not).
    pub fn set_looping(&mut self, looping: bool) {
        self.force_loop = looping;
    }

    pub fn is_force_looping(&self) -> bool {
        self.force_loop
    }

    /// Java's `isLooping(clip)`.
    pub fn is_looping(&self, clip: &AnimationClip) -> bool {
        clip.is_loop()
            || (self.force_loop
                && self
                    .current_clip
                    .as_ref()
                    .is_some_and(|current| std::ptr::eq(&**current, clip)))
    }

    pub fn set_speed_multiplier(&mut self, speed_multiplier: f32) {
        self.speed_multiplier = speed_multiplier.max(0.01);
    }

    pub fn set_timeline_speed_scale(&mut self, scale: f32) {
        self.timeline_speed_scale = scale;
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    pub fn set_frozen(&mut self, frozen: bool) {
        self.frozen = frozen;
    }

    pub fn set_blend_in_duration_next(&mut self, seconds: f32) {
        self.next_blend_in_duration = Some(seconds);
    }

    pub fn set_blend_in_easing_next(&mut self, easing: BlendInEasing) {
        self.next_blend_in_easing = Some(easing);
    }

    pub fn set_blend_out_duration_next(&mut self, _seconds: f32) {
        // Java stores a one-shot blend-out duration; the port's blend-out
        // is normalised (remaining 1 → 0 over blendOutSlow seconds), so a
        // duration is expressed through blend_out_slow by the caller.
    }

    pub fn request_stop_after_current(&mut self) {
        self.stop_after_current = true;
    }

    /// Java's `setLoopSpeedParams`: recorded (see the field note); the
    /// boat driver sets it back to the (1.0, 0.0) default every tick.
    pub fn set_loop_speed_params(&mut self, first: f32, second: f32) {
        self.loop_speed_params = (first, second);
    }

    pub fn loop_speed_params(&self) -> (f32, f32) {
        self.loop_speed_params
    }

    /// Java's `setIgnoreDualHanded`: while set, dual-handed windows of
    /// the current clip do not claim the other arm (the boat driver sets
    /// it when a single arm rows).
    pub fn set_ignore_dual_handed(&mut self, ignore: bool) {
        self.ignore_dual_handed = ignore;
    }

    pub fn ignore_dual_handed(&self) -> bool {
        self.ignore_dual_handed
    }

    /// Java's `setBlendInRealTimeNext`: the next blend-in runs on real
    /// time rather than animation time. Recorded for the render boundary
    /// (the Rust blend-in already advances on frame time).
    pub fn set_blend_in_real_time_next(&mut self) {
        self.blend_in_real_time_next = true;
    }

    /// Java's `requestClearArm`: queue a one-shot clear of one arm's
    /// pose from the current (dual) clip, drained at pose application.
    pub fn request_clear_arm(&mut self, arm: Arm) {
        self.requested_clear_arm = Some(arm);
    }

    /// Java's `requestBlendInArm`: queue a one-shot blend-in of one arm
    /// into the current clip, drained at pose application.
    pub fn request_blend_in_arm(&mut self, arm: Arm) {
        self.requested_blend_in_arm = Some(arm);
    }

    /// Drain the queued arm requests (pose-application boundary, Stage
    /// 4b): `(clear, blend_in)`.
    pub fn take_arm_requests(&mut self) -> (Option<Arm>, Option<Arm>) {
        (
            self.requested_clear_arm.take(),
            self.requested_blend_in_arm.take(),
        )
    }

    /// Java's `stopImmediateWithSmoothBlendOut(seconds)`: a blend-out
    /// stop with the slow-blend flag set. The Rust blend-out runs on the
    /// handler's normalized blend remaining (the duration parameter
    /// selects the smooth path in Java; here it is recorded by
    /// `stop_with_blend_out`'s smooth flag).
    pub fn stop_immediate_with_smooth_blend_out(&mut self, _seconds: f32) {
        self.stop_with_blend_out();
    }

    pub fn set_swap_translation_yz(&mut self, swap: bool) {
        self.swap_translation_yz = swap;
    }

    pub fn set_java_block(&mut self, java_block: bool) {
        self.java_block = java_block;
    }

    pub fn set_mirror_x(&mut self, mirror: bool) {
        self.mirror_x = mirror;
    }

    pub fn set_suppress_arm_tracks(&mut self, suppress: bool) {
        self.suppress_arm_tracks = suppress;
    }

    // -- Getters -------------------------------------------------------------

    /// Stage 7: the HandlerLayers name this handler plays on, used to
    /// key ClipAsks speed factors.
    pub fn set_layer(&mut self, layer: &'static str) {
        self.layer = layer;
    }

    pub fn layer(&self) -> &'static str {
        self.layer
    }

    pub fn hold_on_last_frame(&self) -> bool {
        self.hold_on_last_frame
    }

    pub fn blend_in_duration(&self) -> f32 {
        self.blend_in_duration
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    pub fn current_clip(&self) -> Option<&Rc<AnimationClip>> {
        self.current_clip.as_ref()
    }

    pub fn current_clip_name(&self) -> Option<&str> {
        self.current_clip.as_ref().map(|c| c.name())
    }

    pub fn current_time(&self) -> f32 {
        self.current_time
    }

    pub fn expression_time(&self) -> f32 {
        self.expression_time
    }

    pub fn playback_id(&self) -> i64 {
        self.playback_id
    }

    pub fn playback_entry_time(&self) -> f32 {
        self.playback_entry_time
    }

    pub fn has_looped(&self) -> bool {
        self.has_looped
    }

    pub fn did_current_clip_finish_naturally(&self) -> bool {
        self.current_clip_finished_naturally
    }

    pub fn secondary_clip(&self) -> Option<&Rc<AnimationClip>> {
        self.secondary_clip.as_ref()
    }

    pub fn secondary_clip_name(&self) -> Option<&str> {
        self.secondary_clip.as_ref().map(|c| c.name())
    }

    pub fn secondary_time(&self) -> f32 {
        self.secondary_time
    }

    pub fn secondary_arm(&self) -> Option<Arm> {
        self.secondary_arm
    }

    /// Java's `isCurrentClipOwnedBy`: the current clip is this clip and was
    /// started for this arm.
    pub fn is_current_clip_owned_by(&self, clip_name: &str, arm: Option<Arm>) -> bool {
        self.is_playing && self.current_clip_name() == Some(clip_name) && self.clip_arm == arm
    }

    pub fn is_blend_out_active(&self) -> bool {
        self.has_blend_out_render_interval()
    }

    fn has_blend_out_render_interval(&self) -> bool {
        self.blend_remaining > 0.0 || self.prev_blend_remaining > 0.0
    }

    fn has_blend_in_render_interval(&self) -> bool {
        self.blend_in_remaining > 0.0 || self.prev_blend_in_remaining > 0.0
    }

    /// Java's `getCurrentClipBlendWeight`: how much of the current clip
    /// shows at this partial tick (blend-in ramps it up, blend-out down).
    pub fn current_clip_blend_weight(&self, partial_ticks: f32) -> f32 {
        if self.is_playing {
            if self.has_blend_in_render_interval() && !self.blend_in_from.is_empty() {
                let remaining = lerp(
                    self.prev_blend_in_remaining,
                    self.blend_in_remaining,
                    partial_ticks,
                );
                let progress = 1.0 - (remaining / self.blend_in_duration.max(1.0e-6));
                return self.blend_in_easing.apply(progress);
            }
            return 1.0;
        }
        if self.has_blend_out_render_interval() {
            let remaining = lerp(
                self.prev_blend_remaining,
                self.blend_remaining,
                partial_ticks,
            );
            return self.apply_blend_out_easing(remaining);
        }
        0.0
    }

    fn apply_blend_out_easing(&self, progress: f32) -> f32 {
        // Java eases the blend-out weight with its smooth curve.
        super::easing::smooth_step(progress.clamp(0.0, 1.0))
    }

    // -- Tick ------------------------------------------------------------------

    /// Java's `tick(baseDeltaSeconds, animationSpeed)`: advance the primary
    /// and secondary playbacks, their blend intervals, looping, hold on
    /// last frame and natural finish. Equip/consume/fixed-speed clips run
    /// at speed 1 regardless of the global animation speed, as in Java
    /// (the clip-name tests Java applies are in `tick`).
    pub fn tick(&mut self, base_delta_seconds: f32, animation_speed: f32) {
        self.tick_counter += 1;

        // Secondary (overlap) playback.
        if let Some(clip) = self.secondary_clip.clone() {
            let mut speed = animation_speed;
            let mut mult = self.secondary_speed_multiplier;
            if is_fixed_speed_clip(Some(&clip)) {
                speed = 1.0;
                mult = 1.0;
            }
            let delta = if self.secondary_paused {
                0.0
            } else {
                base_delta_seconds * speed * mult
            };
            self.secondary_prev_time = self.secondary_time;
            self.secondary_time += delta;
            if self.secondary_time >= clip.length() && !(clip.is_loop() && clip.length() <= 0.0) {
                if clip.is_loop() && clip.length() > 0.0 {
                    self.secondary_time %= clip.length();
                    self.secondary_prev_time = self.secondary_time;
                } else {
                    self.secondary_time = clip.length();
                    if self.secondary_blend_remaining <= 0.0 {
                        self.secondary_blend_remaining = 0.28;
                        self.secondary_prev_blend_remaining = 0.28;
                    }
                }
            }
            if self.secondary_blend_remaining > 0.0 {
                self.secondary_prev_blend_remaining = self.secondary_blend_remaining;
                self.secondary_blend_remaining = (self.secondary_blend_remaining
                    - base_delta_seconds / DEFAULT_BLEND_OUT_SLOW)
                    .max(0.0);
                if self.secondary_blend_remaining == 0.0 {
                    self.clear_secondary_clip();
                }
            }
            if self.secondary_blend_in_remaining > 0.0 {
                self.secondary_prev_blend_in_remaining = self.secondary_blend_in_remaining;
                self.secondary_blend_in_remaining =
                    (self.secondary_blend_in_remaining - base_delta_seconds).max(0.0);
            }
        }

        if self.is_playing && self.current_clip.is_some() {
            let clip = self.current_clip.clone().unwrap();
            if self.has_blend_in_render_interval() {
                self.prev_blend_in_remaining = self.blend_in_remaining;
                self.blend_in_remaining = (self.blend_in_remaining - base_delta_seconds).max(0.0);
                if self.blend_in_remaining == 0.0 {
                    self.blend_in_from.clear();
                }
            }
            let mut speed = animation_speed;
            let mut mult = self.speed_multiplier;
            let fixed_or_equip = is_equip_clip(Some(&clip)) || is_fixed_speed_clip(Some(&clip));
            let consume = is_consume_clip(Some(&clip));
            if fixed_or_equip {
                speed = 1.0;
                mult = 1.0;
            } else if consume {
                speed = 1.0;
            }
            // A clip's timeline speed effect, when present, replaces the
            // global speed (Java's resolveTimelineSpeed path).
            if let Some(timeline) = resolve_timeline_speed(&clip, self.current_time) {
                speed = timeline * self.timeline_speed_scale;
                mult = 1.0;
            }
            // Stage 7: Java's `p32$apiSpeed` — on the gated layers
            // (every handler in this port: action, overlay, third_person,
            // item) a followed playback drives its own speed; otherwise
            // the ClipExtras speed and any ClipAsks speed factors scale
            // the resolved speed. Equip/fixed/consume clips are
            // excluded, as in Java.
            if !fixed_or_equip && !consume {
                if crate::client::api::clip_asks::following(self.playback_id) {
                    speed = crate::client::api::clip_asks::follow_speed(
                        self.current_time,
                        clip.length(),
                        0.05,
                        self.timeline_speed_scale,
                    );
                    mult = 1.0;
                } else {
                    let mut factor = 1.0f32;
                    if let Some(extras) = clip.extras()
                        && extras.has_speed()
                    {
                        factor *= extras.speed();
                    }
                    if crate::client::api::clip_asks::has_speed_factors() {
                        let reason = crate::client::api::clip_events::reason_now();
                        factor *= crate::client::api::clip_asks::speed_factor(
                            clip.name(),
                            self.layer,
                            Some(&reason),
                        );
                    }
                    if factor != 1.0 {
                        speed *= factor;
                    }
                }
            }
            let delta = if self.paused {
                0.0
            } else {
                base_delta_seconds * speed * mult
            };
            if self.frozen {
                self.prev_time = 0.0;
                self.current_time = 0.0;
                self.prev_expression_time = 0.0;
                self.expression_time = 0.0;
            } else {
                self.prev_time = self.current_time;
                self.current_time += delta;
                self.prev_expression_time = self.expression_time;
                self.expression_time += delta;
            }
            let looping = (clip.is_loop() || self.force_loop) && !self.stop_after_current;
            if self.current_time >= clip.length() && !(looping && clip.length() <= 0.0) {
                if self.hold_on_last_frame {
                    self.current_time = clip.length();
                    self.prev_time = self.current_time;
                    return;
                }
                if looping && clip.length() > 0.0 {
                    self.current_time %= clip.length();
                    self.prev_time = 0.0;
                    self.expression_time = self.current_time;
                    self.prev_expression_time = 0.0;
                    self.has_looped = true;
                } else if !self.hold_on_last_frame {
                    self.current_clip_finished_naturally = true;
                    self.begin_blend_out();
                    // Java then immediately spends one tick of blend-out.
                    self.prev_blend_remaining = self.blend_remaining;
                    self.blend_remaining =
                        (self.blend_remaining - base_delta_seconds / self.blend_out_slow).max(0.0);
                }
            }
        } else if self.has_blend_out_render_interval() {
            self.prev_blend_remaining = self.blend_remaining;
            self.blend_remaining =
                (self.blend_remaining - base_delta_seconds / self.blend_out_slow).max(0.0);
            if self.smooth_blend_out && self.blend_remaining < 1.0e-6 {
                self.blend_remaining = 0.0;
            }
        }
    }

    // -- Sampling ---------------------------------------------------------------

    /// The interpolated primary time at a partial tick (Java's
    /// `getInterpolatedPrimaryTime`).
    pub fn interpolated_time(&self, partial_ticks: f32) -> f32 {
        lerp(
            self.prev_time,
            self.current_time,
            partial_ticks.clamp(0.0, 1.0),
        )
    }

    /// Sample one bone of the visible pose at a partial tick: blend-in
    /// source → primary clip, overlaid by the secondary clip's tracks and
    /// the blend-out source, in the Java render order. Bones no source
    /// animates yield `None` (the part keeps its base pose).
    pub fn sample_bone(&self, bone: &str, partial_ticks: f32) -> Option<Sample> {
        let partial = partial_ticks.clamp(0.0, 1.0);
        let mut result: Option<Sample> = None;
        if self.is_playing {
            if let Some(clip) = &self.current_clip {
                let time = self.interpolated_time(partial);
                if let Some(track) = clip.track(bone) {
                    let mut sample = sample_track(track, time, time, Some(clip));
                    if !self.blend_in_from.is_empty() {
                        let weight = self.current_clip_blend_weight(partial);
                        if let Some(from) = self.blend_in_from.get(bone) {
                            sample = from.blend(sample, weight);
                        }
                    }
                    result = Some(sample);
                }
            }
        } else if self.has_blend_out_render_interval() {
            if let Some(from) = self.blend_out_from.get(bone) {
                let weight = self.current_clip_blend_weight(partial);
                result = Some(Sample::IDENTITY.blend(*from, weight));
            }
        }
        // Secondary (overlap) tracks replace the primary's for their bones.
        if let Some(clip) = &self.secondary_clip {
            if let Some(track) = clip.track(bone) {
                let time = lerp(self.secondary_prev_time, self.secondary_time, partial);
                let mut sample = sample_track(track, time, time, Some(clip));
                if !self.secondary_blend_from.is_empty() && self.secondary_blend_in_remaining > 0.0
                {
                    let remaining = lerp(
                        self.secondary_prev_blend_in_remaining,
                        self.secondary_blend_in_remaining,
                        partial,
                    );
                    let progress = 1.0 - (remaining / DEFAULT_BLEND_IN_SECONDS.max(1.0e-6));
                    if let Some(from) = self.secondary_blend_from.get(bone) {
                        sample = from.blend(sample, super::easing::smooth_step(progress));
                    }
                }
                if self.secondary_blend_remaining > 0.0 {
                    let remaining = lerp(
                        self.secondary_prev_blend_remaining,
                        self.secondary_blend_remaining,
                        partial,
                    );
                    let weight = (remaining / 0.28).clamp(0.0, 1.0);
                    sample = Sample::IDENTITY.blend(sample, super::easing::smooth_step(weight));
                    if weight <= 0.0 {
                        // Fully blended out: keep the primary sample.
                        return result;
                    }
                }
                result = Some(sample);
            }
        }
        result
    }

    /// Every bone the visible pose animates, sampled at a partial tick.
    pub fn sample_all(&self, partial_ticks: f32) -> HashMap<String, Sample> {
        let mut bones: Vec<&str> = Vec::new();
        if let Some(clip) = &self.current_clip {
            bones.extend(clip.tracks().keys().map(String::as_str));
        }
        if let Some(clip) = &self.blend_out_clip {
            bones.extend(clip.tracks().keys().map(String::as_str));
        }
        if let Some(clip) = &self.secondary_clip {
            bones.extend(clip.tracks().keys().map(String::as_str));
        }
        let mut out = HashMap::new();
        for bone in bones {
            if !out.contains_key(bone) {
                if let Some(sample) = self.sample_bone(bone, partial_ticks) {
                    out.insert(bone.to_string(), sample);
                }
            }
        }
        out
    }

    /// Pose matrices for every animated bone at a partial tick (Java's
    /// `matrixFromSample` over the visible pose).
    pub fn pose_matrices(&self, partial_ticks: f32) -> HashMap<String, Mat4> {
        self.sample_all(partial_ticks)
            .into_iter()
            .map(|(bone, sample)| {
                let matrix = self.matrix_from_sample(&sample);
                (bone, matrix)
            })
            .collect()
    }

    /// Java's `matrixFromSample`: translate (with the java-block / YZ-swap
    /// shuffles for non-v2 clips), rotate (the v2 euler via XYZ when the
    /// sample carries one, else the sampled quaternion), scale, and the
    /// mirror-X conjugation when set.
    pub fn matrix_from_sample(&self, sample: &Sample) -> Mat4 {
        let use_v2 = sample.rot_euler_v2.is_some();
        let mut pos = sample.pos;
        if !use_v2 && self.java_block {
            pos = Vec3::new(-pos.x, -pos.z, -pos.y);
        } else if !use_v2 && self.swap_translation_yz {
            pos = Vec3::new(pos.x, pos.z, pos.y);
        }
        let rotation = if use_v2 {
            let euler = sample.rot_euler_v2.unwrap();
            Quat::rotation_xyz(
                euler.x.to_radians(),
                euler.y.to_radians(),
                euler.z.to_radians(),
            )
        } else {
            sample.rot
        };
        let mut matrix = Mat4::from_trs(pos, rotation, sample.scl);
        if !use_v2 && self.mirror_x {
            let mirror = Mat4::scaling(Vec3::new(-1.0, 1.0, 1.0));
            matrix = mirror.mul(matrix).mul(mirror);
        }
        matrix
    }

    fn capture_current_samples(&self) -> HashMap<String, Sample> {
        if self.is_playing || self.has_blend_out_render_interval() {
            self.sample_all(1.0)
        } else {
            HashMap::new()
        }
    }

    fn capture_secondary_samples(&self) -> HashMap<String, Sample> {
        let Some(clip) = &self.secondary_clip else {
            return HashMap::new();
        };
        let mut out = HashMap::new();
        for (bone, track) in clip.tracks() {
            out.insert(
                bone.clone(),
                sample_track(track, self.secondary_time, self.secondary_time, Some(clip)),
            );
        }
        out
    }
}

/// Java's equip-clip test (names the equip machine's clips carry).
fn is_equip_clip(clip: Option<&AnimationClip>) -> bool {
    clip.is_some_and(|c| {
        let n = c.name();
        n.starts_with("hand_in") || n.starts_with("hand_out") || n.starts_with("equip")
    })
}

/// Java's consume-clip test.
fn is_consume_clip(clip: Option<&AnimationClip>) -> bool {
    clip.is_some_and(|c| {
        let n = c.name();
        n.starts_with("use_eat")
            || n.starts_with("use_drink")
            || n.starts_with("eat_")
            || n.starts_with("drink_")
    })
}

/// Clips Java runs at a fixed speed regardless of `ANIMATION_SPEED`
/// (the bow/shield/crossbow/trident set whose speed multiplier already
/// cancels the global speed).
fn is_fixed_speed_clip(clip: Option<&AnimationClip>) -> bool {
    clip.is_some_and(|c| {
        let n = c.name();
        n.starts_with("use_bow")
            || n.starts_with("use_shield")
            || n.starts_with("use_crossbow")
            || n.starts_with("use_trident")
    })
}

/// A clip's `anim_speed` timeline effect at `time`, when it declares one:
/// Java's `resolveTimelineSpeed` reads the effect value the tuning layer
/// attached; the data model carries it as an effect named
/// `anim_speed_<value>` in the timeline effects.
fn resolve_timeline_speed(clip: &AnimationClip, time: f32) -> Option<f32> {
    let mut found = None;
    for (_, effects) in clip.timeline_effects_up_to(time) {
        for effect in effects {
            if let Some(value) = effect.strip_prefix("anim_speed_") {
                if let Ok(parsed) = value.parse::<f32>() {
                    found = Some(parsed);
                }
            }
        }
    }
    found
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// -- Track sampling (Java's original$sampleTrack family) ---------------------

/// Java's `sampleTrack`: sample one bone track at `time` (expressions at
/// `eval_time`) of `clip`, per channel, with the v2 channel layout when
/// the clip's `use_keyframes_v2` effect is active at `time`.
pub fn sample_track(
    track: &BoneTrack,
    time: f32,
    eval_time: f32,
    clip: Option<&AnimationClip>,
) -> Sample {
    let channels = KeyframeChannels::new(track.time_index());
    let v2 = clip.is_some_and(|c| c.is_effect_active("use_keyframes_v2", time));
    let pos = sample_vector_channel(
        &channels,
        crate::client::animation::keyframe_channels::POSITION,
        time,
        eval_time,
        Vec3::ZERO,
        v2,
    );
    let rot = sample_rotation_channel(&channels, time, eval_time, clip, v2);
    let rot_euler_v2 = if v2 {
        Some(sample_rotation_euler_channel_v2(&channels, time, eval_time))
    } else {
        None
    };
    let scl = sample_vector_channel(
        &channels,
        crate::client::animation::keyframe_channels::SCALE,
        time,
        eval_time,
        Vec3::ONE,
        false,
    );
    Sample {
        pos,
        rot,
        scl,
        rot_euler_v2,
    }
}

fn channel_value(key: &Keyframe, channel: usize, eval_time: f32, v2_position: bool) -> Vec3 {
    match channel {
        0 => {
            if v2_position {
                key.sampled_position_v2(eval_time)
            } else {
                key.sampled_position(eval_time)
            }
        }
        2 => key.sampled_scale(eval_time),
        _ => key.sampled_rotation_euler(eval_time),
    }
}

/// Java's `sampleVectorChannel`: prev/next keyframes of the channel,
/// Catmull-Rom when either neighbour declares it, else a lerp; a missing
/// side yields the other side's value, and no keyframes yield the
/// channel's fallback.
fn sample_vector_channel(
    channels: &KeyframeChannels,
    channel: usize,
    time: f32,
    eval_time: f32,
    fallback: Vec3,
    v2_position: bool,
) -> Vec3 {
    let prev = channels.previous(time, channel);
    let next = channels.next(time, channel);
    let (Some(prev), Some(next)) = (prev, next) else {
        return match (prev, next) {
            (Some(k), None) | (None, Some(k)) => channel_value(k, channel, eval_time, v2_position),
            _ => fallback,
        };
    };
    let a = channel_value(prev, channel, eval_time, v2_position);
    let b = channel_value(next, channel, eval_time, v2_position);
    if same_vector(a, b) {
        return a;
    }
    let span = next.time_stamp - prev.time_stamp;
    let t = if span == 0.0 {
        0.0
    } else {
        ((time - prev.time_stamp) / span).clamp(0.0, 1.0)
    };
    if uses_catmull_rom(prev, next) {
        let before = channels
            .previous(prev.time_stamp - 1.0e-4, channel)
            .unwrap_or(prev);
        let after = channels
            .next(next.time_stamp + 1.0e-4, channel)
            .unwrap_or(next);
        let p0 = channel_value(before, channel, eval_time, v2_position);
        let p3 = channel_value(after, channel, eval_time, v2_position);
        return Vec3::new(
            spline_curve(p0.x, a.x, b.x, p3.x, t),
            spline_curve(p0.y, a.y, b.y, p3.y, t),
            spline_curve(p0.z, a.z, b.z, p3.z, t),
        );
    }
    a.lerp(b, t)
}

/// Java's `sampleRotationChannel` (v1): like the vector channel, but the
/// interpolation is per-component angle lerp (or the Catmull-Rom spline)
/// over the euler degrees, converted by `quat_from_euler`.
fn sample_rotation_channel(
    channels: &KeyframeChannels,
    time: f32,
    eval_time: f32,
    clip: Option<&AnimationClip>,
    v2: bool,
) -> Quat {
    if v2 {
        let euler = sample_rotation_euler_channel_v2(channels, time, eval_time);
        return quat_from_euler_v2(euler);
    }
    let channel = crate::client::animation::keyframe_channels::ROTATION;
    let prev = channels.previous(time, channel);
    let next = channels.next(time, channel);
    let (Some(prev), Some(next)) = (prev, next) else {
        return match (prev, next) {
            (Some(k), None) | (None, Some(k)) => {
                quat_from_euler(k.sampled_rotation_euler(eval_time), clip, time)
            }
            _ => Quat::IDENTITY,
        };
    };
    let a = prev.sampled_rotation_euler(eval_time);
    let b = next.sampled_rotation_euler(eval_time);
    if same_vector(a, b) {
        return quat_from_euler(a, clip, time);
    }
    let span = next.time_stamp - prev.time_stamp;
    let t = if span == 0.0 {
        0.0
    } else {
        ((time - prev.time_stamp) / span).clamp(0.0, 1.0)
    };
    if uses_catmull_rom(prev, next) {
        let before = channels
            .previous(prev.time_stamp - 1.0e-4, channel)
            .unwrap_or(prev);
        let after = channels
            .next(next.time_stamp + 1.0e-4, channel)
            .unwrap_or(next);
        let p0 = before.sampled_rotation_euler(eval_time);
        let p3 = after.sampled_rotation_euler(eval_time);
        let euler = Vec3::new(
            spline_curve(p0.x, a.x, b.x, p3.x, t),
            spline_curve(p0.y, a.y, b.y, p3.y, t),
            spline_curve(p0.z, a.z, b.z, p3.z, t),
        );
        return quat_from_euler(euler, clip, time);
    }
    let euler = Vec3::new(
        lerp_angle_degrees(a.x, b.x, t),
        lerp_angle_degrees(a.y, b.y, t),
        lerp_angle_degrees(a.z, b.z, t),
    );
    quat_from_euler(euler, clip, time)
}

/// Java's `sampleRotationEulerChannelV2`: between two keyframes, the
/// segment runs from the previous keyframe's *post* euler to the next
/// keyframe's *pre* euler.
fn sample_rotation_euler_channel_v2(
    channels: &KeyframeChannels,
    time: f32,
    eval_time: f32,
) -> Vec3 {
    let channel = crate::client::animation::keyframe_channels::ROTATION;
    let prev = channels.previous(time, channel);
    let next = channels.next(time, channel);
    match (prev, next) {
        (None, None) => Vec3::ZERO,
        (Some(k), None) => k
            .sampled_rotation_post_euler_v2(eval_time)
            .unwrap_or(Vec3::ZERO),
        (None, Some(k)) => k
            .sampled_rotation_pre_euler_v2(eval_time)
            .unwrap_or(Vec3::ZERO),
        (Some(prev), Some(next)) => {
            if (prev.time_stamp - next.time_stamp).abs() <= 1.0e-4 {
                return prev
                    .sampled_rotation_post_euler_v2(eval_time)
                    .unwrap_or(Vec3::ZERO);
            }
            let a = prev
                .sampled_rotation_post_euler_v2(eval_time)
                .unwrap_or(Vec3::ZERO);
            let b = next
                .sampled_rotation_pre_euler_v2(eval_time)
                .unwrap_or(Vec3::ZERO);
            if same_vector(a, b) {
                return a;
            }
            let span = next.time_stamp - prev.time_stamp;
            let t = if span == 0.0 {
                0.0
            } else {
                ((time - prev.time_stamp) / span).clamp(0.0, 1.0)
            };
            a.lerp(b, t)
        }
    }
}

/// Java's `quatFromEuler`: ZYX composition by default; XYZ for
/// mace/trident/crossbow clips and when the clip's `rotation_xyz` effect
/// is active; `rotation_zyx` forces ZYX back; `javaBlock` uses its own
/// negated XYZ.
pub fn quat_from_euler(euler_deg: Vec3, clip: Option<&AnimationClip>, sample_time: f32) -> Quat {
    quat_from_euler_with(euler_deg, clip, sample_time, false)
}

pub fn quat_from_euler_with(
    euler_deg: Vec3,
    clip: Option<&AnimationClip>,
    sample_time: f32,
    java_block: bool,
) -> Quat {
    let x = euler_deg.x.to_radians();
    let y = euler_deg.y.to_radians();
    let z = euler_deg.z.to_radians();
    if java_block {
        return Quat::rotation_xyz(-x, -z, -y);
    }
    let xyz_effect = clip.is_some_and(|c| {
        c.is_effect_active("rotation_xyz", sample_time)
            || c.is_effect_active("rot_xyz", sample_time)
    });
    let zyx_effect = clip.is_some_and(|c| {
        c.is_effect_active("rotation_zyx", sample_time)
            || c.is_effect_active("rot_zyx", sample_time)
    });
    let name = clip.map_or("", |c| c.name());
    let mut xyz = name.contains("mace") || name.contains("trident") || name.contains("crossbow");
    if zyx_effect {
        xyz = false;
    } else if xyz_effect {
        xyz = true;
    }
    if xyz {
        Quat::rotation_xyz(x, y, z)
    } else {
        Quat::rotation_zyx(z, y, x)
    }
}

/// Java's `quatFromEulerV2`: always XYZ.
pub fn quat_from_euler_v2(euler_deg: Vec3) -> Quat {
    Quat::rotation_xyz(
        euler_deg.x.to_radians(),
        euler_deg.y.to_radians(),
        euler_deg.z.to_radians(),
    )
}

/// Java's `usesCatmullRom`.
fn uses_catmull_rom(prev: &Keyframe, next: &Keyframe) -> bool {
    normalize_interpolation(prev.interpolation.as_deref()) == "catmullrom"
        || normalize_interpolation(next.interpolation.as_deref()) == "catmullrom"
}

/// Java's `normalizeInterpolation`: blank/absent means "linear".
fn normalize_interpolation(interpolation: Option<&str>) -> String {
    match interpolation {
        Some(s) if !s.trim().is_empty() => s.trim().to_lowercase(),
        _ => "linear".to_string(),
    }
}

/// Java's `sameVector` (1e-4 per component).
fn same_vector(a: Vec3, b: Vec3) -> bool {
    (a.x - b.x).abs() <= 1.0e-4 && (a.y - b.y).abs() <= 1.0e-4 && (a.z - b.z).abs() <= 1.0e-4
}

/// Java's `splineCurve`: the Catmull-Rom/Hermite curve through y1→y2 with
/// tangents from the outer points.
pub fn spline_curve(y0: f32, y1: f32, y2: f32, y3: f32, alpha: f32) -> f32 {
    let f = (y2 - y0) * 0.5;
    let f1 = (y3 - y1) * 0.5;
    let f2 = alpha * alpha;
    let f3 = alpha * f2;
    let f4 = 2.0 * f3 - 3.0 * f2 + 1.0;
    let f5 = -2.0 * f3 + 3.0 * f2;
    let f6 = f3 - 2.0 * f2 + alpha;
    let f7 = f3 - f2;
    f4 * y1 + f5 * y2 + f6 * f + f7 * f1
}

/// Java's `lerpAngleDegrees`: shortest-path angle lerp (wraps only when
/// the difference is over 180 and under a full turn).
pub fn lerp_angle_degrees(a: f32, b: f32, t: f32) -> f32 {
    let mut f = b - a;
    let abs = f.abs();
    if abs > 180.0 && abs < 359.9999 {
        f -= f.signum() * 360.0;
    }
    a + f * t
}
