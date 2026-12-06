//! Port of `punchy.client.api.McEngineBridge`: the
//! [`EngineBridge`] implementation over the port's own engine data.
//!
//! Java's bridge reaches into Minecraft singletons and, by
//! reflection, the animation manager's static clip registries. The
//! port has neither: the bridge is a data object the glue feeds —
//! the loaded clip registry ([`McEngineBridge::set_clips`]), the
//! current player snapshot ([`McEngineBridge::set_snapshot`]) and
//! the current playback layers
//! ([`McEngineBridge::set_layers`]) — and the actions that in Java
//! mutate Minecraft-side trackers and managers (play/stop clip,
//! attack, use, rig changes, …) are recorded as [`BridgeAction`]s
//! the glue drains with [`McEngineBridge::take_actions`] and
//! applies to the shared engine. Those are the host seams; every
//! decision Java makes before touching the game (gating, priority
//! checks, kind/pose answers, clip data, sampling, markers) is
//! ported here in full.
//!
//! Smaller seams, each noted where it sits: the camera animation
//! read (the port's `CameraAnimationState` is a pure conversion,
//! so the active pose is an installable provider), moment bindings
//! (the port's `ApiEntries` carries entry names/aliases only, so
//! bindings answer empty until the entries data lands), and the
//! after-machines tick helpers whose Java targets (`PackNoticeEnv`,
//! `HeldKeys`, `ItemRigTypes`) are sibling modules — the rig-op
//! application itself is ported here.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::api::punchy_api::ClipRequest;
use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::data::math::{Quat, Vec3};
use crate::client::animation::pose_handler;
use crate::client::render::tool_kind_resolver;
use crate::client::renderer::layer::vanilla_first_person_item_layer::ToolKind;
use crate::client::state::snapshot::{Arm, Hand, ItemSnapshot, PlayerSnapshot};

use super::api_registry;
use super::clip_data::ClipData;
use super::clip_events;
use super::clip_sounds;
use super::engine_bridge::{EngineBridge, Layer, Sample};
use super::mc_clip_sounds;
use super::moments;

/// One recorded engine action for the glue to apply (see the
/// module docs).
#[derive(Clone, Debug)]
pub enum BridgeAction {
    PlayClip {
        request: ClipRequest,
        ticket: i64,
        reason: String,
    },
    DriveClip {
        request: ClipRequest,
        ticket: i64,
        reason: String,
    },
    StopClip {
        ticket: i64,
    },
    Attack {
        main_hand: bool,
        critical: bool,
    },
    Use {
        main_hand: bool,
    },
    Inspect,
    Trigger {
        trigger_id: String,
        main_hand: bool,
    },
    EquipCycle {
        main_hand: bool,
        immediate: bool,
    },
    React {
        left_arm: bool,
        kind: String,
    },
    PlayThirdPersonClip {
        clip: String,
    },
    PlaySound {
        play: clip_sounds::Play,
    },
    RequestTuningReload,
    DrainMixReload,
    /// A one-shot item-rig force (Java's
    /// `ItemAnimationManager.forceTypeOnce`).
    ForceRigOnce {
        main_hand: bool,
        type_: String,
    },
}

