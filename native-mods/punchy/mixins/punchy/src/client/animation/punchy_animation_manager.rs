//! Port of `punchy.client.animation.PunchyAnimationManager`: the clip
//! registry and resolution (named / handed / type-fallback clips, the
//! type-alias table, clip speed multipliers), the two pose handlers
//! (primary and swim), the per-arm item/equip override states driven by
//! clip effects, and the animation-sound scan.
//!
//! Java's class is all statics over `Minecraft`; here it is the engine
//! object the state machines and the host glue share, fed by
//! `PlayerSnapshot`s. The mix-pack selection layer (resource-pack clip
//! variants) is Stage 5/7 surface — the registry resolves over the loaded
//! clip set, which is what the bundled pack produces. Blacklist checks
//! read config, which is Stage 5; the snapshot-free `hand_blacklisted`
//! hook returns false until then (documented in STAGE2_NOTES.md).

use super::animation_sound_cursor::AnimationSoundCursor;
use super::data::animation_clip::AnimationClip;
use super::inspect_sound::InspectSound;
use super::pose_handler::PoseHandler;
use super::sound_names;
use crate::client::api::clip_sounds::{self, Play};
use crate::client::state::{Arm, Hand};
use std::collections::HashMap;
use std::rc::Rc;

/// Java's `ANIMATION_SPEED` default.
pub const ANIMATION_SPEED_DEFAULT: f32 = 5.5;

/// The loaded clips and the resolution rules over them.
#[derive(Clone, Default)]
pub struct ClipRegistry {
    clips: HashMap<String, Rc<AnimationClip>>,
}

impl ClipRegistry {
    pub fn from_clips(clips: HashMap<String, AnimationClip>) -> Self {
        Self {
            clips: clips
                .into_iter()
                .map(|(name, clip)| (name, Rc::new(clip)))
                .collect(),
        }
    }

    pub fn clips(&self) -> &HashMap<String, Rc<AnimationClip>> {
        &self.clips
    }

    pub fn get(&self, name: &str) -> Option<Rc<AnimationClip>> {
        self.clips.get(name).cloned()
    }

    /// Java's `resolveCustomClip`: the exact clip of this name.
    pub fn resolve_custom_clip(&self, name: &str) -> Option<Rc<AnimationClip>> {
        let name = name.trim();
        if name.is_empty() {
            None
        } else {
            self.get(name)
        }
    }

    /// Java's `resolveHandedClip`: the arm-suffixed variant of `base_name`
    /// for the hand's arm, falling back to the base name.
    pub fn resolve_handed_clip(
        &self,
        base_name: &str,
        hand: Hand,
        main_arm: Arm,
    ) -> Option<Rc<AnimationClip>> {
        let arm = hand.arm(main_arm);
        self.get(&format!("{base_name}{}", arm.suffix()))
            .or_else(|| self.get(base_name))
    }

    /// Java's `resolveNamedClip`: a name that already carries a hand
    /// suffix resolves exactly; anything else resolves handed.
    pub fn resolve_named_clip(
        &self,
        name: &str,
        hand: Hand,
        main_arm: Arm,
    ) -> Option<Rc<AnimationClip>> {
        let name = name.trim();
        if name.ends_with("_left") || name.ends_with("_right") {
            return self.get(name);
        }
        self.resolve_handed_clip(name, hand, main_arm)
    }

    /// Java's `resolveTypeFallbackClip`: walk the type's alias list, in
    /// order, and take the first alias that resolves (handed first, then
    /// plain).
    pub fn resolve_type_fallback_clip(
        &self,
        type_key: &str,
        hand: Hand,
        main_arm: Arm,
    ) -> Option<Rc<AnimationClip>> {
        for alias in type_clip_aliases(type_key) {
            if let Some(clip) = self.resolve_handed_clip(alias, hand, main_arm) {
                return Some(clip);
            }
        }
        None
    }

