//! Port of `punchy.client.api.ApiV3`: the version-3 API surface
//! the public `PunchyApi` statics delegate to — feature queries,
//! priorities/budgets, clip catalog answers through the engine
//! bridge, and one registration function per registry, each a thin
//! route to [`api_registry::add`] or the owning sibling module.
//!
//! Divergences from Java:
//! - `setting()` reads Punchy's settings through reflection on
//!   the menu package in Java; the port's settings reader is an
//!   installable hook ([`set_setting_reader`]) the menu glue
//!   supplies, returning `serde_json::Value` for Java's `Object`.
//! - Java's argument validation throws (`NullPointerException` /
//!   `IllegalArgumentException`); the port panics with the same
//!   messages, which the API's call sites treat identically.
//! - Java's `Object` stack parameters are `ItemSnapshot`s, and
//!   `state()`'s return is the clip-events module's `State` trait
//!   object, as in the port's contract.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value;

use crate::api::punchy_api::{
    ArmCondition, ArmDrawHandler, ArmFlameLook, ArmOverlayLook, ArmPoseModifier, ArmStateLook,
    ArmTextureLook, AttackRules, ClipDriver, ClipFilter, ClipListener, ClipRemap, ClipRequest,
    ClipSpeedLook, EquipRules, ExternalArmPose, FrameListener, HeldItemLook, ItemDisplayLook,
    ItemDrawHandler, ItemKindLook, ItemPoseModifier, ItemRoleLook, ItemValue, LayerLook,
    MomentListener, MovementScale, MovementStateLook, OffArmLook, PoseTarget, ReloadListener,
    SoundRoute, State,
};
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use crate::client::menu::api::content_builder::ContentBuilder;
use crate::client::state::snapshot::ItemSnapshot;

use super::api_registry;
use super::arm_poses;
use super::camera_kicks;
use super::clip_events;
use super::compat_data;
use super::conditions;
use super::diagnostics;
use super::editor_targets;
use super::engine;
use super::features;
use super::hand_points;
use super::ids;
use super::kinds::{self, BooleanSupplier, DoubleSupplier, ItemPredicate, Runnable};
use super::menu_rows::MenuRows;
use super::moments;
use super::pack_options;
use super::particle_scripts;
use super::rule_files;
use super::setting_restrictions;
use super::variables;

thread_local! {
    static SETTING_READER: RefCell<Option<Rc<dyn Fn(&str) -> Option<Value>>>> =
        const { RefCell::new(None) };
    static SETTING_MISSING: RefCell<bool> = const { RefCell::new(false) };
    static PUSHED_CONDITIONS: RefCell<std::collections::HashMap<String, bool>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Install the settings reader behind [`setting`] (Java reflects
/// on the menu package's `ApiSettings.read`).
pub fn set_setting_reader(reader: Option<Rc<dyn Fn(&str) -> Option<Value>>>) {
    SETTING_READER.with(|slot| *slot.borrow_mut() = reader);
}

/// Java's `ApiV3.supports`.
pub fn supports(feature: &str) -> bool {
    features::supports(feature)
}

/// Java's `ApiV3.priority`.
pub fn priority(id: &str, priority: i32) {
    if api_registry::accepted(id) {
        ids::priority(id, priority);
    }
}

/// Java's `ApiV3.registrations`.
pub fn registrations(id_or_null: Option<&str>) -> Vec<String> {
    diagnostics::registrations(id_or_null)
}

/// Java's `ApiV3.debugInfo` (the public surface's line supplier
/// returns a `String`; diagnostics' returns `Option<String>`,
/// Java's nullable — the wrap is the join).
pub fn debug_info(id: &str, lines: crate::api::punchy_api::StringFn) {
    if api_registry::accepted(id) {
        diagnostics::debug_info(id, Some(Rc::new(move || Some(lines()))));
    }
}

/// Java's `ApiV3.budget`.
pub fn budget(id: &str, micros_per_call: i32) {
    if api_registry::accepted(id) {
        ids::budget(id, micros_per_call);
    }
}

/// Java's `ApiV3.handOwner`: the bridge's answer, or `off` when
/// there is no bridge, Punchy is not running, or the bridge fails.
pub fn hand_owner(main_hand: bool) -> String {
    let bridge = engine::bridge();
    match bridge {
        Some(bridge) if engine::running() => {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                bridge.hand_owner(main_hand)
            })) {
                Ok(owner) => owner,
                Err(_) => "off".to_string(),
            }
        }
        _ => "off".to_string(),
    }
}

