//! The engine aggregate: the manager, the item animation manager, the
//! intent coordinator and all the state machines, ticked together.
//! This is the object the host glue drives — one `tick` per game tick
//! with a `PlayerSnapshot`, one `frame` per render frame — and the
//! object the tests drive with synthetic snapshots.
//!
//! Tick order mirrors the Java wiring: machines read the handler state
//! as of the tick's start (through `EngineCtx`), emit intents, the
//! coordinator arbitrates (highest priority wins, ties go to the later
//! request), and the single winning intent is applied. Equip-override
//! intents are applied immediately, as Java sets them directly.

use super::animation::animation_intent_coordinator::AnimationIntentCoordinator;
use super::animation::data::animation_clip::AnimationClip;
use super::animation::data::mat4::Mat4;
use super::animation::item_animation_manager::ItemAnimationManager;
use super::animation::punchy_animation_manager::{
    ClipRegistry, PendingPlay, PunchyAnimationManager,
};
use super::animation::punchy_third_person_animation_manager::PunchyThirdPersonAnimationManager;
use super::boat::BoatDriver;
use super::replay::ReplayHands;
use super::state::attack_state_machine::AttackStateMachine;
use super::state::boat_rowing_state_machine::BoatRowingStateMachine;
use super::state::bow_state_machine::BowStateMachine;
use super::state::charged_throw_state_machine::ChargedThrowStateMachine;
use super::state::climb_state_machine::ClimbStateMachine;
use super::state::consume_state_machine::ConsumeStateMachine;
use super::state::container_close_animation_state::ContainerCloseAnimationState;
use super::state::crawl_state_machine::CrawlStateMachine;
use super::state::crossbow_state_machine::CrossbowStateMachine;
use super::state::dry_out_state_machine::DryOutStateMachine;
use super::state::falling_state_machine::FallingStateMachine;
use super::state::fire_state_machine::FireStateMachine;
use super::state::hand_equip_state_machine::HandEquipStateMachine;
use super::state::horse_riding_state_machine::HorseRidingStateMachine;
use super::state::idle_pose_state_machine::IdlePoseStateMachine;
use super::state::inspect_state_machine::InspectStateMachine;
use super::state::interface_delay_state::InterfaceDelayState;
use super::state::keyframe_locomotion_state_machine::KeyframeLocomotionStateMachine;
use super::state::mining_state_machine::MiningStateMachine;
use super::state::movement_state_machine::MovementStateMachine;
use super::state::mud_state_machine::MudStateMachine;
use super::state::offhand_visual_state::OffhandVisualState;
use super::state::shield_state_machine::ShieldStateMachine;
use super::state::spear_state_machine::SpearStateMachine;
use super::state::swimming_state_machine::SwimmingStateMachine;
use super::state::trident_state_machine::TridentStateMachine;
use super::state::triggerable_state_machine::TriggerableStateMachine;
use super::state::use_item_state_machine::UseItemStateMachine;
use super::state::wake_up_state_machine::WakeUpStateMachine;
use super::state::walk_on_water_state_machine::WalkOnWaterStateMachine;
use super::state::{EngineCtx, Intent, IntentAction, PlayerSnapshot};
use crate::config::punchy_config::PunchyConfig;
use crate::config::punchy_tuning_config::TuningData;
use std::collections::HashMap;

