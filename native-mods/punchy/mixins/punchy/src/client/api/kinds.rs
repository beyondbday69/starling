//! Port of `punchy.client.api.Kinds`: the package's registries,
//! one [`Kind`] per API surface, with Java's exact kind names and
//! tick-path flags (the second `Kind::new` argument — see
//! [`kind`](super::kind)).
//!
//! The registries are `LazyLock` statics (Java's static fields).
//! Callback value types come from `crate::api::punchy_api` (the
//! public API surface); the Java `java.util.function` types map to
//! the `Rc<dyn Fn>` aliases below, and Java's `Predicate<Object>`
//! — always tested against a held stack in this package — becomes
//! [`ItemPredicate`] over the port's `ItemSnapshot`.

use std::rc::Rc;
use std::sync::LazyLock;

use crate::api::punchy_api;
use crate::client::state::snapshot::ItemSnapshot;

use super::camera_kicks;
use super::conditions;
use super::editor_targets;
use super::kind::{AnyKind, Kind, register_kind};
use super::menu_rows::MenuRows;
use super::moment_subscription::MomentSubscription;
use super::moments;
use super::setting_restrictions;
use super::variables;

/// Java's `BooleanSupplier`.
pub type BooleanSupplier = Rc<dyn Fn() -> bool>;
/// Java's `DoubleSupplier`.
pub type DoubleSupplier = Rc<dyn Fn() -> f64>;
/// Java's `Runnable`.
pub type Runnable = Rc<dyn Fn()>;
/// Java's `Predicate<Object>`, tested against a held stack.
pub type ItemPredicate = Rc<dyn Fn(&ItemSnapshot) -> bool>;
/// Java's `Supplier<String>` (diagnostics debug lines).
pub type StringSupplier = Rc<dyn Fn() -> Option<String>>;

pub static MINECRAFT_HANDS: LazyLock<Kind<BooleanSupplier>> =
    LazyLock::new(|| Kind::new("useMinecraftHands", false));
pub static DISABLE: LazyLock<Kind<BooleanSupplier>> = LazyLock::new(|| Kind::new("disable", false));
pub static ITEMS: LazyLock<Kind<ItemPredicate>> =
    LazyLock::new(|| Kind::new("leaveItemsToMinecraft", false));
pub static BOTH_HANDS_ITEMS: LazyLock<Kind<ItemPredicate>> =
    LazyLock::new(|| Kind::new("leaveBothHandsToMinecraft", false));
pub static HANDS: LazyLock<Kind<punchy_api::HandCondition>> =
    LazyLock::new(|| Kind::new("leaveHandsToMinecraft", false));
pub static HIDE_ARMS: LazyLock<Kind<BooleanSupplier>> =
    LazyLock::new(|| Kind::new("hideArms", false));
pub static HIDE_ARMOR: LazyLock<Kind<BooleanSupplier>> =
    LazyLock::new(|| Kind::new("hideArmorOnArms", false));
pub static FLAMES: LazyLock<Kind<punchy_api::FlameLook>> =
    LazyLock::new(|| Kind::new("flames", false));
pub static ANIMATIONS: LazyLock<Kind<punchy_api::AnimationFilter>> =
    LazyLock::new(|| Kind::new("filterAnimations", true));
pub static CLIP_LISTENERS: LazyLock<Kind<punchy_api::ClipListener>> =
    LazyLock::new(|| Kind::new("onClip", true));
pub static MOMENT_LISTENERS: LazyLock<Kind<MomentSubscription>> =
    LazyLock::new(|| Kind::new("onMoment", true));
pub static TICK_START: LazyLock<Kind<Runnable>> = LazyLock::new(|| Kind::new("onTick start", true));
pub static TICK_END: LazyLock<Kind<Runnable>> = LazyLock::new(|| Kind::new("onTick end", true));
pub static RELOAD: LazyLock<Kind<punchy_api::ReloadListener>> =
    LazyLock::new(|| Kind::new("onReload", true));
pub static SETTINGS_CHANGED: LazyLock<Kind<Runnable>> =
    LazyLock::new(|| Kind::new("onSettingsChanged", true));
pub static DRIVERS: LazyLock<Kind<punchy_api::ClipDriver>> =
    LazyLock::new(|| Kind::new("driveClip", true));
pub static CAMERA_STRENGTH: LazyLock<Kind<DoubleSupplier>> =
    LazyLock::new(|| Kind::new("cameraStrength", false));
pub static CLIP_FILTERS: LazyLock<Kind<punchy_api::ClipFilter>> =
    LazyLock::new(|| Kind::new("filterClips", true));
pub static CLIP_SPEED: LazyLock<Kind<punchy_api::ClipSpeedLook>> =
    LazyLock::new(|| Kind::new("clipSpeed", true));