/// Java's `ApiV3.state`: the clip-events snapshot behind the
/// public `State` trait (see [`SnapshotState`]).
pub fn state() -> Box<dyn State> {
    Box::new(SnapshotState(clip_events::snapshot()))
}

/// The public `State` trait over the clip-events module's
/// snapshot. Java's `State` is a live view; the port's is the
/// last tick's snapshot, which is what the snapshot carries.
/// A converted `Clip`'s token map is empty: token times live
/// behind the clip-events token source, not in the snapshot.
pub struct SnapshotState(pub clip_events::StateSnapshot);

impl State for SnapshotState {
    fn tick(&self) -> i64 {
        self.0.tick
    }

    fn active(&self) -> bool {
        self.0.active
    }

    fn first_person(&self) -> bool {
        self.0.first_person
    }

    fn left_handed(&self) -> bool {
        self.0.left_handed
    }

    fn clip(&self, layer: &str) -> Option<crate::api::punchy_api::Clip> {
        self.0.clip(layer).map(clip_view_to_clip)
    }

    fn clip_on(&self, main_hand: bool) -> Option<crate::api::punchy_api::Clip> {
        let left_arm = main_hand == self.0.left_handed;
        self.0.clip_on(left_arm).map(clip_view_to_clip)
    }

    fn equip_phase(&self, main_hand: bool) -> String {
        self.0.equip_phase(main_hand).to_string()
    }

    fn kind(&self, main_hand: bool) -> String {
        self.0.kind(main_hand)
    }

    fn is(&self, state: &str) -> bool {
        self.0.is(state)
    }
}

fn clip_view_to_clip(view: crate::api::punchy_api::Clip) -> crate::api::punchy_api::Clip {
    // `clip_events::StateSnapshot` already answers with the public
    // `Clip` shape (it implements `punchy_api::State` itself); the
    // adapter only forwards it.
    view
}

/// Java's `ApiV3.clipExists`.
pub fn clip_exists(clip: &str) -> bool {
    engine::bridge().is_some_and(|bridge| bridge.clip_exists(clip))
}

/// Java's `ApiV3.clipNames`.
pub fn clip_names() -> Vec<String> {
    engine::bridge()
        .map(|bridge| bridge.clip_names())
        .unwrap_or_default()
}

/// Java's `ApiV3.clipInfo`: the bridge's clip data converted to
/// the public `ClipInfo` (Java's `ClipData` implements `ClipInfo`
/// there; here the two are distinct structs with the same data).
pub fn clip_info(clip: &str) -> Option<crate::api::punchy_api::ClipInfo> {
    let data = engine::bridge()?.clip_data(clip)?;
    Some(crate::api::punchy_api::ClipInfo {
        name: data.name().to_string(),
        length: data.length(),
        loop_mode: data.loop_mode().to_string(),
        bones: data.bones().clone(),
        tokens: data.tokens().clone(),
        timeline: data
            .timeline()
            .iter()
            .map(|(time, names)| (time.0, names.clone()))
            .collect(),
        sounds: data
            .sounds()
            .iter()
            .map(|(time, names)| (time.0, names.clone()))
            .collect(),
        options: data.options().to_vec(),
    })
}

/// Java's `ApiV3.sampleClip`.
pub fn sample_clip(clip: &str, bone: &str, seconds: f32, out: &mut [f32]) -> bool {
    out.len() >= 9
        && engine::bridge().is_some_and(|bridge| bridge.sample_clip(clip, bone, seconds, out))
}

/// Java's `ApiV3.kindOf` (the public surface answers an empty
/// string for Java's null).
pub fn kind_of(stack: &ItemSnapshot) -> String {
    engine::bridge()
        .and_then(|bridge| bridge.kind_of(stack))
        .unwrap_or_default()
}

/// Java's `ApiV3.armKindOf`.
pub fn arm_kind_of(stack: &ItemSnapshot) -> String {
    engine::bridge()
        .and_then(|bridge| bridge.arm_kind_of(stack))
        .unwrap_or_default()
}

/// Java's `ApiV3.itemPoseOf` (empty for Java's null).
pub fn item_pose_of(stack: &ItemSnapshot, left_arm: bool) -> Vec<f32> {
    engine::bridge()
        .and_then(|bridge| bridge.item_pose_of(stack, left_arm))
        .map(|pose| pose.to_vec())
        .unwrap_or_default()
}

