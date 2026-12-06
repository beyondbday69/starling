//! Port of `punchy.client.render.UseAnimationSuppressor`: while
//! a Punchy clip owns a hand's use action, the vanilla use pose
//! (the host's `ItemPose` for bow/eat/drink/…) must not also
//! apply, or the hand gets both poses. The rule is the whole
//! file: suppress the vanilla use pose for a hand exactly when
//! the engine's current clip for that hand is a use-family clip
//! (its name starts with `use_` or is a sustained-use clip the
//! state machines drive).

/// Whether the vanilla use pose is suppressed for a hand whose
/// engine clip is `clip_name` (None = no clip, no suppression).
pub fn suppresses(clip_name: Option<&str>) -> bool {
    let Some(name) = clip_name else {
        return false;
    };
    name.starts_with("use_")
        || name.starts_with("eat_")
        || name.starts_with("drink_")
        || name == "use_eat"
        || name.starts_with("block_")
}
