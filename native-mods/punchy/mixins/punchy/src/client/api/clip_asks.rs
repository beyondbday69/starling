//! Port of `punchy.client.api.ClipAsks`: the questions the engine
//! asks the API before and while a clip plays — may this clip
//! start (protection, arm claims, `ClipFilter`s), how fast should
//! it play (`ClipSpeedLook`s), and the protected/followed
//! playback state API-driven clips maintain.
//!
//! The registries are read exactly as in Java (`kinds::CLIP_FILTERS`,
//! `kinds::CLIP_SPEED`, `kinds::ARM_CLAIMS`), and each callback
//! runs through `kind::call`, which owns the busy/budget/drop
//! bookkeeping. The one shared query object Java reuses is built
//! per filter here — the public `ClipQuery` is a value — with the
//! same contents Java's `Query.set` + accessors produce:
//! `stack()` is the held stack of the resolved main-hand side
//! (empty when there is none), and `mainHand()` resolves the
//! known hand, else derives it from the arms and the player's
//! handedness. The held-stack and handedness reads are the
//! caller's, as Java's are `GameFacts` reads.

use std::cell::Cell;

use crate::api::punchy_api::ClipQuery;
use crate::client::state::snapshot::ItemSnapshot;

use super::{api_registry, arm_claims, clip_events, kind, kinds};

thread_local! {
    static ASKING: Cell<bool> = const { Cell::new(false) };
    static PROTECTED_TICKET: Cell<i64> = const { Cell::new(0) };
    static PROTECTED_ARMS: Cell<i32> = const { Cell::new(0) };
    static PROTECTED_PRIORITY: Cell<i32> = const { Cell::new(0) };
    static FOLLOWED_PLAYBACK: Cell<i64> = const { Cell::new(0) };
    static FOLLOWED_PROGRESS: Cell<f32> = const { Cell::new(0.0) };
}

/// Java's `watchingStarts()`: anything (protection, filters, arm
/// claims) can veto or observe a clip start, so the engine must
/// ask.
pub fn watching_starts() -> bool {
    PROTECTED_TICKET.with(|ticket| ticket.get()) != 0
        || !kinds::CLIP_FILTERS.is_empty()
        || !kinds::ARM_CLAIMS.is_empty()
}

/// Java's `ClipAsks.protect` (called when an API clip request
/// with protection starts).
pub fn protect(ticket: i64, arms: i32, priority: i32) {
    PROTECTED_TICKET.with(|cell| cell.set(ticket));
    PROTECTED_ARMS.with(|cell| cell.set(arms));
    PROTECTED_PRIORITY.with(|cell| cell.set(priority));
}

/// Java's `ClipAsks.follow`: a playing API clip follows an
/// external progress source.
pub fn follow(playback: i64, progress: f32) {
    FOLLOWED_PLAYBACK.with(|cell| cell.set(playback));
    FOLLOWED_PROGRESS.with(|cell| cell.set(progress));
}

/// Java's `ClipAsks.stopFollowing`.
pub fn stop_following() {
    FOLLOWED_PLAYBACK.with(|cell| cell.set(0));
}

/// Java's `ClipAsks.following(playback)`.
pub fn following(playback: i64) -> bool {
    playback != 0 && FOLLOWED_PLAYBACK.with(|cell| cell.get()) == playback
}

/// Java's `ClipAsks.followSpeed`: the playback speed that moves
/// `time` toward the followed progress point of a clip of
/// `length`, clamped to [0, 20].
pub fn follow_speed(time: f32, length: f32, step: f32, time_scale: f32) -> f32 {
    let progress = FOLLOWED_PROGRESS.with(|cell| cell.get());
    let target = progress.clamp(0.0, 1.0) * length;
    let speed = (target - time) / (step.max(1.0e-4) * time_scale.max(1.0e-4));
    speed.clamp(0.0, 20.0)
}