pub static ITEM_KIND: LazyLock<Kind<punchy_api::ItemKindLook>> =
    LazyLock::new(|| Kind::new("itemKind", false));
pub static ITEM_ROLE: LazyLock<Kind<punchy_api::ItemRoleLook>> =
    LazyLock::new(|| Kind::new("itemRole", true));
pub static EQUIP: LazyLock<Kind<Rc<dyn punchy_api::EquipRules>>> =
    LazyLock::new(|| Kind::new("equipRules", true));
pub static ATTACK: LazyLock<Kind<Rc<dyn punchy_api::AttackRules>>> =
    LazyLock::new(|| Kind::new("attackRules", true));
pub static ITEM_POSE: LazyLock<Kind<punchy_api::ItemPoseModifier>> =
    LazyLock::new(|| Kind::new("itemPose", false));
pub static MOVEMENT_STATE: LazyLock<Kind<punchy_api::MovementStateLook>> =
    LazyLock::new(|| Kind::new("movementState", true));
pub static OFF_ARM: LazyLock<Kind<punchy_api::OffArmLook>> =
    LazyLock::new(|| Kind::new("offArmVisibility", false));
pub static CONDITION: LazyLock<Kind<BooleanSupplier>> =
    LazyLock::new(|| Kind::new("condition", false));
pub static ITEM_CONDITIONS: LazyLock<Kind<ItemPredicate>> =
    LazyLock::new(|| Kind::new("itemCondition", false));
pub static ITEM_VALUES: LazyLock<Kind<punchy_api::ItemValue>> =
    LazyLock::new(|| Kind::new("itemValue", false));
pub static PACK_CONDITIONS: LazyLock<Kind<conditions::Cond>> =
    LazyLock::new(|| Kind::new("pack condition", false));
pub static MOMENT_DEFS: LazyLock<Kind<moments::Def>> =
    LazyLock::new(|| Kind::new("pack moment", true));
pub static CAMERA_KICKS: LazyLock<Kind<camera_kicks::Rule>> =
    LazyLock::new(|| Kind::new("camera kick rule", true));
pub static VARIABLES: LazyLock<Kind<DoubleSupplier>> =
    LazyLock::new(|| Kind::new("variable", true));
pub static PACK_VARIABLES: LazyLock<Kind<variables::Def>> =
    LazyLock::new(|| Kind::new("pack variable", true));
pub static CLIP_REMAPS: LazyLock<Kind<punchy_api::ClipRemap>> =
    LazyLock::new(|| Kind::new("remapClips", true));
pub static SOUND_ROUTES: LazyLock<Kind<punchy_api::SoundRoute>> =
    LazyLock::new(|| Kind::new("soundRoute", true));
pub static HELD_ITEM_LOOKS: LazyLock<Kind<punchy_api::HeldItemLook>> =
    LazyLock::new(|| Kind::new("heldItemLook", false));
pub static COMPAT_DATA: LazyLock<Kind<String>> = LazyLock::new(|| Kind::new("compatData", true));
pub static FRAME_START: LazyLock<Kind<punchy_api::FrameListener>> =
    LazyLock::new(|| Kind::new("onFrame start", false));
pub static FRAME_END: LazyLock<Kind<punchy_api::FrameListener>> =
    LazyLock::new(|| Kind::new("onFrame end", false));
pub static ARM_STATES: LazyLock<Kind<punchy_api::ArmStateLook>> =
    LazyLock::new(|| Kind::new("armStates", false));
pub static HOT_ITEMS: LazyLock<Kind<ItemPredicate>> =
    LazyLock::new(|| Kind::new("hotItems", false));
pub static ARM_POSE_ROOT: LazyLock<Kind<punchy_api::ArmPoseModifier>> =
    LazyLock::new(|| Kind::new("armPose root", false));
pub static ARM_POSE_FINAL: LazyLock<Kind<punchy_api::ArmPoseModifier>> =
    LazyLock::new(|| Kind::new("armPose final", false));
pub static EXTERNAL_ARM_POSE: LazyLock<Kind<punchy_api::ExternalArmPose>> =
    LazyLock::new(|| Kind::new("externalArmPose", false));
pub static ARM_CLAIMS: LazyLock<Kind<punchy_api::ArmCondition>> =
    LazyLock::new(|| Kind::new("claimArm", true));
pub static HIDE_LAYERS: LazyLock<Kind<punchy_api::LayerLook>> =
    LazyLock::new(|| Kind::new("hideLayers", false));
pub static MINECRAFT_HANDS_FOR: LazyLock<Kind<punchy_api::ArmCondition>> =
    LazyLock::new(|| Kind::new("useMinecraftHandsFor", false));
pub static HIDE_HANDS: LazyLock<Kind<BooleanSupplier>> =
    LazyLock::new(|| Kind::new("hideHands", false));
pub static ARM_TEXTURE: LazyLock<Kind<punchy_api::ArmTextureLook>> =
    LazyLock::new(|| Kind::new("armTexture", false));