    /// Java's `hasTypeFallbackClip`.
    pub fn has_type_fallback_clip(&self, type_key: &str) -> bool {
        type_clip_aliases(type_key)
            .iter()
            .any(|alias| self.clips.contains_key(*alias))
    }
}

/// Java's `normalizeTypeKey`: trim, lower-case, strip `_`/`-`/spaces;
/// `mining` and `miningv2` share one key.
pub fn normalize_type_key(type_key: &str) -> String {
    let key: String = type_key
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| *c != '_' && *c != '-' && *c != ' ')
        .collect();
    if key == "miningv2" || key == "mining" {
        "mining".to_string()
    } else {
        key
    }
}

/// Java's `buildTypeClipAliases` (looked up by normalized key).
pub fn type_clip_aliases(type_key: &str) -> &'static [&'static str] {
    match normalize_type_key(type_key).as_str() {
        "attack" => &["attack"],
        "spatialguicompat" => &["spatial_gui_compat", "new_punch_attack"],
        "mining" => &[
            "mining",
            "mining_foward",
            "mining_forward",
            "mining_sideways",
            "mining_digging",
        ],
        "useitem" => &[
            "use_item",
            "useitem",
            "interaction",
            "interact",
            "mining_use_foward",
            "mining_use_forward",
            "mining_use_digging",
        ],
        "interaction" => &["interaction", "interact", "use_item", "useitem"],
        "spearcharge" => &[
            "use_spear_pose_1",
            "use_spear_pose_1_left",
            "use_spear_pose_1_right",
            "use_spear_pose_2",
            "use_spear_pose_2_left",
            "use_spear_pose_2_right",
            "use_spear_pose_3",
            "use_spear_pose_3_left",
            "use_spear_pose_3_right",
        ],
        "inspect" => &["inspect"],
        "handin" => &["hand_in", "handin"],
        "handout" => &["hand_out", "handout"],
        "falling" => &["falling"],
        "triggerable" => &["triggerable"],
        "useshield" => &["use_shield"],
        "usebow" => &["use_bow"],
        "usebowshot" => &["use_bow_shot"],
        "usecrossbow" => &["use_crossbow"],
        "usecrossbowshot" => &["use_crossbow_shot"],
        "usetrident" => &["use_trident"],
        "usetridentthrow" => &["use_trident_throw"],
        "usetridentthrowloyalty" => &["use_trident_throw_loyalty"],
        "useeat" => &["use_eat", "useeat"],
        "usedrink" => &["use_drink", "usedrink"],
        "idle" => &["idle"],
        _ => &[],
    }
}

/// Java's `isClipNamed`: the clip's name is the base name or one of its
/// handed variants.
pub fn is_clip_named(clip: &AnimationClip, base_name: &str) -> bool {
    let base = base_name.trim();
    if base.is_empty() {
        return false;
    }
    let name = clip.name();
    name == base || name == format!("{base}_left") || name == format!("{base}_right")
}

/// Java's `clipSpeedMultiplier`, with `ANIMATION_SPEED` as a parameter.
pub fn clip_speed_multiplier(clip: &AnimationClip, animation_speed: f32) -> f32 {
    let inv = 1.0 / animation_speed.max(0.01);
    if is_clip_named(clip, "use_bow")
        || is_clip_named(clip, "use_shield")
        || is_clip_named(clip, "use_crossbow")
        || is_clip_named(clip, "use_crossbow_shot")
        || is_clip_named(clip, "use_trident")
        || is_clip_named(clip, "use_trident_throw")
        || is_clip_named(clip, "use_trident_throw_loyalty")
        || is_clip_named(clip, "use_trident_throw_riptide")
        || is_clip_named(clip, "attack_mace")
        || is_clip_named(clip, "swiming")
        || is_clip_named(clip, "dry_out")
        || is_clip_named(clip, "hand_in")
        || is_clip_named(clip, "hand_out")
    {
        inv
    } else if is_clip_named(clip, "use_eat")
        || is_clip_named(clip, "use_drink")
        || is_clip_named(clip, "falling_in_water")
    {
        1.0
    } else if is_clip_named(clip, "interact") {
        5.4 * inv
    } else {
        1.0
    }
}