/// All the per-action machines, in tick order.
#[derive(Default)]
pub struct StateMachines {
    pub interface_delay: InterfaceDelayState,
    pub container_close: ContainerCloseAnimationState,
    pub hand_equip: HandEquipStateMachine,
    pub attack: AttackStateMachine,
    pub mining: MiningStateMachine,
    pub shield: ShieldStateMachine,
    pub bow: BowStateMachine,
    pub crossbow: CrossbowStateMachine,
    pub charged_throw: ChargedThrowStateMachine,
    pub trident: TridentStateMachine,
    pub spear: SpearStateMachine,
    pub consume: ConsumeStateMachine,
    pub use_item: UseItemStateMachine,
    pub inspect: InspectStateMachine,
    pub triggerable: TriggerableStateMachine,
    pub fire: FireStateMachine,
    pub swimming: SwimmingStateMachine,
    pub falling: FallingStateMachine,
    pub climb: ClimbStateMachine,
    pub crawl: CrawlStateMachine,
    pub boat_rowing: BoatRowingStateMachine,
    pub horse_riding: HorseRidingStateMachine,
    pub walk_on_water: WalkOnWaterStateMachine,
    pub dry_out: DryOutStateMachine,
    pub wake_up: WakeUpStateMachine,
    pub mud: MudStateMachine,
    pub movement: MovementStateMachine,
    pub keyframe_locomotion: KeyframeLocomotionStateMachine,
    pub idle: IdlePoseStateMachine,
    pub offhand_visual: OffhandVisualState,
}

/// The whole animation engine.
pub struct PunchyEngine {
    pub manager: PunchyAnimationManager,
    pub items: ItemAnimationManager,
    pub coordinator: AnimationIntentCoordinator,
    pub machines: StateMachines,
    /// Stage 4a: the third-person animation manager (its own clip set
    /// and handler, synced with the first-person handler per tick).
    pub third_person: PunchyThirdPersonAnimationManager,
    /// Stage 4a: the boat driver and its rigs (ticked after the state
    /// machines, as Java's separate driver tick).
    pub boat: BoatDriver,
    /// Stage 4a: the viewed-player replay entry point. Held ready but
    /// not driven: no hook yet supplies a viewed-player snapshot
    /// (that is the Stage 4b render entry — see STAGE4_NOTES.md).
    pub replay: ReplayHands,
    /// Stage 5: the live config (Java's `PunchyConfig`), applied by
    /// the glue at load and whenever the menu saves. Defaults until
    /// then — the same values the earlier stages substituted.
    pub config: PunchyConfig,
    /// Stage 5: the live tuning data (Java's `PunchyTuningConfig`),
    /// consulted by the resolver chain and the replay lookups.
    pub tuning: TuningData,
    /// Engine wall clock in seconds (advanced by ticks and frames);
    /// feeds the inspect sound and the item manager's nanosecond
    /// clock, which Java reads from the system clock.
    wall_seconds: f64,
    last_main_arm: super::state::Arm,
}

impl PunchyEngine {
    pub fn new(clips: HashMap<String, AnimationClip>) -> Self {
        Self::with_animations(clips, HashMap::new())
    }

    /// The engine over both bundled clip sets (Stage 4a: the
    /// third-person set now reaches the third-person manager instead
    /// of being counted and dropped).
    pub fn with_animations(
        first_person: HashMap<String, AnimationClip>,
        third_person: HashMap<String, AnimationClip>,
    ) -> Self {
        Self {
            manager: PunchyAnimationManager::new(ClipRegistry::from_clips(first_person)),
            items: ItemAnimationManager::new(),
            coordinator: AnimationIntentCoordinator::new(),
            machines: StateMachines::default(),
            third_person: PunchyThirdPersonAnimationManager::new(ClipRegistry::from_clips(
                third_person,
            )),
            boat: BoatDriver::new(),
            replay: ReplayHands::new(),
            config: PunchyConfig::default(),
            tuning: TuningData::default(),
            wall_seconds: 0.0,
            last_main_arm: super::state::Arm::Right,
        }
    }

    /// Stage 5: apply a loaded config + tuning pair (the glue calls
    /// this at startup and after every menu save). Every place the
    /// earlier stages substituted a Java default now reads the real
    /// config: the animation speed, the boat driver's enable/blacklist
    /// flags, and — through `EngineCtx` and the replay — the tuning
    /// data the resolver chain consults.
    pub fn apply_config(&mut self, config: PunchyConfig, tuning: TuningData) {
        self.manager.set_animation_speed(config.animation_speed);
        // Stage 6: the inspect sound's volume scale (Java's
        // `PunchyConfig.inspectVolume()`).
        self.manager.inspect_volume = config.inspect_volume_effective();
        self.boat.config_mod_enabled = config.enable_mod;
        self.boat.config_boat_animations_disabled =
            config.disable_boat_first_person_animations || !config.enable_mod;
        self.replay.set_tuning(tuning.clone());
        self.config = config;
        self.tuning = tuning;
    }