pub static ARM_OVERLAYS: LazyLock<Kind<punchy_api::ArmOverlayLook>> =
    LazyLock::new(|| Kind::new("armOverlays", false));
pub static ARM_FLAMES: LazyLock<Kind<punchy_api::ArmFlameLook>> =
    LazyLock::new(|| Kind::new("armFlames", false));
pub static DRAW_ON_ARM: LazyLock<Kind<punchy_api::ArmDrawHandler>> =
    LazyLock::new(|| Kind::new("drawOnArm", false));
pub static DRAW_ITEM: LazyLock<Kind<punchy_api::ItemDrawHandler>> =
    LazyLock::new(|| Kind::new("drawItem", false));
pub static RESTRICT_SETTING: LazyLock<Kind<setting_restrictions::Entry>> =
    LazyLock::new(|| Kind::new("restrictSetting", false));
pub static MENU_ROWS: LazyLock<Kind<MenuRows>> = LazyLock::new(|| Kind::new("menuRows", true));
pub static EDITOR_TARGET: LazyLock<Kind<editor_targets::Entry>> =
    LazyLock::new(|| Kind::new("editorTarget", true));
pub static MOVEMENT_SCALE: LazyLock<Kind<punchy_api::MovementScale>> =
    LazyLock::new(|| Kind::new("movementScale", true));
pub static ITEM_DISPLAY: LazyLock<Kind<punchy_api::ItemDisplayLook>> =
    LazyLock::new(|| Kind::new("itemDisplay", false));
pub static KEEP_USE_VISUALS: LazyLock<Kind<ItemPredicate>> =
    LazyLock::new(|| Kind::new("keepItemUseVisuals", false));

/// Java's `Kinds.init()`: a no-op there beyond forcing the class to
/// load. Here it forces every registry to construct and registers
/// each in the global kind list (Java registers from the `Kind`
/// constructor; see [`kind`](super::kind)).
pub fn init() {
    macro_rules! register {
        ($kind:expr) => {{
            let kind: &'static (dyn AnyKind + Sync) = &*$kind;
            register_kind(kind);
        }};
    }
    register!(MINECRAFT_HANDS);
    register!(DISABLE);
    register!(ITEMS);
    register!(BOTH_HANDS_ITEMS);
    register!(HANDS);
    register!(HIDE_ARMS);
    register!(HIDE_ARMOR);
    register!(FLAMES);
    register!(ANIMATIONS);
    register!(CLIP_LISTENERS);
    register!(MOMENT_LISTENERS);
    register!(TICK_START);
    register!(TICK_END);
    register!(RELOAD);
    register!(SETTINGS_CHANGED);
    register!(DRIVERS);
    register!(CAMERA_STRENGTH);
    register!(CLIP_FILTERS);
    register!(CLIP_SPEED);
    register!(ITEM_KIND);
    register!(ITEM_ROLE);
    register!(EQUIP);
    register!(ATTACK);
    register!(ITEM_POSE);
    register!(MOVEMENT_STATE);
    register!(OFF_ARM);
    register!(CONDITION);
    register!(ITEM_CONDITIONS);
    register!(ITEM_VALUES);
    register!(PACK_CONDITIONS);
    register!(MOMENT_DEFS);
    register!(CAMERA_KICKS);
    register!(VARIABLES);
    register!(PACK_VARIABLES);
    register!(CLIP_REMAPS);
    register!(SOUND_ROUTES);
    register!(HELD_ITEM_LOOKS);
    register!(COMPAT_DATA);
    register!(FRAME_START);
    register!(FRAME_END);
    register!(ARM_STATES);
    register!(HOT_ITEMS);
    register!(ARM_POSE_ROOT);
    register!(ARM_POSE_FINAL);
    register!(EXTERNAL_ARM_POSE);
    register!(ARM_CLAIMS);
    register!(HIDE_LAYERS);
    register!(MINECRAFT_HANDS_FOR);
    register!(HIDE_HANDS);
    register!(ARM_TEXTURE);
    register!(ARM_OVERLAYS);
    register!(ARM_FLAMES);
    register!(DRAW_ON_ARM);
    register!(DRAW_ITEM);
    register!(RESTRICT_SETTING);
    register!(MENU_ROWS);
    register!(EDITOR_TARGET);
    register!(MOVEMENT_SCALE);
    register!(ITEM_DISPLAY);
    register!(KEEP_USE_VISUALS);
}

/// The budget default of the kind with this name (50 µs when the
/// kind is unknown), for [`budget`](super::budget).
pub fn default_micros_of(name: &str) -> i32 {
    super::kind::all_kinds()
        .into_iter()
        .find(|kind| kind.kind_name() == name)
        .map(|kind| kind.default_micros())
        .unwrap_or(super::kind::RENDER_MICROS)
}
