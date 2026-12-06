//! Port of `punchy.client.api.Hooks`: the package's entry points
//! for the rest of Punchy (the game-facing hooks the engine and
//! render code call), each a thin delegation to the module that
//! owns the behaviour — tick phases to [`engine`], moment inputs
//! to [`moments`](super::moments), entry gates/speeds to the
//! cached gate/expr tables below, arm pose stages to
//! [`arm_poses`](super::arm_poses), and so on.
//!
//! Divergences: Java's `Object` stack/player parameters are the
//! port's snapshot types, its `Matrix4f` is the port's `Mat4`, and
//! its Gson `JsonElement`s are `serde_json::Value` (the gate cache
//! keys on their rendered form, where Java keys on the elements
//! themselves — same equality, different mechanism). The
//! `world_reset` outside-world edge is a `Cell`, as the port is
//! game-thread only.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use serde_json::Value;

use crate::client::animation::data::mat4::Mat4;
use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

use super::arm_poses;
use super::arm_states_ask;
use super::camera_kicks;
use super::clip_remaps;
use super::conditions::{self, Cond};
use super::diagnostics;
use super::engine;
use super::expr;
use super::frames;
use super::gates::Gates;
use super::hand_points;
use super::held_item_looks;
use super::ids;
use super::item_asks;
use super::moments;
use super::movement_scales;
use super::pack_options;
use super::pack_presets;
use super::particle_scripts;
use super::pose_variations;

/// Java's `ENTRY_GATES_LIMIT`.
const ENTRY_GATES_LIMIT: usize = 4096;

thread_local! {
    static ENTRY_GATES: RefCell<HashMap<String, EntryGate>> = RefCell::new(HashMap::new());
    static ENTRY_SPEEDS: RefCell<HashMap<String, Option<expr::Program>>> =
        RefCell::new(HashMap::new());
    static OUTSIDE_WORLD: Cell<bool> = const { Cell::new(true) };
}

/// Java's `Hooks.tickStart`.
pub fn tick_start() {
    engine::tick_start();
}

/// Java's `Hooks.tickEnd`.
pub fn tick_end() {
    engine::tick_end();
}

/// Java's `Hooks.input`: a moment input for a hand
/// (`main_hand` → hand 1, off hand → hand 2).
pub fn input(name: &str, main_hand: bool, value: f64, detail: Option<&str>) -> bool {
    moments::input(name, if main_hand { 1 } else { 2 }, value, detail)
}

/// Java's `Hooks.inputNoHand`.
pub fn input_no_hand(name: &str, value: f64, detail: Option<&str>) -> bool {
    moments::input(name, 0, value, detail)
}

/// Java's `Hooks.reloaded`.
pub fn reloaded(phase: &str) {
    if phase == "loaded" {
        ENTRY_GATES.with(|gates| gates.borrow_mut().clear());
        ENTRY_SPEEDS.with(|speeds| speeds.borrow_mut().clear());
    }
    engine::reloaded(phase);
}

/// Java's `Hooks.worldReset`: fire a world reset the first time
/// the local player is gone (and not again until a player exists).
pub fn world_reset() {
    let outside = !super::api_registry::local_player_present();
    if outside || !OUTSIDE_WORLD.with(|flag| flag.get()) {
        OUTSIDE_WORLD.with(|flag| flag.set(outside));
        engine::reloaded("world_reset");
    }
}

/// Java's `Hooks.settingsChanged`.
pub fn settings_changed() {
    engine::settings_changed();
}

/// Java's `Hooks.playerOffIds`.
pub fn player_off_ids(ids_in: &[String]) {
    ids::player_off(ids_in);
}

/// Java's `Hooks.packOptions`.
pub fn pack_options(compat_texts: &[String]) {
    pack_options::install(compat_texts);
    pose_variations::install(compat_texts);
}

/// Java's `Hooks.sprintScale`.
pub fn sprint_scale() -> f32 {
    movement_scales::factor(1)
}

/// Java's `Hooks.fallScale`.
pub fn fall_scale() -> f32 {
    movement_scales::factor(6)
}

/// Java's `Hooks.flightScale`.
pub fn flight_scale() -> f32 {
    movement_scales::factor(7)
}

/// Java's `Hooks.itemDisplay`.
pub fn item_display(stack: &ItemSnapshot, left_arm: bool) -> Option<String> {
    item_asks::display(stack, left_arm, &crate::current_config())
}

/// Java's `Hooks.keepsUseVisuals`.
pub fn keeps_use_visuals(stack: &ItemSnapshot) -> bool {
    item_asks::keeps_use_visuals(stack, &crate::current_config())
}

/// Java's `Hooks.packPresets` (Java's `List<String[]>` rows are
/// the port's `(name, text)` pairs).
pub fn pack_presets(files: &[(String, String)]) {
    pack_presets::install(files);
}

