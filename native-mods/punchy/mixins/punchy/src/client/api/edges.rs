//! Port of `punchy.client.api.Edges`: the state-edge detector.
//! Each tick it samples the game facts into `NOW`, diffs against
//! `PREV`, and fires the moments the transitions name: `hurt` /
//! `heal` (by health delta), `jump`, `land` (valued by the fall
//! peak tracked while airborne), `level_up`, `item_break` (a
//! near-break item vanishing from a hand), `swap_hands`,
//! `slot_change`, and the paired on/off edges for water, eye in
//! water, fire, screen and sleep. A new player object settles
//! the pack conditions and fires `respawn`; a new level or the
//! first sample only re-baselines. While the player is dead the
//! sample is remembered without firing.
//!
//! Java's statics become module state in a `thread_local`;
//! `ApiRegistry.facts()` becomes the `facts` argument of
//! `detect` (called from `Moments::tick_start`).

use std::cell::RefCell;

use super::game_facts::{GameFacts, Sample};
use super::moments;

#[derive(Default)]
struct State {
    now: Sample,
    prev: Sample,
    have_prev: bool,
    fall_peak: f32,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Java's `Edges.reset()`.
pub fn reset() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.have_prev = false;
        state.prev.clear();
        state.fall_peak = 0.0;
    });
}

/// Java's `Edges.detect()`: sample and fire this tick's edges.
pub fn detect(facts: &dyn GameFacts) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.now.clear();
        if !facts.sample(&mut state.now) {
            state.have_prev = false;
            state.prev.clear();
            state.fall_peak = 0.0;
            return;
        }
        if !state.have_prev || state.now.level != state.prev.level {
            remember(&mut state);
            return;
        }
        if state.now.player != state.prev.player {
            // Fired outside the state borrow: settling touches
            // the moments module, which may sample again.
            let (now, prev) = (state.now.clone(), state.prev.clone());
            drop(state);
            moments::settle_conditions();
            moments::fire_own("respawn", 0, 1.0, None);
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.now = now;
                s.prev = prev;
                remember(&mut s);
            });
            return;
        }
        if state.now.dead {
            remember(&mut state);
            return;
        }
        let now = state.now.clone();
        let prev = state.prev.clone();
        let mut fall_peak = state.fall_peak;
        let health_delta = prev.health - now.health;
        if health_delta > 0.001 {
            moments::fire_own("hurt", 0, health_delta as f64, None);
        } else if health_delta < -0.001 {
            moments::fire_own("heal", 0, (-health_delta) as f64, None);
        }
        if !now.on_ground {
            fall_peak = fall_peak.max(now.fall_distance.max(prev.fall_distance));
        }
        if prev.on_ground && !now.on_ground && now.velocity_y > 0.1 {
            moments::fire_own("jump", 0, 1.0, None);
        }
        if !prev.on_ground && now.on_ground {
            moments::fire_own("land", 0, fall_peak.max(prev.fall_distance) as f64, None);
            fall_peak = 0.0;
        } else if now.on_ground {
            fall_peak = 0.0;
        }
        if now.xp_level > prev.xp_level {
            moments::fire_own("level_up", 0, now.xp_level as f64, None);
        }
        let same_slot = now.slot == prev.slot;
        if same_slot && prev.main_near_break && prev.main_item.is_some() && now.main_item.is_none()
        {
            moments::fire_own("item_break", 1, 1.0, None);
        }
        if prev.off_near_break && prev.off_item.is_some() && now.off_item.is_none() {
            moments::fire_own("item_break", 2, 1.0, None);
        }
        if same_slot
            && prev.main_item != prev.off_item
            && now.main_item == prev.off_item
            && now.off_item == prev.main_item
        {
            moments::fire_own("swap_hands", 0, 1.0, None);
        }
        if !same_slot {
            moments::fire_own("slot_change", 0, now.slot as f64, None);
        }
        edge("enter_water", "leave_water", prev.in_water, now.in_water);
        edge("submerge", "surface", prev.eye_in_water, now.eye_in_water);
        edge("ignite", "extinguish", prev.on_fire, now.on_fire);
        edge(
            "screen_open",
            "screen_close",
            prev.screen_open,
            now.screen_open,
        );
        edge("sleep_start", "sleep_end", prev.sleeping, now.sleeping);
        state.fall_peak = fall_peak;
        remember(&mut state);
    });
}

/// Java's `edge(on, off, before, now)`.
fn edge(on: &str, off: &str, before: bool, now: bool) {
    if now && !before {
        moments::fire_own(on, 0, 1.0, None);
    } else if !now && before {
        moments::fire_own(off, 0, 1.0, None);
    }
}

/// Java's `remember()`: `PREV` becomes `NOW`, field by field.
fn remember(state: &mut State) {
    state.prev = state.now.clone();
    state.have_prev = true;
}