/// Java's `ItemOverrideState`: what a clip's effects do to one arm's
/// rendered item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemOverrideState {
    /// The item id the arm renders instead of its stack (`None` = the
    /// stack itself, or empty when the state was cleared to empty).
    pub stack: Option<String>,
    pub stack_set: bool,
    pub hidden: bool,
    pub force_show: bool,
}

impl ItemOverrideState {
    fn clear_to_empty(&mut self) {
        self.stack = None;
        self.stack_set = true;
    }
}

/// Java's `EquipOverrideState`: an item stack forced onto an arm by the
/// equip machine while its hand-in/out plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EquipOverrideState {
    pub stack: Option<String>,
}

/// The animation engine's manager: registry, handlers, overrides, sounds.
pub struct PunchyAnimationManager {
    pub registry: ClipRegistry,
    pub pose_handler: PoseHandler,
    pub swim_handler: PoseHandler,
    pub animation_speed: f32,
    pub sound_enabled: bool,
    source_arm: Option<Arm>,
    item_overrides: [ItemOverrideState; 2],
    equip_overrides: [EquipOverrideState; 2],
    sound_cursor: AnimationSoundCursor,
    pub inspect_sound: InspectSound,
    /// Stage 6: the live config's inspect volume (Java's
    /// `PunchyConfig.inspectVolume()`), applied by the engine when a
    /// config is applied; 1.0 until then.
    pub inspect_volume: f32,
    /// Stage 6: the state for the pitch-range random draw in
    /// `ClipSounds.decide` (Java draws from `ThreadLocalRandom`; this
    /// is a small xorshift so the scan stays allocation-free).
    pitch_rng: u64,
    /// Sounds the last `update_sound_effects` scan decided, in play
    /// order, with the caller's volume scale of their moment (the
    /// inspect volume for the inspect playback, else 1). The glue
    /// resolves and plays them (Stage 6).
    pending_plays: Vec<PendingPlay>,
    /// Stage 6: Java's `stopActiveAnimationSounds` moments since the
    /// last drain — a new playback started, or the scan reset while
    /// a clip was cut short. The glue stops the plays it started.
    stop_active_requested: bool,
    /// Stage 6: Java's natural-finish reset: the active list is
    /// cleared *without* stopping, so finished sounds ring out and
    /// the glue just forgets their handles.
    forget_active_requested: bool,
    /// Stage 6: decided plays that Java does not track in its
    /// active list (`playModelPartAnimationSound` passes a null
    /// list): they play but a later reset never stops them.
    pending_untracked_plays: Vec<PendingPlay>,
}

/// One decided clip sound awaiting playback (Stage 6): Java's
/// `ClipSounds.Play` plus the `scale` argument of
/// `McClipSounds.play` at its moment.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingPlay {
    pub play: Play,
    pub scale: f32,
}

fn arm_index(arm: Arm) -> usize {
    match arm {
        Arm::Left => 0,
        Arm::Right => 1,
    }
}

impl PunchyAnimationManager {
    pub fn new(registry: ClipRegistry) -> Self {
        let mut swim_handler = PoseHandler::new();
        swim_handler.set_layer("overlay");
        Self {
            registry,
            pose_handler: PoseHandler::new(),
            swim_handler,
            animation_speed: ANIMATION_SPEED_DEFAULT,
            sound_enabled: true,
            source_arm: None,
            item_overrides: Default::default(),
            equip_overrides: Default::default(),
            sound_cursor: AnimationSoundCursor::new(),
            inspect_sound: InspectSound::new(),
            inspect_volume: 1.0,
            pitch_rng: 0x9E37_79B9_7F4A_7C15,
            pending_plays: Vec::new(),
            stop_active_requested: false,
            forget_active_requested: false,
            pending_untracked_plays: Vec::new(),
        }
    }