/// Java's `allowsStart`: may the clip start on `layer` covering
/// `arms` (bit 1 = left arm, bit 2 = right arm)? `held_stack`
/// answers the query's stack read (the held stack of a hand side),
/// `left_handed` is the player's handedness for the query's
/// `mainHand()` fallback.
pub fn allows_start(
    clip: &str,
    layer: &str,
    arms: i32,
    main_hand_known: bool,
    main_hand: bool,
    held_stack: &dyn Fn(bool) -> Option<ItemSnapshot>,
    left_handed: bool,
    player: &crate::client::state::snapshot::PlayerSnapshot,
) -> bool {
    if ASKING.with(|asking| asking.get()) {
        return true;
    }
    if PROTECTED_TICKET.with(|ticket| ticket.get()) != 0 && vetoed_by_protection(layer, arms) {
        return false;
    }
    if !kinds::ARM_CLAIMS.is_empty() && layer != "third_person" && arm_claims::claimed(arms, player)
    {
        return false;
    }
    if kinds::CLIP_FILTERS.is_empty() {
        return true;
    }
    let built_in = api_registry::built_in_mod_support();
    ASKING.with(|asking| asking.set(true));
    let mut allowed = true;
    for reg in kinds::CLIP_FILTERS.list() {
        if !reg.counts(built_in) {
            continue;
        }
        let resolved_main = resolve_main_hand(arms, main_hand_known, main_hand, left_handed);
        let query = ClipQuery {
            clip: clip.to_string(),
            layer: layer.to_string(),
            arms,
            reason: clip_events::reason_now(),
            stack: held_stack(resolved_main).unwrap_or_default(),
            main_hand: resolved_main,
        };
        match kind::call(&kinds::CLIP_FILTERS, &reg, |filter| filter(&query)) {
            Some(true) => {}
            Some(false) => {
                allowed = false;
                break;
            }
            None => {}
        }
    }
    ASKING.with(|asking| asking.set(false));
    allowed
}

/// Java's `Query.mainHand()` resolution: the known hand when the
/// caller knows it; otherwise arm 1 is the main hand exactly when
/// the player is left-handed; both/neither arms read as main.
fn resolve_main_hand(arms: i32, known: bool, main_hand: bool, left_handed: bool) -> bool {
    if known {
        return main_hand;
    }
    if arms != 1 && arms != 2 {
        return true;
    }
    (arms == 1) == left_handed
}

/// Java's `vetoedByProtection`: an `action`-layer start from a
/// different ticket, overlapping the protected arms, at no higher
/// priority than the protected clip's — unless the start is the
/// protection owner's own API reason.
fn vetoed_by_protection(layer: &str, arms: i32) -> bool {
    if layer != "action" {
        return false;
    }
    let ticket = PROTECTED_TICKET.with(|cell| cell.get());
    if clip_events::playback_of_ticket(ticket) == 0 {
        PROTECTED_TICKET.with(|cell| cell.set(0));
        return false;
    }
    if clip_events::ticket_now() == ticket {
        return false;
    }
    let protected_arms = PROTECTED_ARMS.with(|cell| cell.get());
    if arms & protected_arms == 0 {
        return false;
    }
    if clip_events::reason_now().starts_with("api:") && clip_events::owned_by_caller(ticket) {
        return false;
    }
    clip_events::priority_now() <= PROTECTED_PRIORITY.with(|cell| cell.get())
}

/// Java's `speedFactor`: the product of every counting speed
/// look's factor (each clamped to [0, 10], NaN ignored), itself
/// clamped to [0, 10]; 1 when there is nothing to ask.
pub fn speed_factor(clip: &str, layer: &str, reason: Option<&str>) -> f32 {
    if kinds::CLIP_SPEED.is_empty() {
        return 1.0;
    }
    let reason = reason.unwrap_or("unknown");
    let built_in = api_registry::built_in_mod_support();
    let mut factor = 1.0_f32;
    for reg in kinds::CLIP_SPEED.list() {
        if !reg.counts(built_in) {
            continue;
        }
        if let Some(value) = kind::call(&kinds::CLIP_SPEED, &reg, |look| look(clip, layer, reason))
        {
            if !value.is_nan() {
                factor *= value.clamp(0.0, 10.0);
            }
        }
    }
    factor.clamp(0.0, 10.0)
}

/// Java's `hasSpeedFactors`.
pub fn has_speed_factors() -> bool {
    !kinds::CLIP_SPEED.is_empty()
}