    /// Refresh the boat driver's per-hand blacklist flags from the
    /// live config and this tick's snapshot items (Java recomputes
    /// them from the stacks each tick).
    fn sync_boat_config(&mut self, snap: &PlayerSnapshot) {
        // Stage 7: Java's per-tick `ItemAsks.offArmVisible` refresh.
        self.boat.off_arm_visible =
            crate::client::api::item_asks::off_arm_visible(snap, &self.config);
        self.boat.config_hand_blacklisted = [
            self.config
                .is_hand_blacklisted(&snap.main_hand.id, &snap.off_hand.id),
            self.config
                .is_hand_blacklisted(&snap.off_hand.id, &snap.main_hand.id),
        ];
    }

    pub fn wall_seconds(&self) -> f64 {
        self.wall_seconds
    }

    /// One game tick: run the machines over the snapshot and apply the
    /// arbitrated intent.
    pub fn tick(&mut self, snap: &PlayerSnapshot) {
        self.wall_seconds += 1.0 / 20.0;
        self.items.set_now_nanos((self.wall_seconds * 1.0e9) as i64);
        self.last_main_arm = snap.main_arm;
        if !snap.in_world {
            if self.manager.pose_handler.is_playing() {
                self.manager.pose_handler.stop();
            }
            if self.manager.swim_handler.is_playing() {
                self.manager.swim_handler.stop();
            }
            // The boat driver still takes its leave path with no
            // player (Java's driver tick runs and leaves), and the
            // third-person sync blends out against the stopped
            // first-person handler.
            self.sync_boat_config(snap);
            self.boat.tick(snap, &mut self.manager);
            let speed = self.manager.animation_speed;
            self.third_person.tick(&self.manager.pose_handler, speed);
            return;
        }
        self.coordinator.begin_tick();
        let ctx = EngineCtx {
            registry: &self.manager.registry,
            current_clip: self.manager.pose_handler.current_clip_name(),
            current_arm: self.manager.pose_handler.active_arm(),
            playing: self.manager.pose_handler.is_playing(),
            secondary_clip: self.manager.pose_handler.secondary_clip_name(),
            swim_clip: self.manager.swim_handler.current_clip_name(),
            current_time: self.manager.pose_handler.current_time(),
            animation_speed: self.manager.animation_speed,
            tuning: Some(&self.tuning),
        };
        let m = &mut self.machines;
        let iam = &mut self.items;
        let mut intents: Vec<Intent> = Vec::new();
        m.interface_delay.tick(snap);
        m.offhand_visual.tick(snap);
        m.container_close.tick(snap, &ctx, iam, &mut intents);
        m.hand_equip.tick(snap, &ctx, iam, &mut intents);
        m.attack.tick(snap, &ctx, iam, &mut intents);
        m.mining.tick(snap, &ctx, iam, &mut intents);
        m.shield.tick(snap, &ctx, iam, &mut intents);
        m.bow.tick(snap, &ctx, iam, &mut intents);
        m.crossbow.tick(snap, &ctx, iam, &mut intents);
        m.charged_throw.tick(snap, &ctx, iam, &mut intents);
        m.trident.tick(snap, &ctx, iam, &mut intents);
        m.spear.tick(snap, &ctx, iam, &mut intents);
        m.consume.tick(snap, &ctx, iam, &mut intents);
        m.use_item.tick(snap, &ctx, iam, &mut intents);
        m.inspect.tick(snap, &ctx, iam, &mut intents);
        m.triggerable.tick(snap, &ctx, iam, &mut intents);
        m.fire.tick(snap, &ctx, iam, &mut intents);
        m.swimming.tick(snap, &ctx, iam, &mut intents);
        m.falling.tick(snap, &ctx, iam, &mut intents);
        m.climb.tick(snap, &ctx, iam, &mut intents);
        m.crawl.tick(snap, &ctx, iam, &mut intents);
        m.boat_rowing.tick(snap, &ctx, iam, &mut intents);
        m.horse_riding.tick(snap, &ctx, iam, &mut intents);
        m.walk_on_water.tick(snap, &ctx, iam, &mut intents);
        m.dry_out.tick(snap, &ctx, iam, &mut intents);
        m.wake_up.tick(snap, &ctx, iam, &mut intents);
        m.mud.tick(snap, &ctx, iam, &mut intents);
        m.movement.tick(snap, &ctx, iam, &mut intents);
        m.keyframe_locomotion.tick(snap, &ctx, iam, &mut intents);
        if !m.interface_delay.is_delayed() {
            m.idle.tick(snap, &ctx, iam, &mut intents);
        }
        // Equip overrides apply immediately (Java sets them directly);
        // everything else goes through arbitration.
        for intent in intents {
            if let IntentAction::EquipOverride { arm, item_id } = &intent.action {
                self.manager.set_equip_override(*arm, item_id.clone());
                continue;
            }
            self.coordinator.request(intent);
        }
        if let Some(winner) = self.coordinator.flush() {
            self.apply(winner, snap);
        }
        // Java's coordinator flush marks the inspect playback
        // (`InspectSound.flushed`) before the sound scan runs, so
        // the inspect playback's own sounds already scale by the
        // inspect volume on its first tick (Stage 6).
        let playback = self.manager.pose_handler.playback_id();
        self.manager
            .inspect_sound
            .flushed(self.wall_seconds, playback);
        self.manager.update_item_overrides();
        self.manager.update_sound_effects();
        // Stage 4a, after the machines: the boat driver (Java ticks
        // it from its own mixin; it plays the oar clips directly on
        // the swim handler, over whatever the machines put there) and
        // the third-person sync.
        self.sync_boat_config(snap);
        self.boat.tick(snap, &mut self.manager);
        let speed = self.manager.animation_speed;
        self.third_person.tick(&self.manager.pose_handler, speed);
    }