/// Java's `ApiV3.clipFor`.
pub fn clip_for(stack: &ItemSnapshot, main_hand: bool, type_: &str) -> Option<String> {
    engine::bridge()?.clip_for(stack, main_hand, type_)
}

/// Java's `ApiV3.momentBound`.
pub fn moment_bound(moment: &str) -> bool {
    let name = moments::name_of(moment);
    camera_kicks::binds(&name) || engine::bridge().is_some_and(|bridge| bridge.bound(&name))
}

/// Java's `ApiV3.setting`: one settings row's current value,
/// through the installed reader; `None` once a read has failed
/// (Java latches `settingMissing` the same way).
pub fn setting(row_id: &str) -> Option<Value> {
    if SETTING_MISSING.with(|missing| *missing.borrow()) {
        return None;
    }
    let reader = SETTING_READER.with(|slot| slot.borrow().clone());
    match reader {
        Some(reader) => {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reader(row_id))) {
                Ok(value) => value,
                Err(payload) => {
                    SETTING_MISSING.with(|missing| *missing.borrow_mut() = true);
                    log::warn!(
                        "Punchy API: setting() cannot read Punchy's settings here: {}",
                        super::kind::panic_line(&*payload)
                    );
                    None
                }
            }
        }
        None => {
            SETTING_MISSING.with(|missing| *missing.borrow_mut() = true);
            None
        }
    }
}

/// Java's `ApiV3.onClip`.
pub fn on_clip(id: &str, listener: ClipListener) {
    api_registry::add(&kinds::CLIP_LISTENERS, id, listener);
}

/// Java's `ApiV3.onMoment`.
pub fn on_moment(id: &str, prefix: &str, listener: MomentListener) {
    moments::listen(id, prefix, listener);
}

/// Java's `ApiV3.onTick`.
pub fn on_tick(id: &str, phase: &str, run: Runnable) {
    if phase == "start" {
        api_registry::add(&kinds::TICK_START, id, run);
    } else if phase == "end" {
        api_registry::add(&kinds::TICK_END, id, run);
    } else {
        panic!("a tick phase is \"start\" or \"end\": {phase}");
    }
}

/// Java's `ApiV3.onReload`.
pub fn on_reload(id: &str, listener: ReloadListener) {
    api_registry::add(&kinds::RELOAD, id, listener);
}

/// Java's `ApiV3.onSettingsChanged`.
pub fn on_settings_changed(id: &str, listener: Runnable) {
    api_registry::add(&kinds::SETTINGS_CHANGED, id, listener);
}

/// Java's `ApiV3.playClip`.
pub fn play_clip(id: &str, request: ClipRequest) -> i64 {
    engine::play_clip(id, request)
}

/// Java's `ApiV3.stopClip`.
pub fn stop_clip(id: &str, ticket: i64) {
    engine::stop_clip(id, ticket);
}

/// Java's `ApiV3.driveClip`.
pub fn drive_clip(id: &str, driver: ClipDriver) {
    api_registry::add(&kinds::DRIVERS, id, driver);
}

/// Java's `ApiV3.moment`.
pub fn moment(name: &str, hand: i32, value: f64) {
    let _ = moments::fire_from_mod(name, hand, value);
}

/// Java's `ApiV3.attack`.
pub fn attack(main_hand: bool, critical: bool) {
    engine::attack(main_hand, critical);
}

/// Java's `ApiV3.use`.
pub fn r#use(main_hand: bool) {
    engine::use_item(main_hand);
}

/// Java's `ApiV3.inspect`.
pub fn inspect() {
    engine::inspect();
}

/// Java's `ApiV3.trigger`.
pub fn trigger(trigger_id: &str, main_hand: bool) {
    engine::trigger(trigger_id, main_hand);
}

/// Java's `ApiV3.equipCycle`.
pub fn equip_cycle(main_hand: bool, immediate: bool) {
    engine::equip_cycle(main_hand, immediate);
}

/// Java's `ApiV3.react`.
pub fn react(left_arm: bool, kind: &str) {
    if kind != "action" && kind != "shield_block" && kind != "spear_impact" {
        panic!("a reaction is \"action\", \"shield_block\" or \"spear_impact\": {kind}");
    }
    engine::react(left_arm, kind);
}

/// Java's `ApiV3.cameraStrength`.
pub fn camera_strength(id: &str, scale: DoubleSupplier) {
    api_registry::add(&kinds::CAMERA_STRENGTH, id, scale);
}

/// Java's `ApiV3.itemRig`.
pub fn item_rig(main_hand: bool, type_: &str, persistent: bool) {
    engine::item_rig(main_hand, type_, persistent);
}

