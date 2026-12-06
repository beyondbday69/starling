//! Port of `punchy.compat.SpatialGuiCompat`: while a
//! container screen is shown through the Spatial GUI's
//! first-person mode, Punchy choreographs the main hand
//! around it — `hand_out` swaps the held item for the
//! cursor's stack, `hand_in` brings the hand back, clicks and
//! drags on slots replay the spatial-GUI punch clip, and
//! closing the screen runs the pair in reverse.
//!
//! Horizon has its own Spatial GUI (the `spatial_gui` native
//! mod), so the target exists here; what does not exist is
//! the Java mod's class surface. The two reflective parts of
//! the Java class therefore map to integrator inputs:
//! `activeScreen` (reflecting into SpatialGUI's renderer to
//! learn which screen it hooked, and whether its effective
//! first-person mode is on) is supplied per tick as
//! [`Frame::active_screen`], and `enableFirstPersonSettings`
//! (writing the Java mod's AutoConfig fields) has no
//! counterpart — the host Spatial GUI's own settings are the
//! integrator's to set. Everything else — the opening/closing
//! phase machine, the cursor-stack transfer timing, the punch
//! retrigger rules, the tuning profiles — is Punchy-side
//! logic, ported as-is.
//!
//! Clip playback goes through the [`Clips`] seam (Java's
//! `PunchyAnimationManager.POSE_HANDLER` calls and the two
//! clip resolvers). Clips are identified by name, the
//! identity Java compares by reference.
//!
//! One Java wart, kept visible: `tick`'s decompiled source
//! shadows the handled-screen field with its local of the
//! same name; the reading implemented here is the one the
//! rest of the class (`onScreenChange`, `beginClose`)
//! implies — with no active spatial screen, a handled screen
//! closes (or resets outright when another GUI screen has
//! taken over).

use crate::client::state::snapshot::{Arm, ItemSnapshot};
use crate::config::punchy_tuning_config::Pose;
use serde_json::Value;

const ITEM_TRANSFER_TICKS: i32 = 4;
const INTERACTION_WINDOW_NANOS: u64 = 2_000_000_000;
const MIN_RETRIGGER_PROGRESS_SECONDS: f32 = 0.27;
const RETRIGGER_BLEND_SECONDS: f32 = 0.08;
const FAST_TRIGGER_WINDOW_TICKS: i64 = 4;

/// The pose-handler seam (see the module note).
pub trait Clips {
    /// `PunchyAnimationManager.resolveHandedClip(name, client,
    /// MAIN_HAND)`.
    fn resolve_handed_clip(&mut self, name: &str) -> Option<String>;
    /// `CustomAnimationResolver.resolveSpatialGuiCompatClip`.
    fn resolve_spatial_gui_clip(&mut self) -> Option<String>;
    /// `POSE_HANDLER.isPlaying()`.
    fn is_playing(&mut self) -> bool;
    /// `POSE_HANDLER.getCurrentClip()`, by name.
    fn current_clip(&mut self) -> Option<String>;
    /// `POSE_HANDLER.getCurrentTime()`.
    fn current_time(&mut self) -> f32;
    /// `clip.getLength()`.
    fn clip_length(&mut self, clip: &str) -> f32;
    /// `PunchyAnimationManager.clipSpeedMultiplier(clip)`.
    fn clip_speed_multiplier(&mut self, clip: &str) -> f32;
    /// `POSE_HANDLER.setActiveArm(arm)`.
    fn set_active_arm(&mut self, arm: Arm);
    /// `POSE_HANDLER.setLooping(looping)`.
    fn set_looping(&mut self, looping: bool);
    /// `POSE_HANDLER.setBlendInDurationNext(seconds)`.
    fn set_blend_in_duration_next(&mut self, seconds: f32);
    /// `POSE_HANDLER.play(clip, speed, seamless, false)`.
    fn play(&mut self, clip: &str, speed: f32, seamless: bool);
    /// `POSE_HANDLER.playWithBlendFromCurrentDynamic(clip,
    /// speed, false)`.
    fn play_blend_from_current(&mut self, clip: &str, speed: f32);
    /// `POSE_HANDLER.requestStopAfterCurrent()`.
    fn request_stop_after_current(&mut self);
}