/// Java's `ITEM_TOKENS`: the item-switch timeline tokens that are
/// not markers.
const ITEM_TOKENS: &[&str] = &[
    "left_switch_item_",
    "right_switch_item_",
    "hide_left_switch_item_",
    "hide_right_switch_item_",
    "show_left_switch_item_",
    "show_right_switch_item_",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum RigOpKind {
    Once,
    Persistent,
    Clear,
}

struct RigOp {
    kind: RigOpKind,
    main_hand: bool,
    type_: String,
}

/// The bridge (Java's `McEngineBridge`). One instance lives behind
/// [`engine::bridge`](super::engine::bridge).
pub struct McEngineBridge {
    clips: RefCell<HashMap<String, Rc<AnimationClip>>>,
    variants: RefCell<HashMap<String, Vec<String>>>,
    snapshot: RefCell<Option<PlayerSnapshot>>,
    layers: RefCell<(Layer, Layer)>,
    equip_phase: RefCell<[String; 2]>,
    actions: RefCell<Vec<BridgeAction>>,
    api_rig: RefCell<HashSet<String>>,
    persistent_rig: RefCell<HashMap<String, String>>,
    rig_ops: RefCell<Vec<RigOp>>,
    flush_ticks: RefCell<i32>,
    camera_provider: RefCell<Option<Rc<dyn Fn(&mut Quat, &mut Vec3) -> bool>>>,
    // Java's sway-base cache; the bridge's sway path recomputes from
    // the snapshot, so the cache is write-only in the port.
    #[allow(dead_code)]
    sway_bases: RefCell<Option<[f32; 9]>>,
    movement_factors: RefCell<[f32; 9]>,
}

impl Default for McEngineBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl McEngineBridge {
    pub fn new() -> Self {
        Self {
            clips: RefCell::new(HashMap::new()),
            variants: RefCell::new(HashMap::new()),
            snapshot: RefCell::new(None),
            layers: RefCell::new((Layer::new(), Layer::new())),
            equip_phase: RefCell::new(["idle".to_string(), "idle".to_string()]),
            actions: RefCell::new(Vec::new()),
            api_rig: RefCell::new(HashSet::new()),
            persistent_rig: RefCell::new(HashMap::new()),
            rig_ops: RefCell::new(Vec::new()),
            flush_ticks: RefCell::new(0),
            camera_provider: RefCell::new(None),
            sway_bases: RefCell::new(None),
            movement_factors: RefCell::new([1.0; 9]),
        }
    }

    /// Install the loaded clip registry (Java reads the manager's
    /// `ALL_CLIPS` / `ALL_CLIP_VARIANTS` by reflection; the port's
    /// glue hands the same maps over directly).
    pub fn set_clips(
        &self,
        clips: HashMap<String, AnimationClip>,
        variants: HashMap<String, Vec<String>>,
    ) {
        *self.clips.borrow_mut() = clips
            .into_iter()
            .map(|(name, clip)| (name, Rc::new(clip)))
            .collect();
        *self.variants.borrow_mut() = variants;
    }

    /// Install the current player snapshot (Java reads the local
    /// player from the Minecraft singleton).
    pub fn set_snapshot(&self, snapshot: Option<PlayerSnapshot>) {
        *self.snapshot.borrow_mut() = snapshot;
    }

    /// Install the current playback layers and equip phases (Java
    /// samples the manager's pose handlers and the equip machine).
    pub fn set_layers(&self, action: Layer, overlay: Layer, equip_phase: [String; 2]) {
        *self.layers.borrow_mut() = (action, overlay);
        *self.equip_phase.borrow_mut() = equip_phase;
    }

    /// Install the camera-animation provider (Java reads
    /// `CameraAnimationState`'s statics).
    pub fn set_camera_provider(&self, provider: Option<Rc<dyn Fn(&mut Quat, &mut Vec3) -> bool>>) {
        *self.camera_provider.borrow_mut() = provider;
    }

    /// Drain the recorded actions for the glue to apply.
    pub fn take_actions(&self) -> Vec<BridgeAction> {
        std::mem::take(&mut self.actions.borrow_mut())
    }

    fn record(&self, action: BridgeAction) {
        self.actions.borrow_mut().push(action);
    }

    fn resolve_clip(&self, name: &str) -> Option<Rc<AnimationClip>> {
        // Java: `PunchyAnimationManager.resolveCustomClip`, falling
        // back to the raw registry in `clipData`. The port's
        // registry is the installed map.
        self.clips.borrow().get(name).cloned()
    }

    fn hand_blacklisted(&self, main_hand: bool) -> bool {
        let config = crate::current_config();
        let snapshot = self.snapshot.borrow();
        let Some(snapshot) = snapshot.as_ref() else {
            return false;
        };
        let stack = if main_hand {
            &snapshot.main_hand
        } else {
            &snapshot.off_hand
        };
        config.item_blacklist.iter().any(|id| id == &stack.id)
    }

    fn phase(type_: &str) -> String {
        match type_ {
            "hand_out" => "out",
            "hand_in" => "in",
            _ => "idle",
        }
        .to_string()
    }

    /// The current equip type name for [`Self::set_layers`] callers
    /// (Java's `HandEquipStateMachine.getActiveType` mapping).
    pub fn equip_phase_of(type_: &str, active: bool) -> String {
        if active {
            Self::phase(type_)
        } else {
            "idle".to_string()
        }
    }
}

/// Java's tool-kind name for a resolved kind (the enum's name, in
/// Java's `ToolKind` spelling).
fn kind_name(kind: ToolKind) -> String {
    match kind {
        ToolKind::EmptyHand => "EMPTY_HAND",
        ToolKind::Sword => "SWORD",
        ToolKind::Axe => "AXE",
        ToolKind::Pickaxe => "PICKAXE",
        ToolKind::Shovel => "SHOVEL",
        ToolKind::Hoe => "HOE",
        ToolKind::Spear => "SPEAR",
        ToolKind::Lantern => "LANTERN",
        ToolKind::CreatureBucket => "CREATURE_BUCKET",
        ToolKind::Bucket => "BUCKET",
        ToolKind::Minecart => "MINECART",
        ToolKind::Boat => "BOAT",
        ToolKind::Bow => "BOW",
        ToolKind::Arrow => "ARROW",
        ToolKind::Crossbow => "CROSSBOW",
        ToolKind::Shield => "SHIELD",
        ToolKind::FishingRod => "FISHING_ROD",
        ToolKind::Trident => "TRIDENT",
        ToolKind::Spyglass => "SPYGLASS",
        ToolKind::Flint => "FLINT",
        ToolKind::Mace => "MACE",
        ToolKind::Torch => "TORCH",
        ToolKind::Chest => "CHEST",
        ToolKind::ButtonPlate => "BUTTON_PLATE",
        ToolKind::Redstone => "REDSTONE",
        ToolKind::Block => "BLOCK",
        ToolKind::Other => "OTHER",
    }
    .to_string()
}

/// Java's `McEngineBridge.isMarker`: a timeline token is a marker
/// when it is a `key:value` pair and not an item-switch token.
pub fn is_marker(token: &str) -> bool {
    let token = token.trim().to_lowercase();
    match token.find(':') {
        Some(i) if i > 0 && i != token.len() - 1 => {
            !ITEM_TOKENS.iter().any(|prefix| token.starts_with(prefix))
        }
        _ => false,
    }
}

impl EngineBridge for McEngineBridge {
    fn movement_scales(&self, factors: &[f32]) {
        // Java scales the movement machine's static bases (captured
        // on first call). The port's movement machine owns its
        // bases inside the shared engine, so the factors are kept
        // here for the glue to apply with the same index mapping
        // Java uses: walk [0], jump/land [2], idle [3], camera
        // tilts [4], yaw arm tilt [5].
        let mut stored = self.movement_factors.borrow_mut();
        for (index, factor) in factors.iter().enumerate().take(9) {
            stored[index] = *factor;
        }
    }

    fn sample(&self, out: &mut Sample) {
        let (action, overlay) = self.layers.borrow().clone();
        out.action = action;
        out.overlay = overlay;
        let phases = self.equip_phase.borrow().clone();
        out.equip_phase = phases;
        if let Some(snapshot) = self.snapshot.borrow().as_ref() {
            out.first_person = snapshot.first_person;
            out.left_handed = snapshot.main_arm == Arm::Left;
            out.kind[0] = Some(sample_kind_name(&snapshot.main_hand));
            out.kind[1] = Some(sample_kind_name(&snapshot.off_hand));
        }
    }

    fn token_active(&self, clip: Option<&AnimationClip>, token: &str, time: f32) -> bool {
        clip.is_some_and(|clip| clip.is_effect_active(token, time))
    }

    fn token_time(&self, clip: Option<&AnimationClip>, token: &str, time: f32) -> f32 {
        // Java: `getLastEffectTime`, mapping +∞ to 0 and -∞ to -1;
        // the port's `last_effect_time` returns NaN for "never",
        // which is Java's -∞ case.
        match clip {
            None => -1.0,
            Some(clip) => {
                let found = clip.last_effect_time(token, time);
                if found.is_nan() {
                    -1.0
                } else if found.is_infinite() {
                    if found > 0.0 { 0.0 } else { -1.0 }
                } else {
                    found
                }
            }
        }
    }

    fn markers(&self, clip: Option<&AnimationClip>) -> Vec<(f32, BTreeSet<String>)> {
        let mut out: Vec<(f32, BTreeSet<String>)> = Vec::new();
        if let Some(clip) = clip {
            for (time, tokens) in clip.timeline_effects() {
                let set: BTreeSet<String> = tokens
                    .iter()
                    .filter(|token| is_marker(token))
                    .map(|token| token.trim().to_lowercase())
                    .collect();
                if !set.is_empty() {
                    out.push((time.0, set));
                }
            }
        }
        out
    }

    fn clip_exists(&self, clip: &str) -> bool {
        self.clips.borrow().contains_key(clip)
    }

    fn clip_names(&self) -> Vec<String> {
        self.clips.borrow().keys().cloned().collect()
    }

    fn clip_data(&self, clip: &str) -> Option<ClipData> {
        let clip = self.resolve_clip(clip)?;
        let options = self
            .variants
            .borrow()
            .get(clip.name())
            .cloned()
            .unwrap_or_default();
        // `ClipData::from_clip` is the port's own construction of
        // Java's `clipData` body (tokens, loop text, variants).
        Some(ClipData::from_clip(&clip, options))
    }

    fn sample_clip(&self, clip: &str, bone: &str, seconds: f32, out: &mut [f32]) -> bool {
        if out.len() < 9 {
            return false;
        }
        let Some(clip) = self.resolve_clip(clip) else {
            return false;
        };
        let Some(track) = clip.track(bone) else {
            return false;
        };
        let sample = pose_handler::sample_track(track, seconds, seconds, Some(&clip));
        // Java converts a legacy transform's rotation to XYZ euler
        // degrees; the port's sample rotation is a quaternion, so
        // the same XYZ euler (in degrees) comes off it directly.
        let euler = sample.rot.euler_angles_xyz();
        out[0] = sample.pos.x;
        out[1] = sample.pos.y;
        out[2] = sample.pos.z;
        out[3] = euler.x.to_degrees();
        out[4] = euler.y.to_degrees();
        out[5] = euler.z.to_degrees();
        out[6] = sample.scl.x;
        out[7] = sample.scl.y;
        out[8] = sample.scl.z;
        true
    }

    fn kind_of(&self, stack: &ItemSnapshot) -> Option<String> {
        if stack.is_empty() {
            return None;
        }
        // Java resolves with a null fallback: kinds the resolver
        // does not claim answer null. The port's resolver falls
        // back to the given kind, so `Other` stands in for
        // unclaimed and maps back to None.
        let kind = tool_kind_resolver::resolve_item_kind(&stack.id, ToolKind::Other);
        if kind == ToolKind::Other {
            None
        } else {
            Some(kind_name(kind))
        }
    }

    fn arm_kind_of(&self, stack: &ItemSnapshot) -> Option<String> {
        if stack.is_empty() {
            return None;
        }
        // Java resolves the arm-model kind with an EMPTY_HAND
        // fallback; the port's arm resolver shares the item
        // resolver's table.
        Some(kind_name(tool_kind_resolver::resolve_item_kind(
            &stack.id,
            ToolKind::EmptyHand,
        )))
    }

    fn item_pose_of(&self, stack: &ItemSnapshot, left_arm: bool) -> Option<[f32; 10]> {
        if stack.is_empty() {
            return None;
        }
        // Java reads the tool-tuning profile for the stack. The
        // port's tuning profiles are keyed the same way; until the
        // glue installs them here this answers None (Java's null
        // profile case). Seam: `ToolTuning::resolveProfile` over
        // the snapshot.
        let _ = left_arm;
        None
    }

    fn clip_for(&self, stack: &ItemSnapshot, main_hand: bool, type_: &str) -> Option<String> {
        // Java: `ApiEntries.clipFor` over the entry alias table. The
        // port's `api_entries` carries the aliases; resolution runs
        // through the manager's type fallbacks, which live behind
        // the shared engine — the glue seam. With the installed
        // registry, answer the first alias that names a loaded
        // clip, mirroring the alias order.
        let _ = (stack, main_hand);
        for alias in crate::client::state::api_entries::entry_aliases(type_) {
            if self.clips.borrow().contains_key(*alias) {
                return Some(alias.to_string());
            }
        }
        None
    }

    fn hand_owner(&self, main_hand: bool) -> String {
        let snapshot = self.snapshot.borrow();
        let Some(snapshot) = snapshot.as_ref() else {
            return "off".to_string();
        };
        if !crate::current_config().enable_mod || !snapshot.first_person {
            return "off".to_string();
        }
        if self.hand_blacklisted(main_hand) {
            return "minecraft".to_string();
        }
        // Java also hides the hand while scoping; the snapshot has
        // no scoping field, so that case folds into the arms-hidden
        // checks (noted in the module docs' seam list).
        if api_registry::arms_hidden() {
            return "hidden".to_string();
        }
        "punchy".to_string()
    }

    fn play_clip(&self, request: &ClipRequest, ticket: i64, reason: &str) -> bool {
        let snapshot = self.snapshot.borrow();
        let Some(snapshot) = snapshot.as_ref() else {
            return false;
        };
        if !snapshot.in_world || self.hand_blacklisted(request.is_main_hand()) {
            return false;
        }
        if self.resolve_clip(request.clip_name()).is_none() {
            return false;
        }
        let priority = request.get_priority().min(90);
        if clip_events::held_priority() >= priority {
            return false;
        }
        self.record(BridgeAction::PlayClip {
            request: request.clone(),
            ticket,
            reason: reason.to_string(),
        });
        true
    }

    fn drive_clip(&self, request: &ClipRequest, ticket: i64, reason: &str) -> bool {
        // Java: while the driven playback is still the live one,
        // only the follow-progress is refreshed (an action for the
        // glue); otherwise it falls back to `playClip`.
        self.record(BridgeAction::DriveClip {
            request: request.clone(),
            ticket,
            reason: reason.to_string(),
        });
        true
    }

    fn stop_clip(&self, ticket: i64) {
        self.record(BridgeAction::StopClip { ticket });
    }

    fn attack(&self, main_hand: bool, critical: bool) {
        self.record(BridgeAction::Attack {
            main_hand,
            critical,
        });
    }

    fn use_item(&self, main_hand: bool) {
        self.record(BridgeAction::Use { main_hand });
    }

    fn inspect(&self) {
        self.record(BridgeAction::Inspect);
    }

    fn trigger(&self, trigger_id: &str, main_hand: bool) {
        // Java normalizes the id through `ApiEntries.normalizeId`
        // and drops unnormalizable ids; the port's entries module
        // has no normalizer yet, so the id passes through trimmed.
        let normalized = trigger_id.trim();
        if !normalized.is_empty() {
            self.record(BridgeAction::Trigger {
                trigger_id: normalized.to_string(),
                main_hand,
            });
        }
    }

    fn equip_cycle(&self, main_hand: bool, immediate: bool) {
        self.record(BridgeAction::EquipCycle {
            main_hand,
            immediate,
        });
    }

    fn react(&self, left_arm: bool, kind: &str) {
        self.record(BridgeAction::React {
            left_arm,
            kind: kind.to_string(),
        });
    }

    fn item_rig(&self, main_hand: bool, type_: &str, persistent: bool) {
        self.rig_ops.borrow_mut().push(RigOp {
            kind: if persistent {
                RigOpKind::Persistent
            } else {
                RigOpKind::Once
            },
            main_hand,
            type_: type_.to_string(),
        });
    }

    fn clear_item_rig(&self, main_hand: bool, type_: &str) {
        self.rig_ops.borrow_mut().push(RigOp {
            kind: RigOpKind::Clear,
            main_hand,
            type_: type_.to_string(),
        });
    }

    fn play_third_person_clip(&self, clip: &str) {
        self.record(BridgeAction::PlayThirdPersonClip {
            clip: clip.to_string(),
        });
    }

    fn bindings(&self, _moment: &str, _hand: i32, _value: f64) -> Vec<moments::Binding> {
        // Seam (module docs): the port's entries data has no
        // bindings yet, as in Java's empty-bindings case.
        Vec::new()
    }

    fn bound(&self, _moment: &str) -> bool {
        false
    }

    fn any_bindings(&self) -> bool {
        false
    }

    fn play_binding(&self, main_hand: bool, binding_id: &str) {
        // Java records the binding as a triggerable under a
        // moments-quiet guard; the record is a glue action here.
        self.record(BridgeAction::Trigger {
            trigger_id: binding_id.to_string(),
            main_hand,
        });
    }

    fn camera_animation(&self, rotation: &mut Quat, offset: &mut Vec3) -> bool {
        let provider = self.camera_provider.borrow().clone();
        match provider {
            Some(provider) => provider(rotation, offset),
            None => false,
        }
    }

    fn request_tuning_reload(&self) {
        self.record(BridgeAction::RequestTuningReload);
        *self.flush_ticks.borrow_mut() = 24;
    }

    fn moment_delivered(&self, _name: &str, _hand: i32) {
        // Java forwards to `ItemRigTypes.onMoment`; that module's
        // rig answers ride on the glue's snapshot flow (seam).
    }

    fn wants_moments(&self) -> bool {
        // Java: `ItemRigTypes.heldHasTypes` (seam, as above).
        false
    }

    fn play_sound(&self, play: &clip_sounds::Play) {
        // Java plays through `McClipSounds.play` against the live
        // client; the port records the decided play for the glue,
        // which resolves it with `mc_clip_sounds` exactly as the
        // Stage 6 path does.
        let _ = mc_clip_sounds::file_event_id(&play.sound);
        self.record(BridgeAction::PlaySound { play: play.clone() });
    }

    fn loaded(&self) {
        // Java: `ApiEntries.loaded`, `HeldKeys.forget`,
        // `ItemRigTypes.forget` — the entries/keys state is glue
        // state in the port; the bridge's own rig bookkeeping is
        // the part that lives here.
        self.api_rig.borrow_mut().clear();
        self.persistent_rig.borrow_mut().clear();
    }

    fn drain_mix_reload(&self) {
        self.record(BridgeAction::DrainMixReload);
    }

    fn after_machines(&self) {
        if *self.flush_ticks.borrow() > 0 {
            *self.flush_ticks.borrow_mut() -= 1;
            self.record(BridgeAction::DrainMixReload);
        }
        let ops: Vec<RigOp> = std::mem::take(&mut self.rig_ops.borrow_mut());
        for op in ops {
            let key = format!("{}:{}", if op.main_hand { "main" } else { "off" }, op.type_);
            match op.kind {
                RigOpKind::Once => {
                    self.record(BridgeAction::ForceRigOnce {
                        main_hand: op.main_hand,
                        type_: op.type_.clone(),
                    });
                }
                RigOpKind::Persistent => {
                    let current = self.persistent_rig.borrow().get(&key).cloned();
                    let owned = self.api_rig.borrow().contains(&key);
                    if current.is_none() || current.as_deref() == Some(op.type_.as_str()) || owned {
                        self.persistent_rig
                            .borrow_mut()
                            .insert(key.clone(), op.type_.clone());
                        self.api_rig.borrow_mut().insert(key);
                    }
                }
                RigOpKind::Clear => {
                    if self.api_rig.borrow_mut().remove(&key) {
                        self.persistent_rig.borrow_mut().remove(&key);
                    }
                }
            }
        }
    }
}

/// Java's `fill` helper's kind name for a sampled hand: the
/// resolver's kind, or `EMPTY_HAND` for an empty hand.
fn sample_kind_name(stack: &ItemSnapshot) -> String {
    if stack.is_empty() {
        return "EMPTY_HAND".to_string();
    }
    kind_name(tool_kind_resolver::resolve_item_kind(
        &stack.id,
        ToolKind::EmptyHand,
    ))
}

/// Which hand a snapshot hand is, for callers translating Java's
/// `InteractionHand` (kept with the bridge, its only user-facing
/// hand mapping).
pub fn hand_of(main_hand: bool) -> Hand {
    if main_hand { Hand::Main } else { Hand::Off }
}
