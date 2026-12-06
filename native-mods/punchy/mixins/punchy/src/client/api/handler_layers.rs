//! Port of `punchy.client.api.HandlerLayers`: which layer a pose
//! handler belongs to, as a name the API reports — the action
//! handler is `"action"`, the swim handler `"overlay"`, the
//! third-person handler `"third_person"`, a handler owned by the
//! item / bedrock-item managers `"item"`, anything else
//! `"other"`.
//!
//! Java identified handlers by reference identity against the
//! managers' statics, and classified the rest by reflectively
//! reading the item managers' `HANDLERS` maps (cached in a
//! `WeakHashMap`). The port's handlers are manager-owned values,
//! not shared references, so the caller classifies at the call
//! site: [`of`] takes the ownership as data ([`HandlerOwner`]),
//! which is the same decision Java's identity checks made.
//! `animation_speed` reads the speed the glue stores with
//! [`set_animation_speed`] (Java read the manager's static
//! `ANIMATION_SPEED` field directly).

use std::cell::Cell;

use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::punchy_animation_manager::{
    ANIMATION_SPEED_DEFAULT, PunchyAnimationManager,
};

/// Layer names (Java's string results of `HandlerLayers.of`).
pub const ACTION: &str = "action";
pub const OVERLAY: &str = "overlay";
pub const THIRD_PERSON: &str = "third_person";
pub const ITEM: &str = "item";
pub const OTHER: &str = "other";

/// Which manager owns a pose handler — the data form of Java's
/// identity + membership checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandlerOwner {
    /// `PunchyAnimationManager.POSE_HANDLER`.
    Action,
    /// `PunchyAnimationManager.SWIM_HANDLER`.
    Swim,
    /// `PunchyThirdPersonAnimationManager.POSE_HANDLER`.
    ThirdPerson,
    /// In `ItemAnimationManager`'s or
    /// `BedrockItemAnimationManager`'s handler map.
    Item,
    /// Anything else.
    Other,
}

thread_local! {
    static ANIMATION_SPEED: Cell<f32> = const { Cell::new(ANIMATION_SPEED_DEFAULT) };
}

/// Store the manager's current animation speed (the glue does
/// this when it applies a config).
pub fn set_animation_speed(speed: f32) {
    ANIMATION_SPEED.with(|stored| stored.set(speed));
}

/// Java's `HandlerLayers.animationSpeed`.
pub fn animation_speed() -> f32 {
    ANIMATION_SPEED.with(|stored| stored.get())
}

/// Java's `HandlerLayers.of`: the layer name for a handler with
/// this owner.
pub fn of(owner: HandlerOwner) -> &'static str {
    match owner {
        HandlerOwner::Action => ACTION,
        HandlerOwner::Swim => OVERLAY,
        HandlerOwner::ThirdPerson => THIRD_PERSON,
        HandlerOwner::Item => ITEM,
        HandlerOwner::Other => OTHER,
    }
}

/// The reflective fallback on its own (Java's `holds` over the
/// two item managers): a handler in either manager's map is an
/// item handler.
pub fn of_membership(in_item_manager: bool, in_bedrock_item_manager: bool) -> &'static str {
    if in_item_manager || in_bedrock_item_manager {
        ITEM
    } else {
        OTHER
    }
}

/// Java's `HandlerLayers.dualHanded`: the clip's dual-handed
/// window is active on `manager`. Java passed the client for the
/// offhand check; the port takes `has_offhand_item` as data.
pub fn dual_handed(
    manager: &PunchyAnimationManager,
    clip: &AnimationClip,
    has_offhand_item: bool,
) -> bool {
    manager.is_dual_handed_active(clip, 0.0, has_offhand_item)
}