    /// Apply one winning intent to the handlers.
    fn apply(&mut self, intent: Intent, snap: &PlayerSnapshot) {
        match intent.action {
            IntentAction::Play(request) => {
                let Some(clip) = self.manager.registry.get(&request.clip).or_else(|| {
                    request.hand.and_then(|hand| {
                        self.manager
                            .registry
                            .resolve_named_clip(&request.clip, hand, snap.main_arm)
                    })
                }) else {
                    return;
                };
                if let Some(hand) = request.source_hand {
                    self.manager.set_source_hand(hand, snap.main_arm);
                }
                if request.cue_inspect_sound {
                    self.manager.inspect_sound.requested(self.wall_seconds);
                }
                let arm = request
                    .arm
                    .or_else(|| request.hand.map(|hand| hand.arm(snap.main_arm)));
                let handler = if request.swim {
                    &mut self.manager.swim_handler
                } else {
                    &mut self.manager.pose_handler
                };
                if request.secondary {
                    handler.set_secondary_clip_at_time(
                        clip,
                        arm,
                        request.speed,
                        request.start_time,
                    );
                } else {
                    if let Some(looping) = request.looping {
                        handler.set_looping(looping);
                    }
                    handler.set_active_arm(arm);
                    handler.play_at_time(
                        clip,
                        request.speed,
                        request.skip_blend_in,
                        request.hold_on_last_frame,
                        request.start_time,
                    );
                }
            }
            IntentAction::Stop { blend_out } => {
                if blend_out {
                    self.manager.pose_handler.stop_with_blend_out();
                } else {
                    self.manager.pose_handler.stop();
                }
            }
            IntentAction::ClearSecondary => {
                self.manager
                    .pose_handler
                    .clear_secondary_clip_with_blend_out();
            }
            IntentAction::SetSpeed { speed } => {
                self.manager.pose_handler.set_speed_multiplier(speed);
            }
            IntentAction::EquipOverride { arm, item_id } => {
                self.manager.set_equip_override(arm, item_id);
            }
        }
    }