/// Java's `Hooks.poseVariations`.
pub fn pose_variations_any() -> bool {
    pose_variations::any()
}

/// Java's `Hooks.itemPoseVariation`.
pub fn item_pose_variation(
    stack: &ItemSnapshot,
    kind: &str,
    left_arm: bool,
    pose: &mut [f32],
) -> bool {
    pose_variations::apply(stack, Some(kind), left_arm, false, pose)
}

/// Java's `Hooks.armPoseVariation`.
pub fn arm_pose_variation(
    stack: &ItemSnapshot,
    kind: &str,
    left_arm: bool,
    pose: &mut [f32],
) -> bool {
    pose_variations::apply(stack, Some(kind), left_arm, true, pose)
}

/// Java's `Hooks.modIds`.
pub fn mod_ids() -> Vec<(String, String)> {
    diagnostics::mod_ids()
}

/// Java's `Hooks.debugSection`.
pub fn debug_section() -> String {
    diagnostics::section()
}

/// Java's `Hooks.handlesState`.
pub fn handles_state(raw: &str) -> bool {
    conditions::handles(raw)
}

/// Java's `Hooks.state` (the port's condition test takes the
/// current facts explicitly).
pub fn state(raw: &str, facts: &conditions::Facts) -> bool {
    conditions::test_with(raw, facts)
}

/// Java's `Hooks.movementState`.
pub fn movement_state(player: &PlayerSnapshot, state: &str) -> Option<bool> {
    item_asks::movement_state(player, state, &crate::current_config())
}

/// Java's `Hooks.unknownKind`.
pub fn unknown_kind(name: &str) {
    item_asks::unknown_kind(name);
}

/// Java's `Hooks.choosing`.
pub fn choosing(stack: &ItemSnapshot, main_hand: bool) {
    conditions::choosing(stack, if main_hand { 1 } else { 2 });
}

/// Java's `Hooks.doneChoosing`.
pub fn done_choosing() {
    conditions::done_choosing();
}

/// Java's `Hooks.entryAllows`: an entry's when/unless/requiresMods
/// gate, cached per distinct triple (the cache clears wholesale
/// at 4096 entries, as Java's does).
pub fn entry_allows(
    when: Option<&Value>,
    unless: Option<&Value>,
    requires_mods: Option<&Value>,
    facts: &conditions::Facts,
) -> bool {
    if when.is_none() && unless.is_none() && requires_mods.is_none() {
        return true;
    }
    let key = gate_key(when, unless, requires_mods);
    ENTRY_GATES.with(|gates| {
        let mut gates = gates.borrow_mut();
        if !gates.contains_key(&key) {
            if gates.len() >= ENTRY_GATES_LIMIT {
                gates.clear();
            }
            gates.insert(key.clone(), EntryGate::new(when, unless, requires_mods));
        }
        gates.get_mut(&key).is_some_and(|gate| gate.allows(facts))
    })
}

/// Java's `Hooks.entrySpeed`: compile (and cache) an entry's speed
/// expression; the evaluated value clamps to [0.05, 10], and a
/// missing/uncompilable speed is 1.
pub fn entry_speed(speed: Option<&Value>) -> f32 {
    let Some(text) = speed.and_then(Value::as_str) else {
        return 1.0;
    };
    let program = ENTRY_SPEEDS.with(|speeds| {
        let mut speeds = speeds.borrow_mut();
        if !speeds.contains_key(text) {
            if speeds.len() >= ENTRY_GATES_LIMIT {
                speeds.clear();
            }
            speeds.insert(text.to_string(), expr::compile(text));
        }
        speeds.get(text).cloned().unwrap_or(None)
    });
    match program {
        None => 1.0,
        Some(program) => (program.eval0() as f32).clamp(0.05, 10.0),
    }
}

/// Java's `Hooks.frame`: run the frame listeners of the phase
/// (the port's `frames::run` takes the phase's registrations and
/// the arm-poses frame call explicitly; registrations it reports
/// dropped are dropped from their kind, as Java's frame loop
/// drops throwing listeners).
pub fn frame(start: bool, partial_tick: f32) {
    frames::run(start, partial_tick);
}

/// Java's `Hooks.handProjection`.
pub fn hand_projection(projection: &Mat4) {
    hand_points::set_hand(projection);
}

/// Java's `Hooks.worldProjection`.
pub fn world_projection(view: &Mat4, projection: &Mat4) {
    hand_points::set_world(view, projection);
}

/// Java's `Hooks.handPass(pose)`.
pub fn hand_pass(pose: &Mat4) {
    arm_poses::hand_pass(Some(*pose), None);
}

/// Java's `Hooks.handPass(pose, modelView)`.
pub fn hand_pass_with_model_view(pose: &Mat4, model_view: &Mat4) {
    arm_poses::hand_pass(Some(*pose), Some(*model_view));
}