    pub fn set_animation_speed(&mut self, speed: f32) {
        self.animation_speed = speed;
    }

    // -- Source hand/arm (Java's setSourceHand / getSourceArm) -------------

    pub fn set_source_hand(&mut self, hand: Hand, main_arm: Arm) {
        self.source_arm = Some(hand.arm(main_arm));
    }

    pub fn clear_source_hand(&mut self) {
        self.source_arm = None;
    }

    pub fn source_arm(&self) -> Option<Arm> {
        self.source_arm
    }

    // -- Dual-handed windows -------------------------------------------------

    /// Java's `hasAnyDualHandedEffect`.
    pub fn has_any_dual_handed_effect(clip: &AnimationClip) -> bool {
        clip.has_effect_any("dual_handed") || clip.has_effect_any("dual_handed_if_has_off_item")
    }

    /// Java's `isDualHandedActive(clip, time)` with the offhand context
    /// passed in (it reads the player's offhand in Java).
    pub fn is_dual_handed_active(
        &self,
        clip: &AnimationClip,
        time: f32,
        has_offhand_item: bool,
    ) -> bool {
        if clip.is_effect_active("dual_handed", time) {
            if !has_offhand_item {
                return true;
            }
            let start = resolve_last_offhand_start_time(clip, time);
            let stop = clip.last_effect_time("stop_if_offhand_item", time);
            let has_start = !start.is_nan();
            let has_stop = !stop.is_nan();
            if !has_start && !has_stop {
                true
            } else if !has_start {
                !has_stop
            } else {
                !has_stop || start > stop
            }
        } else {
            clip.is_effect_active("dual_handed_if_has_off_item", time) && has_offhand_item
        }
    }

    /// Java's `isDualHandedActive()` over the current clip.
    pub fn is_current_dual_handed_active(&self, has_offhand_item: bool) -> bool {
        match self.pose_handler.current_clip() {
            Some(clip) => {
                let time = self.pose_handler.current_time();
                self.is_dual_handed_active(clip, time, has_offhand_item)
            }
            None => false,
        }
    }

    // -- Item overrides --------------------------------------------------------

    /// Java's `updateItemOverrides`: recompute both arms' override states
    /// from the current clip's (static and timeline) effects at its
    /// current time.
    pub fn update_item_overrides(&mut self) {
        let Some(clip) = self.pose_handler.current_clip().cloned() else {
            self.clear_item_overrides();
            return;
        };
        if !self.pose_handler.is_playing() {
            self.clear_item_overrides();
            return;
        }
        let time = self.pose_handler.current_time();
        let mut left = ItemOverrideState::default();
        let mut right = ItemOverrideState::default();
        apply_item_effects_ordered(
            clip.effects().iter().map(String::as_str),
            &mut left,
            &mut right,
            self.source_arm,
        );
        for (_, effects) in clip.timeline_effects_up_to(time) {
            apply_item_effects_ordered(
                effects.iter().map(String::as_str),
                &mut left,
                &mut right,
                self.source_arm,
            );
        }
        self.item_overrides[arm_index(Arm::Left)] = left;
        self.item_overrides[arm_index(Arm::Right)] = right;
    }

    fn clear_item_overrides(&mut self) {
        self.item_overrides = Default::default();
    }

    pub fn item_override(&self, arm: Arm) -> &ItemOverrideState {
        &self.item_overrides[arm_index(arm)]
    }

    /// Java's `isItemForceShown`.
    pub fn is_item_force_shown(&self, arm: Arm) -> bool {
        self.item_override(arm).force_show
    }

    // -- Equip overrides ---------------------------------------------------------

    /// Java's `setEquipOverride` (stack identified by item id here).
    pub fn set_equip_override(&mut self, arm: Arm, item_id: Option<String>) {
        self.equip_overrides[arm_index(arm)] = EquipOverrideState { stack: item_id };
    }