/// Java's `ApiV3.clearItemRig`.
pub fn clear_item_rig(main_hand: bool, type_: &str) {
    engine::clear_item_rig(main_hand, type_);
}

/// Java's `ApiV3.playThirdPersonClip`.
pub fn play_third_person_clip(clip: &str) {
    engine::play_third_person_clip(clip);
}

/// Java's `ApiV3.itemPose`.
pub fn item_pose(id: &str, modifier: ItemPoseModifier) {
    api_registry::add(&kinds::ITEM_POSE, id, modifier);
}

/// Java's `ApiV3.movementState`.
pub fn movement_state(id: &str, look: MovementStateLook) {
    api_registry::add(&kinds::MOVEMENT_STATE, id, look);
}

/// Java's `ApiV3.offArmVisibility`.
pub fn off_arm_visibility(id: &str, look: OffArmLook) {
    api_registry::add(&kinds::OFF_ARM, id, look);
}

/// Java's `ApiV3.itemKind`.
pub fn item_kind(id: &str, look: ItemKindLook) {
    api_registry::add(&kinds::ITEM_KIND, id, look);
}

/// Java's `ApiV3.itemRole`.
pub fn item_role(id: &str, look: ItemRoleLook) {
    api_registry::add(&kinds::ITEM_ROLE, id, look);
}

/// Java's `ApiV3.equipRules`.
pub fn equip_rules(id: &str, rules: Rc<dyn EquipRules>) {
    api_registry::add(&kinds::EQUIP, id, rules);
}

/// Java's `ApiV3.attackRules`.
pub fn attack_rules(id: &str, rules: Rc<dyn AttackRules>) {
    api_registry::add(&kinds::ATTACK, id, rules);
}

/// Java's `ApiV3.filterClips`.
pub fn filter_clips(id: &str, filter: ClipFilter) {
    api_registry::add(&kinds::CLIP_FILTERS, id, filter);
}

/// Java's `ApiV3.clipSpeed`.
pub fn clip_speed(id: &str, look: ClipSpeedLook) {
    api_registry::add(&kinds::CLIP_SPEED, id, look);
}

/// Java's `ApiV3.condition`: register a named condition supplier.
/// (Java's `Conditions.condition` registers into the condition
/// kind under the id's own name for the condition; the port's
/// conditions module has no registry statics, so the registration
/// happens here, over the same kind.)
pub fn condition(id: &str, name: &str, when: BooleanSupplier) {
    match conditions::own_name(id, name) {
        Ok(own) => {
            kinds::CONDITION.put_named(id, Some(&own), when);
        }
        Err(message) => panic!("{message}"),
    }
}

/// Java's `ApiV3.setCondition`: set a named condition directly.
/// The pushed values live here (Java keeps them in `Conditions`);
/// [`condition_value`] consults them first.
pub fn set_condition(id: &str, name: &str, on: bool) {
    match conditions::own_name(id, name) {
        Ok(own) => {
            PUSHED_CONDITIONS.with(|pushed| {
                pushed.borrow_mut().insert(own, on);
            });
        }
        Err(message) => panic!("{message}"),
    }
}

/// Java's `ApiV3.conditionValue`.
pub fn condition_value(name: &str) -> bool {
    let pushed = PUSHED_CONDITIONS.with(|pushed| {
        pushed
            .borrow()
            .iter()
            .find(|(known, _)| known.rsplit(':').next() == Some(name) || known == &name)
            .map(|(_, on)| *on)
    });
    match pushed {
        Some(on) => on,
        None => conditions::value(name),
    }
}

/// Java's `ApiV3.itemCondition`: register a named item condition
/// (into the item-condition kind, as Java's `Conditions` does).
pub fn item_condition(id: &str, name: &str, test: ItemPredicate) {
    match conditions::own_name(id, name) {
        Ok(own) => {
            kinds::ITEM_CONDITIONS.put_named(id, Some(&own), test);
        }
        Err(message) => panic!("{message}"),
    }
}

/// Java's `ApiV3.itemValue`: register a named item value (into
/// the item-value kind, as Java's `Conditions` does).
pub fn item_value(id: &str, name: &str, value: ItemValue) {
    match conditions::own_name(id, name) {
        Ok(own) => {
            kinds::ITEM_VALUES.put_named(id, Some(&own), value);
        }
        Err(message) => panic!("{message}"),
    }
}