/// Java's `Hooks.armRoot`.
pub fn arm_root(
    player: &PlayerSnapshot,
    left_arm: bool,
    partial_tick: f32,
    root_world: &Mat4,
) -> Option<Mat4> {
    Some(arm_poses::root(player, left_arm, partial_tick, *root_world))
}

/// Java's `Hooks.armFinal`.
pub fn arm_final(player: &PlayerSnapshot, left_arm: bool, world: &mut Mat4) {
    arm_poses::final_stage(player, left_arm, world);
}

/// Java's `Hooks.armShown`.
pub fn arm_shown(left_arm: bool) {
    arm_poses::arm_shown(left_arm);
}

/// Java's `Hooks.itemRoot`.
pub fn item_root(left_arm: bool, pose: Mat4) {
    arm_poses::item_root(left_arm, Some(pose));
}

/// Java's `Hooks.armBurn`.
pub fn arm_burn(player: &PlayerSnapshot, left_arm: bool) -> f32 {
    arm_states_ask::burn(player, left_arm)
}

/// Java's `Hooks.armMud`.
pub fn arm_mud(player: &PlayerSnapshot, left_arm: bool) -> i32 {
    arm_states_ask::mud(player, left_arm)
}

/// Java's `Hooks.armFrost`.
pub fn arm_frost(player: &PlayerSnapshot) -> f32 {
    arm_states_ask::frost(player)
}

/// Java's `Hooks.hotItem`.
pub fn hot_item(stack: &ItemSnapshot) -> bool {
    arm_states_ask::hot_item(stack)
}

/// Java's `Hooks.particleBursts`.
pub fn particle_bursts(left_arm: bool, own: Vec<String>) -> Vec<String> {
    particle_scripts::with_bursts(left_arm, own)
}

/// Java's `Hooks.played`.
pub fn played(name: &str, hand: i32, value: f64) {
    moments::played(name, hand, value);
}

/// Java's `Hooks.heldLook`.
pub fn held_look(
    player: &PlayerSnapshot,
    left_arm: bool,
    drawn: &ItemSnapshot,
) -> Option<ItemSnapshot> {
    held_item_looks::apply(player, left_arm, drawn, &crate::current_config())
}

/// Java's `Hooks.remapClip` (the port's remap pass reads the
/// registrations and the built-in-support flag itself).
pub fn remap_clip(name: &str) -> Option<String> {
    clip_remaps::target(name)
}

/// Java's `Hooks.remapWasHanded`.
pub fn remap_was_handed() -> bool {
    clip_remaps::was_handed()
}

/// Java's `Hooks.gateKey`: the cache key for a gate triple (the
/// port renders the JSON values, Java concatenates the elements —
/// the same distinctions result).
pub fn gate_key(
    when: Option<&Value>,
    unless: Option<&Value>,
    requires_mods: Option<&Value>,
) -> String {
    if when.is_none() && unless.is_none() && requires_mods.is_none() {
        return String::new();
    }
    format!(
        "|when:{}|unless:{}|mods:{}",
        when.map(Value::to_string).unwrap_or_default(),
        unless.map(Value::to_string).unwrap_or_default(),
        requires_mods.map(Value::to_string).unwrap_or_default()
    )
}

/// Java's `Hooks.modsPresent`.
pub fn mods_present(requires_mods: Option<&Value>) -> bool {
    requires_mods.is_none() || Gates::mods_present(requires_mods)
}

/// Java's `Hooks.kickSample`.
pub fn kick_sample(out: &mut [f32; 6]) -> bool {
    camera_kicks::sample(out)
}

/// Java's `Hooks.kicksActive`.
pub fn kicks_active() -> bool {
    camera_kicks::active()
}

/// Java's `Hooks.cameraStrength`.
pub fn camera_strength() -> f32 {
    camera_kicks::strength()
}

/// Java's `Hooks.EntryGate`: a cached when/unless/mods gate.
struct EntryGate {
    when: Option<Cond>,
    unless: Option<Cond>,
    mods: bool,
}

impl EntryGate {
    fn new(when: Option<&Value>, unless: Option<&Value>, requires_mods: Option<&Value>) -> Self {
        Self {
            when: when.map(|when| conditions::from_json(when, "an entry's when")),
            unless: unless.map(|unless| conditions::from_json(unless, "an entry's unless")),
            mods: requires_mods.is_none() || Gates::mods_present(requires_mods),
        }
    }

    fn allows(&mut self, facts: &conditions::Facts) -> bool {
        self.mods
            && self.when.as_ref().is_none_or(|when| when.test_with(facts))
            && self
                .unless
                .as_ref()
                .is_none_or(|unless| !unless.test_with(facts))
    }
}