    pub fn clear_equip_override(&mut self, arm: Arm) {
        self.equip_overrides[arm_index(arm)] = EquipOverrideState::default();
    }

    pub fn clear_all_equip_overrides(&mut self) {
        self.equip_overrides = Default::default();
    }

    pub fn is_equip_override_active(&self, arm: Arm) -> bool {
        self.equip_overrides[arm_index(arm)].stack.is_some()
    }

    pub fn equip_override(&self, arm: Arm) -> &EquipOverrideState {
        &self.equip_overrides[arm_index(arm)]
    }

    // -- Sound scan ----------------------------------------------------------------

    /// Java's `includePlaybackLeadInSounds`.
    pub fn include_playback_lead_in_sounds(&mut self, clip_name: &str) {
        if self.pose_handler.current_clip_name() == Some(clip_name)
            && self.pose_handler.is_playing()
            && self.pose_handler.playback_entry_time() > 0.0
        {
            self.sound_cursor
                .include_lead_in(clip_name, self.pose_handler.playback_id());
        }
    }

    /// Java's `updateSoundEffects`: advance the sound cursor over the
    /// current clip and decide the sounds in the newly entered spans
    /// (Java's `playSoundsAtTime` / `playSoundsBetween` feeding
    /// `playAnimationSound`). The decided plays queue in
    /// `pending_plays`; the glue resolves and plays them (Stage 6).
    pub fn update_sound_effects(&mut self) {
        // Stage 7: Java's head-of-update pulse tick (which also ends
        // the API engine tick): the glow/Moments tracker follows the
        // primary handler's clip, playing or not.
        let (pulse_name, pulse_playback, pulse_time, pulse_length) =
            match self.pose_handler.current_clip() {
                Some(clip) if self.pose_handler.is_playing() => (
                    Some(clip.name().to_string()),
                    self.pose_handler.playback_id(),
                    self.pose_handler.current_time(),
                    clip.length(),
                ),
                _ => (None, 0, 0.0, 0.0),
            };
        crate::client::glow::arm_clip_pulses::tick(
            pulse_name.as_deref(),
            pulse_playback,
            pulse_time,
            pulse_length,
        );
        crate::client::api::engine::tick_end();
        if !self.sound_enabled {
            // Java's resetSoundEffects(client): stop the active
            // sounds and reset the cursor.
            self.sound_cursor.reset();
            self.pending_plays.clear();
            self.stop_active_requested = true;
            return;
        }
        let Some(clip) = self.pose_handler.current_clip().cloned() else {
            self.sound_cursor.reset();
            return;
        };
        if !self.pose_handler.is_playing() {
            // Java's resetSoundEffects(client, !didFinishNaturally):
            // a clip cut short stops its sounds; one that finished
            // naturally lets them ring out (the list is only cleared).
            if self.pose_handler.did_current_clip_finish_naturally() {
                self.forget_active_requested = true;
            } else {
                self.sound_cursor.reset();
                self.stop_active_requested = true;
            }
            return;
        }
        let step = self.sound_cursor.advance(
            clip.name(),
            self.pose_handler.playback_id(),
            self.pose_handler.playback_entry_time(),
            self.pose_handler.current_time(),
            clip.length(),
        );
        if step.new_playback {
            // Java stops the previous playback's sounds before the
            // new playback's first range is scanned.
            self.stop_active_requested = true;
        }
        for range in &step.ranges {
            if range.include_start {
                self.collect_sounds_at(&clip, range.start);
            }
            for (time, effects) in clip.sound_effects_between(range.start, range.end) {
                let _ = time;
                for effect in effects {
                    self.push_sound(effect);
                }
            }
        }
    }