    /// One render frame: advance both handlers by `dt_seconds` and
    /// produce the merged pose matrices (swim handler first, the
    /// primary handler's bones win), keyed by bone name.
    pub fn frame(&mut self, dt_seconds: f32, partial_ticks: f32) -> HashMap<String, Mat4> {
        self.wall_seconds += dt_seconds as f64;
        let speed = self.manager.animation_speed;
        self.manager.swim_handler.tick(dt_seconds, speed);
        self.manager.pose_handler.tick(dt_seconds, speed);
        let mut matrices = self.manager.swim_handler.pose_matrices(partial_ticks);
        for (bone, matrix) in self.manager.pose_handler.pose_matrices(partial_ticks) {
            matrices.insert(bone, matrix);
        }
        matrices
    }

    /// The current clip on the primary handler (debug/tests).
    pub fn current_clip_name(&self) -> Option<&str> {
        self.manager.pose_handler.current_clip_name()
    }

    /// Stage 6: drain the sounds the last tick's scan decided
    /// (tracked plays, untracked model-part plays, and the
    /// stop/forget control pair), for the glue to resolve and play.
    pub fn take_sound_plays(&mut self) -> (Vec<PendingPlay>, Vec<PendingPlay>, (bool, bool)) {
        (
            self.manager.take_pending_plays(),
            self.manager.take_untracked_plays(),
            self.manager.take_sound_control(),
        )
    }

    /// Stage 4a: the third-person handler's pose matrices for this
    /// frame (computed from the TP manager; stored by the glue for
    /// the debug surface — application to the player model is Stage
    /// 4b).
    pub fn third_person_frame(&self, partial_ticks: f32) -> HashMap<String, Mat4> {
        self.third_person.pose_matrices(partial_ticks)
    }

    /// The third-person handler's current clip (debug/tests).
    pub fn third_person_clip_name(&self) -> Option<&str> {
        self.third_person.pose_handler.current_clip_name()
    }

    /// A one-line dump of the engine's current state, for the debug
    /// chat command: current clips, times, and the machines with
    /// something to say.
    pub fn debug_state(&self) -> String {
        let handler = &self.manager.pose_handler;
        let swim = &self.manager.swim_handler;
        format!(
            "clip={} t={:.2} playing={} arm={:?} swim={} equip_main={} equip_off={} mining={:?} shield_hand={:?} bow={} spear_stage={} idle_ticks={:.0}",
            handler.current_clip_name().unwrap_or("-"),
            handler.current_time(),
            handler.is_playing(),
            handler.active_arm(),
            swim.current_clip_name().unwrap_or("-"),
            self.manager
                .equip_override(super::state::Arm::Right)
                .stack
                .as_deref()
                .unwrap_or("-"),
            self.manager
                .equip_override(super::state::Arm::Left)
                .stack
                .as_deref()
                .unwrap_or("-"),
            self.machines.mining.active_clip(),
            self.machines.shield.active_hand(),
            self.machines.bow.is_drawing(),
            self.machines.spear.stage(),
            self.machines.idle.idle_ticks(),
        ) + &format!(
            " tp={} tp_playing={} tp_manual={} boat_holds={}/{} boat_rows={}/{} boat_clip={} boat_stowed={}",
            self.third_person
                .pose_handler
                .current_clip_name()
                .unwrap_or("-"),
            self.third_person.pose_handler.is_playing(),
            self.third_person.manual_clip_name().unwrap_or("-"),
            self.boat.hands().holds(0),
            self.boat.hands().holds(1),
            self.boat.hands().rows(0),
            self.boat.hands().rows(1),
            self.boat.playing_clip_name().unwrap_or("-"),
            self.boat.stowed(),
        )
    }

    /// The main arm of the most recent snapshot (glue convenience).
    pub fn last_main_arm(&self) -> super::state::Arm {
        self.last_main_arm
    }
}