/// Java's `ApiV3.rules`.
pub fn rules(id: &str, json: &str) {
    rule_files::from_code(id, Some(json));
}

/// Java's `ApiV3.packOption`.
pub fn pack_option(key: &str) -> Option<String> {
    pack_options::option(Some(key))
}

/// Java's `ApiV3.packFlag`.
pub fn pack_flag(key: &str, fallback: bool) -> bool {
    pack_options::flag(Some(key), fallback)
}

/// Java's `ApiV3.packNumber`.
pub fn pack_number(key: &str, fallback: f64) -> f64 {
    pack_options::number(Some(key), fallback)
}

/// Java's `ApiV3.variable`.
pub fn variable(id: &str, name: &str, value: DoubleSupplier) {
    variables::variable(id, name, value);
}

/// Java's `ApiV3.setVariable`.
pub fn set_variable(id: &str, name: &str, value: f64) {
    variables::set_variable(id, name, value);
}

/// Java's `ApiV3.variableValue`.
pub fn variable_value(name: &str) -> f64 {
    variables::variable_value(Some(name))
}

/// Java's `ApiV3.remapClips`.
pub fn remap_clips(id: &str, remap: ClipRemap) {
    api_registry::add(&kinds::CLIP_REMAPS, id, remap);
}

/// Java's `ApiV3.soundRoute`.
pub fn sound_route(id: &str, route: SoundRoute) {
    api_registry::add(&kinds::SOUND_ROUTES, id, route);
}

/// Java's `ApiV3.heldItemLook`.
pub fn held_item_look(id: &str, look: HeldItemLook) {
    api_registry::add(&kinds::HELD_ITEM_LOOKS, id, look);
}

/// Java's `ApiV3.compatData` (the port's compat-data put validates
/// the text and stores it into the compat-data registry itself).
pub fn compat_data(id: &str, json: &str) {
    compat_data::put(id, json);
}

/// Java's `ApiV3.onFrame`.
pub fn on_frame(id: &str, phase: &str, listener: FrameListener) {
    let phase = phase.trim().to_lowercase();
    if phase == "start" {
        api_registry::add(&kinds::FRAME_START, id, listener);
    } else if phase == "end" {
        api_registry::add(&kinds::FRAME_END, id, listener);
    } else {
        panic!("a frame phase is \"start\" or \"end\": {phase}");
    }
}

/// Java's `ApiV3.cameraAnimation`.
pub fn camera_animation(rotation: &mut Quat, offset: &mut Vec3) -> bool {
    engine::bridge().is_some_and(|bridge| bridge.camera_animation(rotation, offset))
}

/// Java's `ApiV3.armPose`.
pub fn arm_pose(id: &str, stage: &str, modifier: ArmPoseModifier) {
    let stage = stage.trim().to_lowercase();
    if stage == "root" {
        api_registry::add(&kinds::ARM_POSE_ROOT, id, modifier);
    } else if stage == "final" {
        api_registry::add(&kinds::ARM_POSE_FINAL, id, modifier);
    } else {
        panic!("an arm pose stage is \"root\" or \"final\": {stage}");
    }
}

/// Java's `ApiV3.externalArmPose`.
pub fn external_arm_pose(id: &str, source: ExternalArmPose) {
    api_registry::add(&kinds::EXTERNAL_ARM_POSE, id, source);
}

/// Java's `ApiV3.claimArm`.
pub fn claim_arm(id: &str, when: ArmCondition) {
    api_registry::add(&kinds::ARM_CLAIMS, id, when);
}

/// Java's `ApiV3.armMatrix`.
pub fn arm_matrix(left_arm: bool, dest: &mut Mat4) -> bool {
    arm_poses::arm_matrix(left_arm, dest)
}

/// Java's `ApiV3.itemMatrix`.
pub fn item_matrix(left_arm: bool, dest: &mut Mat4) -> bool {
    arm_poses::item_matrix(left_arm, dest)
}

/// Java's `ApiV3.particles`.
pub fn particles(left_arm: bool, script: &str) {
    particle_scripts::queue(left_arm, script);
}

/// Java's `ApiV3.armStates`.
pub fn arm_states(id: &str, look: ArmStateLook) {
    api_registry::add(&kinds::ARM_STATES, id, look);
}

/// Java's `ApiV3.hotItems`.
pub fn hot_items(id: &str, items: ItemPredicate) {
    api_registry::add(&kinds::HOT_ITEMS, id, items);
}

/// Java's `ApiV3.restrictSetting`.
pub fn restrict_setting(id: &str, row_id: &str, when: BooleanSupplier) {
    setting_restrictions::add(id, row_id, when);
}

