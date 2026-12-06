//! Port of `punchy.client.state.ViewedClips` — the clip resolver the
//! replay package uses for the viewed player's attacks, equips, uses,
//! releases and consume sequences. (It lives in the Java `state`
//! package but serves only the viewed hands; the Stage 2
//! `state/viewed_clips.rs` is a different class's port — the
//! seen-clips tracker — see STAGE4_NOTES.md.)
//!
//! Resolution order matches Java: a per-item *custom* entry first
//! (`CustomAnimationResolver` over the tuning config), then the
//! handed generic clip. Stage 5 landed the tuning config: `custom`
//! now consults the engine's tuning data (threaded through every
//! public lookup), and with an empty tuning config every lookup
//! still takes the handed path — Java's no-entry behaviour. The
//! mix-preferred option Java threads through
//! (`getMixPreferredOptionForStack`) is applied by the config's
//! selection maps at the resolver level (Stage 5's menu/mix wiring);
//! the Rust registry's resolution still omits a separate mix pass
//! here (Stage 2's call).

use std::rc::Rc;

use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::punchy_animation_manager::{ClipRegistry, is_clip_named};
use crate::client::state::{Arm, Hand, ItemSnapshot};
use crate::config::punchy_tuning_config::TuningData;

/// Java's `ViewedClips.Sequence`: a consume animation's start / loop
/// / end clips (any may be missing).
#[derive(Clone, Debug, Default)]
pub struct Sequence {
    pub start: Option<Rc<AnimationClip>>,
    pub loop_clip: Option<Rc<AnimationClip>>,
    pub end: Option<Rc<AnimationClip>>,
}

impl Sequence {
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.loop_clip.is_none() && self.end.is_none()
    }
}

/// Java's `exact(name)`.
pub fn exact(registry: &ClipRegistry, name: &str) -> Option<Rc<AnimationClip>> {
    registry.resolve_custom_clip(name)
}

/// Java's `custom(stack, type, hand)`: the tuning entry's clip for
/// this stack and type, resolved by name in the registry. With no
/// matching entry this is `None` (Java's no-entry result).
fn custom(
    registry: &ClipRegistry,
    tuning: &TuningData,
    stack: &ItemSnapshot,
    type_key: &str,
    _hand: Hand,
) -> Option<Rc<AnimationClip>> {
    let name = tuning.custom_clip(&stack.id, type_key)?;
    registry.resolve_custom_clip(&name)
}

/// Java's `handed(base, stack, hand, rightArm)`: the arm-suffixed
/// named clip, falling back to the handed clip for the hand.
fn handed(
    registry: &ClipRegistry,
    base: &str,
    hand: Hand,
    main_arm: Arm,
    right_arm: bool,
) -> Option<Rc<AnimationClip>> {
    let named = format!("{base}{}", if right_arm { "_right" } else { "_left" });
    registry
        .resolve_named_clip(&named, hand, main_arm)
        .or_else(|| registry.resolve_handed_clip(base, hand, main_arm))
}

/// Java's `attack(stack, hand, rightArm)`: the custom attack, else
/// the generic attack — upgraded to the mace/trident/spear attack
/// when the generic attack resolved and the stack is one of those
/// weapons.
pub fn attack(
    registry: &ClipRegistry,
    tuning: &TuningData,
    stack: &ItemSnapshot,
    hand: Hand,
    main_arm: Arm,
    right_arm: bool,
) -> Option<Rc<AnimationClip>> {
    let mut clip = custom(registry, tuning, stack, "attack", hand)
        .or_else(|| handed(registry, "attack", hand, main_arm, right_arm));
    if let Some(found) = &clip {
        if is_clip_named(found, "attack") {
            let special = if stack.family() == "mace" {
                Some("attack_mace")
            } else if stack.is_trident() {
                Some("attack_trident")
            } else if stack.is_spear() {
                Some("attack_spear")
            } else {
                None
            };
            if let Some(special) = special {
                if let Some(upgrade) = handed(registry, special, hand, main_arm, right_arm) {
                    clip = Some(upgrade);
                }
            }
        }
    }
    clip
}

/// Java's `equip(in, stack, hand, rightArm)`: `hand_in` / `hand_out`,
/// custom first (only for a non-empty stack).
pub fn equip(
    registry: &ClipRegistry,
    tuning: &TuningData,
    bring_in: bool,
    stack: &ItemSnapshot,
    hand: Hand,
    main_arm: Arm,
    right_arm: bool,
) -> Option<Rc<AnimationClip>> {
    let base = if bring_in { "hand_in" } else { "hand_out" };
    let custom_clip = if !stack.is_empty() {
        custom(registry, tuning, stack, base, hand)
    } else {
        None
    };
    custom_clip.or_else(|| handed(registry, base, hand, main_arm, right_arm))
}

/// Java's `use(type, stack, hand, rightArm)`.
pub fn use_clip(
    registry: &ClipRegistry,
    tuning: &TuningData,
    type_key: &str,
    stack: &ItemSnapshot,
    hand: Hand,
    main_arm: Arm,
    right_arm: bool,
) -> Option<Rc<AnimationClip>> {
    custom(registry, tuning, stack, type_key, hand)
        .or_else(|| handed(registry, type_key, hand, main_arm, right_arm))
}

/// Java's `release(type, stack, hand)`: custom entries only — no
/// generic fallback.
pub fn release(
    registry: &ClipRegistry,
    tuning: &TuningData,
    type_key: &str,
    stack: &ItemSnapshot,
    hand: Hand,
) -> Option<Rc<AnimationClip>> {
    custom(registry, tuning, stack, type_key, hand)
}

/// Java's `consume(stack, hand, rightArm, drink)`: the eat/drink
/// sequence. Java first walks the tuning entries for the
/// start/loop/end names, and otherwise returns the handed generic
/// loop clip; both paths are live since Stage 5.
pub fn consume(
    registry: &ClipRegistry,
    tuning: &TuningData,
    stack: &ItemSnapshot,
    hand: Hand,
    main_arm: Arm,
    right_arm: bool,
    drink: bool,
) -> Sequence {
    let generic_loop = handed(
        registry,
        if drink { "use_drink" } else { "use_eat" },
        hand,
        main_arm,
        right_arm,
    );
    // Stage 5: a tuning entry for this stack may name the sequence's
    // start / loop / end clips; each resolves by name, and any the
    // entry leaves out falls back to the generic path.
    for entry in tuning.entries_for_item(&stack.id) {
        if entry.start.is_none() && entry.looping.is_none() && entry.end.is_none() {
            continue;
        }
        let resolve = |name: &Option<String>| {
            name.as_deref()
                .and_then(|n| registry.resolve_custom_clip(n))
        };
        return Sequence {
            start: resolve(&entry.start),
            loop_clip: resolve(&entry.looping).or(generic_loop),
            end: resolve(&entry.end),
        };
    }
    Sequence {
        start: None,
        loop_clip: generic_loop,
        end: None,
    }
}
