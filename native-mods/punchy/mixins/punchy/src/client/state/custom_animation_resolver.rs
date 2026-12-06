//! Port of `punchy.client.state.CustomAnimationResolver`: decides
//! which clip a *type* (attack, inspect, useItem, …) means for a hand
//! right now. Java's resolution order is: a forced type for the hand
//! wins; then the hand's persistent action; then the tuning entries'
//! custom clips for the item in hand; then the built-in type fallback
//! table. Stage 5 landed the tuning data: the resolver takes the
//! hand's item id and the engine's tuning data (through `EngineCtx`)
//! and the tuning step runs where Java runs it — after the forced
//! type, before the fallback table.

use super::{EngineCtx, Hand, handed_name};
use crate::client::animation::item_animation_manager::ItemAnimationManager;
use crate::client::animation::punchy_animation_manager::normalize_type_key;

/// Resolve a type to a concrete clip name for `hand`, consuming a
/// forced type for the hand when one is pending (Java's resolver
/// consumes the force as part of resolving the action that uses it).
pub fn resolve_custom_clip(
    ctx: &EngineCtx,
    iam: &mut ItemAnimationManager,
    type_key: &str,
    hand: Hand,
    main_arm: super::Arm,
    item_id: &str,
) -> Option<String> {
    // 1. A forced type for this hand replaces the requested type.
    let effective_type = iam
        .consume_forced_type(hand)
        .unwrap_or_else(|| type_key.to_string());

    // 2. The tuning entries' custom clip for the item in hand
    //    (Stage 5: `ctx.tuning`, Java's tuning-config step).
    if let Some(tuning) = ctx.tuning {
        if let Some(clip) = tuning.custom_clip(item_id, &effective_type) {
            return Some(clip);
        }
    }

    // 3. The built-in type fallback table (which also covers the
    //    tuning-free path Java takes when no custom entry matches).
    if let Some(clip) = ctx
        .registry
        .resolve_type_fallback_clip(&effective_type, hand, main_arm)
    {
        return Some(clip.name().to_string());
    }

    // 4. A clip literally named by the type (custom entries name clips
    //    directly), resolved handed.
    handed_name(ctx, &effective_type, hand, main_arm)
}

/// Resolve without consuming the hand's forced type (Java's peeking
/// resolution used by `canPlay` checks).
pub fn peek_custom_clip(
    ctx: &EngineCtx,
    iam: &ItemAnimationManager,
    type_key: &str,
    hand: Hand,
    main_arm: super::Arm,
    item_id: &str,
) -> Option<String> {
    let effective_type = iam
        .forced_type(hand)
        .map(str::to_string)
        .unwrap_or_else(|| type_key.to_string());
    if let Some(tuning) = ctx.tuning {
        if let Some(clip) = tuning.custom_clip(item_id, &effective_type) {
            return Some(clip);
        }
    }
    if let Some(clip) = ctx
        .registry
        .resolve_type_fallback_clip(&effective_type, hand, main_arm)
    {
        return Some(clip.name().to_string());
    }
    handed_name(ctx, &effective_type, hand, main_arm)
}

/// True when the type means anything at all for this hand (Java's
/// `hasCustomClip` / fallback existence checks).
pub fn has_custom_clip(
    ctx: &EngineCtx,
    type_key: &str,
    hand: Hand,
    main_arm: super::Arm,
    item_id: &str,
) -> bool {
    ctx.registry.has_type_fallback_clip(type_key)
        || handed_name(ctx, type_key, hand, main_arm).is_some()
        || ctx
            .tuning
            .is_some_and(|tuning| tuning.custom_clip(item_id, type_key).is_some())
}

/// The normalized comparison key two types are compared by (Java
/// compares types through the same normalization as the alias table).
pub fn same_type(a: &str, b: &str) -> bool {
    normalize_type_key(a) == normalize_type_key(b)
}