    fn collect_sounds_at(&mut self, clip: &AnimationClip, time: f32) {
        if let Some(effects) = clip.sound_effects_at(time) {
            let names: Vec<String> = effects.iter().cloned().collect();
            for name in &names {
                self.push_sound(name);
            }
        }
    }

    /// Java's `playAnimationSound`: the inspect volume scales (and
    /// can mute) the sounds of the inspect playback; the name is
    /// then decided by `ClipSounds.decide` against the current clip
    /// and the handler's active arm.
    fn push_sound(&mut self, name: &str) {
        if !sound_names::playable(Some(name)) || name.trim().is_empty() {
            return;
        }
        let mut scale = 1.0_f32;
        if self.inspect_sound.playing(self.pose_handler.playback_id()) {
            scale = self.inspect_volume;
            if scale <= 0.001 {
                return;
            }
        }
        let left_arm = self.pose_handler.active_arm() == Some(Arm::Left);
        let roll = self.pitch_roll();
        // Stage 7: the API sound routes see the current clip, as
        // Java's `ClipSounds.decide(name, clip, ...)` passes it.
        let clip = self.pose_handler.current_clip_name().map(str::to_string);
        if let Some(play) =
            clip_sounds::decide_for_clip(name.trim(), clip.as_deref(), left_arm, roll)
        {
            self.pending_plays.push(PendingPlay { play, scale });
        }
    }