/// Java's `ApiV3.menuRows`.
pub fn menu_rows(
    id: &str,
    tab_id: &str,
    after_row_id: Option<&str>,
    rows: Rc<dyn Fn(&mut ContentBuilder)>,
) {
    api_registry::add(
        &kinds::MENU_ROWS,
        id,
        MenuRows::new(tab_id.to_string(), after_row_id.map(str::to_string), rows),
    );
}

/// Java's `ApiV3.editorTarget`.
pub fn editor_target(
    id: &str,
    label: &str,
    target: std::rc::Rc<std::cell::RefCell<dyn PoseTarget>>,
) {
    api_registry::add(
        &kinds::EDITOR_TARGET,
        id,
        editor_targets::Entry::new(id.to_string(), label.to_string(), target),
    );
}

/// Java's `ApiV3.movementScale`.
pub fn movement_scale(id: &str, scale: MovementScale) {
    api_registry::add(&kinds::MOVEMENT_SCALE, id, scale);
}

/// Java's `ApiV3.itemDisplay`.
pub fn item_display(id: &str, look: ItemDisplayLook) {
    api_registry::add(&kinds::ITEM_DISPLAY, id, look);
}

/// Java's `ApiV3.keepItemUseVisuals`.
pub fn keep_item_use_visuals(id: &str, items: ItemPredicate) {
    api_registry::add(&kinds::KEEP_USE_VISUALS, id, items);
}

/// Java's `ApiV3.armTexture`.
pub fn arm_texture(id: &str, look: ArmTextureLook) {
    api_registry::add(&kinds::ARM_TEXTURE, id, look);
}

/// Java's `ApiV3.armOverlays`.
pub fn arm_overlays(id: &str, look: ArmOverlayLook) {
    api_registry::add(&kinds::ARM_OVERLAYS, id, look);
}

/// Java's `ApiV3.armFlames`.
pub fn arm_flames(id: &str, look: ArmFlameLook) {
    api_registry::add(&kinds::ARM_FLAMES, id, look);
}

/// Java's `ApiV3.drawOnArm`.
pub fn draw_on_arm(id: &str, handler: ArmDrawHandler) {
    api_registry::add(&kinds::DRAW_ON_ARM, id, handler);
}

/// Java's `ApiV3.drawItem`.
pub fn draw_item(id: &str, handler: ItemDrawHandler) {
    api_registry::add(&kinds::DRAW_ITEM, id, handler);
}

/// Java's `ApiV3.handPointInWorld`. The port's hand-points
/// module is a pure projection over the matrices the hooks feed
/// it; this entry point keeps Java's shape and answers through
/// the module's current hand state (the eye matrix and camera
/// position are the integrator's to supply — with none supplied
/// the point cannot be placed and this answers false, Java's
/// no-hand-pass case).
pub fn hand_point_in_world(
    _left_arm: bool,
    _on_item: bool,
    x: f32,
    y: f32,
    z: f32,
    out: &mut [f64],
) -> bool {
    if out.len() < 3 {
        return false;
    }
    match hand_points::in_world(None, x, y, z, [0.0; 3]) {
        Some(point) => {
            out[..3].copy_from_slice(&point);
            true
        }
        None => false,
    }
}

/// Java's `ApiV3.handPointOnScreen` (same seam as
/// [`hand_point_in_world`]).
pub fn hand_point_on_screen(
    left_arm: bool,
    on_item: bool,
    x: f32,
    y: f32,
    z: f32,
    out: &mut [f32],
) -> bool {
    let _ = (left_arm, on_item);
    if out.len() < 2 {
        return false;
    }
    match hand_points::on_screen(None, x, y, z, [0, 0]) {
        Some(point) => {
            out[..2].copy_from_slice(&point);
            true
        }
        None => false,
    }
}

/// Java's `ApiV3.hideLayers`.
pub fn hide_layers(id: &str, look: LayerLook) {
    api_registry::add(&kinds::HIDE_LAYERS, id, look);
}

/// Java's `ApiV3.useMinecraftHandsFor`.
pub fn use_minecraft_hands_for(id: &str, when: ArmCondition) {
    api_registry::add(&kinds::MINECRAFT_HANDS_FOR, id, when);
}

/// Java's `ApiV3.hideHands`.
pub fn hide_hands(id: &str, when: BooleanSupplier) {
    api_registry::add(&kinds::HIDE_HANDS, id, when);
}