/// The player facts one call needs (Java reads them off the
/// local player).
#[derive(Clone, Copy)]
pub struct PlayerView<'a> {
    pub main_hand: &'a ItemSnapshot,
    pub main_arm: Arm,
}

/// A screen the Spatial GUI is presenting in first person
/// (Java's `activeScreen` result).
#[derive(Clone, Debug)]
pub struct ScreenState {
    /// The screen's identity (Java compares screen objects).
    pub token: u64,
    /// The screen is the inventory or the creative inventory
    /// (Java's `InventoryScreen` / `CreativeModeInventoryScreen`
    /// test — those skip the recent-interaction opening).
    pub inventory_like: bool,
    /// The menu's carried stack (Java's
    /// `AbstractContainerMenu.getCarried`).
    pub carried: ItemSnapshot,
}

/// One tick's inputs (Java's `tick(Minecraft)` reads).
pub struct Frame<'a> {
    pub player: Option<PlayerView<'a>>,
    pub active_screen: Option<ScreenState>,
    /// Any GUI screen is open (Java's `client.gui.screen() !=
    /// null` in the closing path).
    pub any_gui_screen_open: bool,
    /// The caller's monotonic clock (Java's
    /// `System.nanoTime`).
    pub now_nanos: u64,
}

/// Java's `ContainerInput`, reduced to the one case the class
/// branches on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorInput {
    QuickCraft,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum OpeningPhase {
    #[default]
    None,
    Interaction,
    HandOut,
    HandIn,
    Ready,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ClosingPhase {
    #[default]
    None,
    HandOut,
    HandIn,
}

/// The compat state machine (Java's statics, as one object
/// the integrator ticks).
#[derive(Clone, Debug, Default)]
pub struct SpatialGuiCompat {
    screen: Option<u64>,
    visual_stack: ItemSnapshot,
    pending_stack: ItemSnapshot,
    transfer_ticks: i32,
    deferred_opening_punch: bool,
    client_tick: i64,
    last_punch_tick: i64,
    last_punch_request_tick: i64,
    opening_phase: OpeningPhase,
    opening_interaction: Option<String>,
    opening_hand_out: Option<String>,
    opening_hand_in: Option<String>,
    closing_phase: ClosingPhase,
    closing_hand_out: Option<String>,
    closing_hand_in: Option<String>,
    recent_interaction: Option<String>,
    recent_interaction_at: u64,
    opened: bool,
}

impl SpatialGuiCompat {
    pub fn new() -> Self {
        Self {
            transfer_ticks: -1,
            last_punch_tick: -1,
            last_punch_request_tick: -1,
            ..Self::default()
        }
    }

    /// Java's `SpatialGuiCompat.tick`.
    pub fn tick(&mut self, clips: &mut impl Clips, frame: Frame<'_>) {
        let config = crate::current_config();
        if !(config.enable_mod && config.spatial_gui_compat) {
            self.reset();
            return;
        }
        let Some(player) = frame.player else {
            self.reset();
            return;
        };
        match frame.active_screen {
            None => {
                if self.screen.is_some() {
                    if frame.any_gui_screen_open {
                        self.reset();
                        return;
                    }
                    self.begin_close(clips, player);
                }
                if self.closing_phase == ClosingPhase::HandOut
                    && !is_running(clips, self.closing_hand_out.as_deref())
                {
                    self.visual_stack = player.main_hand.clone();
                    self.closing_hand_in = clips.resolve_handed_clip("hand_in");
                    self.closing_phase = ClosingPhase::HandIn;
                    self.play(clips, player, self.closing_hand_in.clone());
                }
                if self.closing_phase == ClosingPhase::HandIn
                    && !is_running(clips, self.closing_hand_in.as_deref())
                {
                    self.reset();
                }
            }
            Some(screen) => {
                if self.screen != Some(screen.token) {
                    // Java's reset() leaves the recent-interaction
                    // fields alone; they are read below.
                    let recent = self.recent_interaction.clone();
                    let recent_at = self.recent_interaction_at;
                    self.reset();
                    self.screen = Some(screen.token);
                    self.opened = true;
                    self.visual_stack = player.main_hand.clone();
                    if !screen.inventory_like
                        && recent.is_some()
                        && frame.now_nanos.wrapping_sub(recent_at) <= INTERACTION_WINDOW_NANOS
                        && is_running(clips, recent.as_deref())
                    {
                        self.opening_interaction = recent;
                        self.opening_phase = OpeningPhase::Interaction;
                        clips.request_stop_after_current();
                    } else {
                        self.start_hand_out(clips, player, Some(&screen.carried));
                    }
                    self.recent_interaction = None;
                }
                if self.opening_phase == OpeningPhase::Interaction
                    && !is_running(clips, self.opening_interaction.as_deref())
                {
                    self.start_hand_out(clips, player, Some(&screen.carried));
                }
                if self.opening_phase == OpeningPhase::HandOut
                    && !is_running(clips, self.opening_hand_out.as_deref())
                {
                    self.visual_stack = ItemSnapshot::default();
                    self.opening_phase = OpeningPhase::HandIn;
                    self.opening_hand_in = clips.resolve_handed_clip("hand_in");
                    self.play(clips, player, self.opening_hand_in.clone());
                }
                if self.opening_phase == OpeningPhase::HandIn
                    && !is_running(clips, self.opening_hand_in.as_deref())
                {
                    self.finish_opening(clips, player, Some(&screen.carried));
                }
                self.client_tick += 1;
                if self.transfer_ticks > 0 {
                    self.transfer_ticks -= 1;
                    if self.transfer_ticks == 0 {
                        self.transfer_ticks = -1;
                        self.visual_stack = std::mem::take(&mut self.pending_stack);
                    }
                }
                self.sync_visual_with_cursor(&screen);
            }
        }
    }

    /// Java's `SpatialGuiCompat.onCursorChanged`. `matches`
    /// is Java's `ItemStack.matches` — the snapshot carries no
    /// components, so it reduces to item + count here.
    #[allow(clippy::too_many_arguments)]
    pub fn on_cursor_changed(
        &mut self,
        clips: &mut impl Clips,
        container: u64,
        slot_present: bool,
        before: &ItemSnapshot,
        after: &ItemSnapshot,
        input: CursorInput,
        player: Option<PlayerView<'_>>,
    ) {
        if Some(container) != self.screen || !self.opened {
            return;
        }
        let Some(player) = player else { return };
        let changed = !matches(before, after);
        if self.opening_phase == OpeningPhase::Ready {
            if input == CursorInput::QuickCraft {
                if changed {
                    self.transfer_ticks = -1;
                    self.pending_stack = ItemSnapshot::default();
                    self.visual_stack = after.clone();
                }
            } else if slot_present || changed {
                if changed {
                    self.pending_stack = after.clone();
                    self.transfer_ticks = ITEM_TRANSFER_TICKS;
                }
                self.play_punch(clips, player.main_arm);
            }
        } else if slot_present || changed {
            self.deferred_opening_punch = true;
        }
    }

    /// Java's `SpatialGuiCompat.onDragSlotAdded`.
    pub fn on_drag_slot_added(
        &mut self,
        clips: &mut impl Clips,
        container: u64,
        carried: &ItemSnapshot,
        player: Option<PlayerView<'_>>,
    ) {
        if Some(container) != self.screen
            || self.opening_phase != OpeningPhase::Ready
            || carried.is_empty()
        {
            return;
        }
        let Some(player) = player else { return };
        self.transfer_ticks = -1;
        self.pending_stack = ItemSnapshot::default();
        self.visual_stack = carried.clone();
        self.play_punch(clips, player.main_arm);
    }

    /// Java's `SpatialGuiCompat.onTabClicked`.
    pub fn on_tab_clicked(
        &mut self,
        clips: &mut impl Clips,
        container: u64,
        player: Option<PlayerView<'_>>,
    ) {
        if Some(container) != self.screen || !self.opened {
            return;
        }
        if self.opening_phase != OpeningPhase::Ready {
            return;
        }
        let Some(player) = player else { return };
        self.play_punch(clips, player.main_arm);
    }

    /// Java's `SpatialGuiCompat.onInterfaceControlClicked`:
    /// `gui_token` is the screen the GUI currently shows.
    pub fn on_interface_control_clicked(
        &mut self,
        clips: &mut impl Clips,
        gui_token: Option<u64>,
        player: Option<PlayerView<'_>>,
    ) {
        if self.screen.is_none()
            || !self.opened
            || self.opening_phase != OpeningPhase::Ready
            || gui_token != self.screen
        {
            return;
        }
        let Some(player) = player else { return };
        self.play_punch(clips, player.main_arm);
    }

    /// Java's `SpatialGuiCompat.isHandlingScreen`.
    pub fn is_handling_screen(&self, gui_token: Option<u64>) -> bool {
        self.opened
            && self.screen.is_some()
            && gui_token == self.screen
            && crate::current_config().spatial_gui_compat
    }

    /// Java's `SpatialGuiCompat.suppressMainHandEquip`.
    pub fn suppress_main_hand_equip(
        &self,
        gui_token: Option<u64>,
        active_screen_present: bool,
        player_present: bool,
    ) -> bool {
        let config = crate::current_config();
        player_present
            && config.enable_mod
            && config.spatial_gui_compat
            && (self.is_handling_screen(gui_token) || active_screen_present)
    }

    /// Java's `SpatialGuiCompat.onScreenChange`: the GUI is
    /// moving to `next` (None = no screen); a close begins
    /// when the screen going away is the handled one and the
    /// GUI still shows it.
    pub fn on_screen_change(
        &mut self,
        clips: &mut impl Clips,
        next_present: bool,
        gui_token: Option<u64>,
        player: Option<PlayerView<'_>>,
    ) {
        if next_present {
            return;
        }
        let Some(player) = player else { return };
        let config = crate::current_config();
        if self.screen.is_some()
            && gui_token == self.screen
            && config.enable_mod
            && config.spatial_gui_compat
        {
            self.begin_close(clips, player);
        }
    }

    /// Java's `SpatialGuiCompat.renderStack`: the stack the
    /// hand should show for this arm, if the compat overrides
    /// it. `held_preview` is `HeldPreview.stackFor`'s answer,
    /// which wins when present, as in Java.
    pub fn render_stack(
        &self,
        held_preview: Option<ItemSnapshot>,
        is_local_player: bool,
        arm: Arm,
        main_arm: Arm,
        gui_token: Option<u64>,
    ) -> Option<ItemSnapshot> {
        if held_preview.is_some() {
            return held_preview;
        }
        let show = crate::current_config().spatial_gui_compat
            && self.opened
            && is_local_player
            && arm == main_arm
            && (self.closing_phase != ClosingPhase::None || gui_token == self.screen)
            && (self.closing_phase == ClosingPhase::None || gui_token.is_none());
        show.then(|| self.visual_stack.clone())
    }

    /// Java's `SpatialGuiCompat.armProfile`: the spatial-GUI
    /// arm tuning for this arm, with the offsets taken from
    /// the profile currently in force (Java copies `offX/Y/Z`
    /// over). Poses stay tuning values, as everywhere in this
    /// port's tuning system.
    pub fn arm_profile(
        &self,
        is_local_player: bool,
        arm: Arm,
        main_arm: Arm,
        gui_token: Option<u64>,
        current: Option<&Pose>,
    ) -> Option<Pose> {
        if !self.is_tuning_active(is_local_player, arm, main_arm, gui_token) {
            return None;
        }
        let tuning = crate::current_tuning();
        let entry = tuning.spatial_gui_compat.as_ref()?;
        let mut profile = side_pose(entry.arm_transforms.as_ref()?, arm)?;
        if let Some(current) = current {
            for key in ["offX", "offY", "offZ"] {
                if let Some(value) = current.get(key) {
                    profile.insert(key.to_string(), value.clone());
                }
            }
        }
        Some(profile)
    }

    /// Java's `SpatialGuiCompat.itemProfile`: the spatial-GUI
    /// item tuning for this arm.
    pub fn item_profile(
        &self,
        is_local_player: bool,
        arm: Arm,
        main_arm: Arm,
        gui_token: Option<u64>,
    ) -> Option<Pose> {
        if !self.is_tuning_active(is_local_player, arm, main_arm, gui_token) {
            return None;
        }
        let tuning = crate::current_tuning();
        let entry = tuning.spatial_gui_compat.as_ref()?;
        side_pose(entry.transforms.as_ref()?, arm)
    }

    /// Java's `SpatialGuiCompat.reset` (which leaves the
    /// recent-interaction fields alone — only `resetSession`
    /// clears those).
    pub fn reset(&mut self) {
        let recent = self.recent_interaction.take();
        let recent_at = self.recent_interaction_at;
        *self = Self::new();
        self.recent_interaction = recent;
        self.recent_interaction_at = recent_at;
    }

    /// Java's `SpatialGuiCompat.resetSession`.
    pub fn reset_session(&mut self) {
        self.reset();
        self.recent_interaction = None;
    }

    /// Java's `SpatialGuiCompat.recordInteraction`: remember
    /// the clip a just-finished interaction played, so a
    /// container opened right after it can open *through*
    /// that clip instead of the plain hand-out.
    pub fn record_interaction(
        &mut self,
        clip: Option<String>,
        now_nanos: u64,
        player_present: bool,
    ) {
        if player_present && clip.is_some() && crate::current_config().spatial_gui_compat {
            self.recent_interaction = clip;
            self.recent_interaction_at = now_nanos;
        }
    }

    fn is_tuning_active(
        &self,
        is_local_player: bool,
        arm: Arm,
        main_arm: Arm,
        gui_token: Option<u64>,
    ) -> bool {
        if !is_local_player || arm != main_arm {
            return false;
        }
        if !crate::current_config().spatial_gui_compat {
            return false;
        }
        (self.is_handling_screen(gui_token)
            && matches!(
                self.opening_phase,
                OpeningPhase::HandIn | OpeningPhase::Ready
            ))
            || (self.closing_phase == ClosingPhase::HandOut && gui_token.is_none())
    }

    fn begin_close(&mut self, clips: &mut impl Clips, player: PlayerView<'_>) {
        if player.main_hand.is_empty() {
            self.reset();
            return;
        }
        self.screen = None;
        self.opening_phase = OpeningPhase::None;
        self.transfer_ticks = -1;
        self.pending_stack = ItemSnapshot::default();
        self.last_punch_request_tick = -1;
        self.visual_stack = ItemSnapshot::default();
        self.closing_hand_out = clips.resolve_handed_clip("hand_out");
        self.closing_phase = ClosingPhase::HandOut;
        self.play(clips, player, self.closing_hand_out.clone());
    }

    /// Java's `startHandOut`. `carried` is the handled
    /// screen's carried stack when it is a container screen
    /// (the only kind `finishOpening` reads it from).
    fn start_hand_out(
        &mut self,
        clips: &mut impl Clips,
        player: PlayerView<'_>,
        carried: Option<&ItemSnapshot>,
    ) {
        self.opening_interaction = None;
        if self.visual_stack.is_empty() {
            self.finish_opening(clips, player, carried);
        } else {
            self.opening_hand_out = clips.resolve_handed_clip("hand_out");
            self.opening_phase = OpeningPhase::HandOut;
            self.play(clips, player, self.opening_hand_out.clone());
        }
    }

    fn finish_opening(
        &mut self,
        clips: &mut impl Clips,
        player: PlayerView<'_>,
        carried: Option<&ItemSnapshot>,
    ) {
        self.opening_phase = OpeningPhase::Ready;
        if self.deferred_opening_punch {
            self.deferred_opening_punch = false;
            self.play_punch(clips, player.main_arm);
            if let Some(carried) = carried {
                self.pending_stack = carried.clone();
                self.transfer_ticks = ITEM_TRANSFER_TICKS;
            }
        } else if let Some(carried) = carried {
            self.sync_visual_with_carried(carried);
        }
    }

    fn sync_visual_with_cursor(&mut self, screen: &ScreenState) {
        self.sync_visual_with_carried(&screen.carried);
    }

    fn sync_visual_with_carried(&mut self, carried: &ItemSnapshot) {
        if self.opening_phase == OpeningPhase::Ready && self.transfer_ticks < 0 {
            if !matches(&self.visual_stack, carried) {
                self.visual_stack = carried.clone();
            }
        }
    }

    fn play_punch(&mut self, clips: &mut impl Clips, main_arm: Arm) {
        if self.opening_phase != OpeningPhase::Ready {
            return;
        }
        if self.last_punch_request_tick == self.client_tick {
            return;
        }
        self.last_punch_request_tick = self.client_tick;
        let Some(clip) = clips.resolve_spatial_gui_clip() else {
            return;
        };
        let playing_same =
            clips.is_playing() && clips.current_clip().as_deref() == Some(clip.as_str());
        if playing_same
            && clips.current_time()
                < MIN_RETRIGGER_PROGRESS_SECONDS.min(clips.clip_length(&clip) * 0.3)
        {
            return;
        }
        let speed = clips.clip_speed_multiplier(&clip);
        let fast = self.last_punch_tick >= 0
            && self.client_tick - self.last_punch_tick <= FAST_TRIGGER_WINDOW_TICKS;
        clips.set_active_arm(main_arm);
        clips.set_looping(false);
        if playing_same {
            clips.set_blend_in_duration_next(RETRIGGER_BLEND_SECONDS);
            clips.play_blend_from_current(&clip, speed);
        } else {
            clips.play(&clip, speed, fast);
        }
        self.last_punch_tick = self.client_tick;
    }

    /// Java's `play(client, clip)` helper.
    fn play(&mut self, clips: &mut impl Clips, player: PlayerView<'_>, clip: Option<String>) {
        if let Some(clip) = clip {
            clips.set_active_arm(player.main_arm);
            clips.set_looping(false);
            let speed = clips.clip_speed_multiplier(&clip);
            clips.play(&clip, speed, true);
        }
    }
}

/// Java's `SpatialGuiCompat.isRunning`.
fn is_running(clips: &mut impl Clips, clip: Option<&str>) -> bool {
    let Some(clip) = clip else { return false };
    clips.is_playing()
        && clips.current_clip().as_deref() == Some(clip)
        && clips.current_time() < clips.clip_length(clip)
}

/// The snapshot's `ItemStack.matches` (item + count; the
/// snapshot carries no components to compare).
fn matches(a: &ItemSnapshot, b: &ItemSnapshot) -> bool {
    a.id == b.id && a.count == b.count
}

/// One side's pose out of a tuning side set (Java's
/// `armTransforms.left` / `.right`).
fn side_pose(side_set: &crate::config::punchy_tuning_config::SideSet, arm: Arm) -> Option<Pose> {
    let key = match arm {
        Arm::Left => "left",
        Arm::Right => "right",
    };
    side_set
        .get(key)
        .and_then(Value::as_object)
        .map(|obj| obj.clone().into_iter().collect())
}