    /// The next pitch-range draw in [-1, 1] (xorshift64; Java draws
    /// from `ThreadLocalRandom`, so any uniform draw matches).
    fn pitch_roll(&mut self) -> f64 {
        let mut x = self.pitch_rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.pitch_rng = x;
        // Top 53 bits into [0, 1), then into [-1, 1).
        ((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }

    /// Drain the decided plays of the last scan (Stage 6 glue /
    /// tests), in play order.
    pub fn take_pending_plays(&mut self) -> Vec<PendingPlay> {
        std::mem::take(&mut self.pending_plays)
    }

    /// Drain the stop/forget requests of the last scans: `stop`
    /// (Java's `stopActiveAnimationSounds`) and `forget` (the
    /// natural-finish list clear). Both false when nothing was
    /// requested.
    pub fn take_sound_control(&mut self) -> (bool, bool) {
        (
            std::mem::take(&mut self.stop_active_requested),
            std::mem::take(&mut self.forget_active_requested),
        )
    }

    /// Java's `playModelPartAnimationSound`: a sound from a model
    /// part's own animation (the bedrock item manager's scan),
    /// decided with no clip context and played at scale 1, outside
    /// the active-sound tracking (Java passes a null active list,
    /// so a later reset never stops these).
    pub fn play_model_part_sound(&mut self, name: &str) {
        if !sound_names::playable(Some(name)) || name.trim().is_empty() {
            return;
        }
        let roll = self.pitch_roll();
        if let Some(play) = clip_sounds::decide(name.trim(), false, roll) {
            self.pending_untracked_plays
                .push(PendingPlay { play, scale: 1.0 });
        }
    }

    /// Drain the untracked plays (`playModelPartAnimationSound`).
    pub fn take_untracked_plays(&mut self) -> Vec<PendingPlay> {
        std::mem::take(&mut self.pending_untracked_plays)
    }
}

/// Java's `resolveLastOffhandStartTime`.
fn resolve_last_offhand_start_time(clip: &AnimationClip, time: f32) -> f32 {
    let a = clip.last_effect_time("start_here_if_off_hand_item", time);
    let b = clip.last_effect_time("start_if_offhand_item", time);
    if a.is_nan() {
        b
    } else if b.is_nan() {
        a
    } else {
        a.max(b)
    }
}

/// Java's `applyItemEffectsOrdered`: switch effects first (in order),
/// then hide/show effects (in order), then the plain hide/show item
/// effects.
fn apply_item_effects_ordered<'a>(
    effects: impl Iterator<Item = &'a str> + Clone,
    left: &mut ItemOverrideState,
    right: &mut ItemOverrideState,
    source_arm: Option<Arm>,
) {
    for effect in effects.clone() {
        let s = effect.trim().to_lowercase();
        if s.starts_with("left_switch_item_") || s.starts_with("right_switch_item_") {
            apply_item_effect(&s, left, right);
        }
    }
    for effect in effects {
        let s = effect.trim().to_lowercase();
        if s.starts_with("hide_left_switch_item_") || s.starts_with("hide_right_switch_item_") {
            apply_item_effect(&s, left, right);
        }
        if s == "show_left_switch_item"
            || s == "show_right_switch_item"
            || s.starts_with("show_left_switch_item_")
            || s.starts_with("show_right_switch_item_")
        {
            apply_item_effect(&s, left, right);
        }
        if s == "hide_item" {
            // Java's applyHideItemEffect: hides the arm opposite the
            // source arm (its states are keyed by rendered side).
            match source_arm {
                Some(Arm::Right) => {
                    left.clear_to_empty();
                    left.hidden = true;
                }
                Some(Arm::Left) => {
                    right.clear_to_empty();
                    right.hidden = true;
                }
                None => {}
            }
        }
        if s == "hide_opposite_hand_item" {
            apply_opposite_hand_item_effect(left, right, source_arm, true);
        } else if s == "show_opposite_hand_item" {
            apply_opposite_hand_item_effect(left, right, source_arm, false);
        }
    }
}

/// Java's `applyItemEffect` (one switch/hide/show effect).
fn apply_item_effect(effect: &str, left: &mut ItemOverrideState, right: &mut ItemOverrideState) {
    let s = effect;
    if let Some(id) = s.strip_prefix("left_switch_item_") {
        left.stack = resolve_item_id(id);
        left.stack_set = true;
        left.hidden = false;
        left.force_show = true;
    } else if let Some(id) = s.strip_prefix("right_switch_item_") {
        right.stack = resolve_item_id(id);
        right.stack_set = true;
        right.hidden = false;
        right.force_show = true;
    } else if s.starts_with("hide_left_switch_item_") {
        left.clear_to_empty();
        left.hidden = true;
        left.force_show = false;
    } else if s.starts_with("hide_right_switch_item_") {
        right.clear_to_empty();
        right.hidden = true;
        right.force_show = false;
    } else if s == "show_left_switch_item" {
        left.clear_to_empty();
        left.hidden = false;
        left.force_show = true;
    } else if s == "show_right_switch_item" {
        right.clear_to_empty();
        right.hidden = false;
        right.force_show = true;
    } else if let Some(id) = s.strip_prefix("show_left_switch_item_") {
        let id = id.trim();
        if !id.is_empty() && id != "*" {
            left.stack = resolve_item_id(id);
            left.stack_set = true;
        } else {
            left.clear_to_empty();
        }
        left.hidden = false;
        left.force_show = true;
    } else if let Some(id) = s.strip_prefix("show_right_switch_item_") {
        let id = id.trim();
        if !id.is_empty() && id != "*" {
            right.stack = resolve_item_id(id);
            right.stack_set = true;
        } else {
            right.clear_to_empty();
        }
        right.hidden = false;
        right.force_show = true;
    }
}

/// Java's `applyOppositeHandItemEffect`: the state opposite the source
/// (or active) arm is emptied and hidden/shown.
fn apply_opposite_hand_item_effect(
    left: &mut ItemOverrideState,
    right: &mut ItemOverrideState,
    source_arm: Option<Arm>,
    hide: bool,
) {
    let Some(source) = source_arm else {
        return;
    };
    let state = if source == Arm::Right { left } else { right };
    state.clear_to_empty();
    state.hidden = hide;
    state.force_show = !hide;
}

/// Java's `resolveItemStack`, reduced to the item id: a blank or
/// unparseable id is the empty stack.
fn resolve_item_id(id: &str) -> Option<String> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    let full = if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    };
    Some(full)
}
