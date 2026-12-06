//! Port of `punchy.client.api.Moments`: the moment bus. A
//! *moment* is a named, valued event in the player's life
//! (`hurt`, `land`, `examplemod:cast`, a clip marker, …) that
//! flows: fire → queue → (next tick start) listener dispatch →
//! pack moment definitions (`Def`) that re-fire derived moments
//! → bindings that play clips / sounds / camera kicks.
//!
//! Java's statics become module state in a `thread_local` (the
//! engine is single-threaded game state, like the rest of this
//! port). `Engine.tick()` / `Engine.running()` /
//! `Engine.dataWantsMoments()` are this port's
//! [`engine`](super::engine) functions of the same names. The
//! neighbours Java calls directly are likewise the port's own
//! modules: [`variables`](super::variables),
//! [`camera_kicks`](super::camera_kicks),
//! [`diagnostics`](super::diagnostics), the engine bridge
//! (`engine::bridge()`), and `clip_events::state()` for the
//! played-clip lookup. Two seams remain hooks, set by the
//! integrator: the game facts the edge detector samples
//! (`set_game_facts`, Java's `ApiRegistry.facts()`), the
//! condition facts pack definitions test against
//! (`set_condition_facts_hook`; defaults to an empty
//! `conditions::Facts`), and the binding-sound player
//! (`set_sound_hook`, Java's `ClipSounds.playBinding`, which
//! lives with the sound group's binding table).
//!
//! Listener dispatch goes through [`kind::call`], which carries
//! Java's busy guard, budget timing, and catch-and-drop.
//! Divergence: the public `Moment` listeners receive is passed
//! by value (the public API's `MomentListener` shape), so a
//! listener's `cancel()` lands on its own copy and cannot be
//! read back here; `input` therefore reports cancellation only
//! from the internal moment's flag, which no listener can set
//! in this shape. Java's listener could cancel the shared
//! moment object.
//!
//! Hand values follow PunchyApi: 0 = no hand, 1 = main, 2 = off.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use serde_json::Value;

use crate::api::punchy_api::Moment;
use crate::client::state::snapshot::ItemSnapshot;

use super::conditions::{Cond, Facts};
use super::game_facts::GameFacts;
use super::kind;
use super::moment_subscription::MomentSubscription;
use super::{camera_kicks, clip_events, diagnostics, edges, engine, kinds, variables};

/// Queue capacity (Java's `QUEUE_LIMIT`): beyond it the oldest
/// queued moment is dropped.
pub const QUEUE_LIMIT: usize = 32;
/// How deep pack definitions may chain (Java's `MAX_MADE_DEPTH`).
pub const MAX_MADE_DEPTH: i32 = 4;
/// Ticks conditions stay unsettled after a respawn (Java's
/// `CONDITION_SETTLE_TICKS`).
pub const CONDITION_SETTLE_TICKS: i64 = 20;

const DROP_LOG_NANOS: i64 = 60_000_000_000;

/// The input moments (Java's `INPUT` set).
pub fn is_input(name: &str) -> bool {
    matches!(
        name,
        "attack" | "use" | "mine_start" | "mine_stop" | "inspect" | "trigger"
    )
}

/// Moments whose played clip is attached on delivery (Java's
/// `PLAYED`).
const PLAYED: &[&str] = &[
    "critical_hit",
    "bow_shot",
    "crossbow_shot",
    "trident_throw",
    "shield_block",
    "consume_start",
    "equip_out",
    "equip_in",
    "put_out_fire",
    "wake_up",
    "dry_out",
    "spear_stage",
    "charge_throw",
];

/// Java's `Moments.Def`: a pack moment definition — when a
/// moment named in `from` fires with a value in `[min, max]`
/// (and `when` holds), a new moment `name` is made from it; or,
/// when `edge` is set, the moment is made when the edge
/// condition flips the way `edge_is_start` selects. `state` is
/// the edge tracker (-1 unsettled, 0/1 last value), reset by
/// `reset` / `settle_conditions`. This is the
/// `kinds::MOMENT_DEFS` registry's value type.
#[derive(Clone)]
pub struct Def {
    pub name: String,
    pub from: Vec<String>,
    pub min: f64,
    pub max: f64,
    pub when: Option<Cond>,
    pub edge: Option<Cond>,
    pub edge_is_start: bool,
    pub state: Cell<i32>,
}

impl Def {
    /// Java's `Def` constructor (called by the rule loader).
    pub fn new(
        name: String,
        from: Vec<String>,
        min: f64,
        max: f64,
        when: Option<Cond>,
        edge: Option<Cond>,
        edge_is_start: bool,
    ) -> Self {
        Self {
            name,
            from,
            min,
            max,
            when,
            edge,
            edge_is_start,
            state: Cell::new(-1),
        }
    }

    /// Java's `Def.feeds`: this definition makes its moment
    /// from `m`, tested against the current condition facts.
    pub fn feeds(&self, m: &MomentImpl, facts: &Facts) -> bool {
        if !self.from.iter().any(|name| name == &m.name) || m.name == self.name {
            return false;
        }
        if m.value < self.min || m.value > self.max {
            return false;
        }
        self.when.as_ref().is_none_or(|when| when.test_with(facts))
    }
}

/// Java's `Moments.Binding`: one binding a moment can play —
/// a clip (by binding id) with priority and cooldown, plus an
/// optional camera kick and sound (kept as the JSON values the
/// pack data carried, as in Java).
#[derive(Clone, Debug)]
pub struct Binding {
    pub priority: i32,
    pub main_hand: bool,
    pub id: String,
    pub clip: Option<String>,
    pub cooldown: f64,
    pub kick: Option<Value>,
    pub sound: Option<Value>,
}

/// Java's `Moments.MomentImpl`: the internal moment. Listeners
/// see it converted to the public `Moment` (see `to_public`).
#[derive(Clone, Debug)]
pub struct MomentImpl {
    pub name: String,
    /// 0 = no hand, 1 = main, 2 = off.
    pub hand: i32,
    pub value: f64,
    pub detail: Option<String>,
    pub source: String,
    pub clip: Option<String>,
    pub cancelable: bool,
    pub canceled: bool,
    pub listeners_done: bool,
}

impl MomentImpl {
    pub fn new(
        name: String,
        hand: i32,
        value: f64,
        detail: Option<String>,
        source: &str,
        clip: Option<String>,
        cancelable: bool,
    ) -> Self {
        Self {
            name,
            hand,
            value,
            detail,
            source: source.to_string(),
            clip,
            cancelable,
            canceled: false,
            listeners_done: false,
        }
    }

    /// Java's `MomentImpl.cancel()`: only cancelable moments
    /// (inputs) can be canceled.
    pub fn cancel(&mut self) {
        if self.cancelable {
            self.canceled = true;
        }
    }

    /// The public `Moment` for listeners. `stack` resolves the
    /// hand's held stack through the game facts, as in Java
    /// (empty when the hand is 0 or no facts are installed).
    pub fn to_public(&self, facts: Option<&dyn GameFacts>) -> Moment {
        let mut moment = Moment::new(self.name.clone(), self.hand, self.value);
        moment.detail = self.detail.clone().unwrap_or_default();
        moment.clip = self.clip.clone().unwrap_or_default();
        moment.source = self.source.clone();
        moment.cancelable = self.cancelable;
        if self.canceled {
            moment.cancel();
        }
        if self.hand != 0 {
            if let Some(facts) = facts {
                if let Some(player) = facts.local_player() {
                    let player = player.clone();
                    if let Some(stack) = facts.held_stack(&player, self.hand == 1) {
                        moment.stack = stack;
                    }
                }
            }
        }
        moment
    }

    /// Java's `MomentImpl.toString()`.
    pub fn describe(&self) -> String {
        let hand = match self.hand {
            1 => " main",
            2 => " off",
            _ => "",
        };
        let detail = match &self.detail {
            Some(detail) => format!(" {detail}"),
            None => String::new(),
        };
        format!(
            "{}{} value {}{} ({})",
            self.name, hand, self.value, detail, self.source
        )
    }
}

struct Candidate {
    moment: MomentImpl,
    binding: Binding,
}

#[derive(Default)]
struct State {
    queue: VecDeque<MomentImpl>,
    last: HashMap<String, i64>,
    cooldowns: HashMap<String, i64>,
    /// name → [count, hand, tick] (Java's `PULSES`).
    pulses: HashMap<String, [i64; 3]>,
    /// emitter key → (moment name → pulse count seen).
    seen: HashMap<u64, HashMap<String, i64>>,
    dropped_log_at: i64,
    dropped: i64,
    source_override: Option<String>,
    quiet: i32,
    binding_reason: Option<String>,
    conditions_settle_at: i64,
    game_facts: Option<Rc<dyn GameFacts>>,
    condition_facts_hook: Option<Rc<dyn Fn() -> Facts>>,
    sound_hook: Option<Rc<dyn Fn(&Value, Option<&str>, bool)>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

/// Install the game facts the edge detector samples and
/// `MomentImpl::stack` resolves through (Java's
/// `ApiRegistry.facts()`).
pub fn set_game_facts(facts: Option<Rc<dyn GameFacts>>) {
    with_state(|s| s.game_facts = facts);
}

/// Install the condition-facts source pack definitions test
/// against (Java reads the live client inside `Cond.test()`).
pub fn set_condition_facts_hook(hook: Option<Rc<dyn Fn() -> Facts>>) {
    with_state(|s| s.condition_facts_hook = hook);
}

/// Install the binding-sound player (Java's
/// `ClipSounds.playBinding(sound, clip, mainHand)`).
pub fn set_sound_hook(hook: Option<Rc<dyn Fn(&Value, Option<&str>, bool)>>) {
    with_state(|s| s.sound_hook = hook);
}

fn condition_facts() -> Facts {
    let hook = with_state(|s| s.condition_facts_hook.clone());
    hook.map(|hook| hook()).unwrap_or_default()
}

fn game_facts() -> Option<Rc<dyn GameFacts>> {
    with_state(|s| s.game_facts.clone())
}

/// The engine tick (Java's `Engine.tick()`), re-exported for
/// the modules that stamp by tick.
pub fn tick() -> i64 {
    engine::tick()
}

/// Whether the engine is running (Java's `Engine.running()`).
pub fn running() -> bool {
    engine::running()
}

/// Java's `Moments.nameOf`: trim, lower-case, and strip one
/// leading `punchy:` namespace.
pub fn name_of(raw: &str) -> String {
    let s = raw.trim().to_ascii_lowercase();
    s.strip_prefix("punchy:").map(str::to_string).unwrap_or(s)
}

/// Java's `watch`: a no-op observation hook in this build.
pub fn watch(_name: &str) {}

/// Java's `lastFired(name)`: the nano stamp of the name's last
/// firing, 0 when never.
pub fn last_fired(name: &str) -> i64 {
    with_state(|s| s.last.get(name).copied().unwrap_or(0))
}

/// Java's `fireFromMod`: a mod fires its own moment. The name
/// must be namespaced (`examplemod:cast`); Java throws
/// `IllegalArgumentException` otherwise — here an `Err` with
/// the same message. Fires only while the engine runs.
pub fn fire_from_mod(name: &str, hand: i32, value: f64) -> Result<(), String> {
    let s = name_of(name);
    if s.is_empty() || !s.contains(':') {
        return Err(format!(
            "a moment a mod fires needs a namespace, such as examplemod:cast: {name}"
        ));
    }
    if running() {
        enqueue(MomentImpl::new(s, hand, value, None, "mod", None, false));
    }
    Ok(())
}

/// Java's `fireOwn`: Punchy itself fires a moment (the edge
/// detector and the state machines call this).
pub fn fire_own(name: &str, hand: i32, value: f64, detail: Option<&str>) {
    enqueue(MomentImpl::new(
        name.to_string(),
        hand,
        value,
        detail.map(str::to_string),
        "punchy",
        None,
        false,
    ));
}

/// Java's `marker`: a clip marker moment — listeners are
/// dispatched immediately, then the moment is queued for
/// delivery like any other.
pub fn marker(name: &str, hand: i32, time: f64, clip: Option<&str>) {
    let mut m = MomentImpl::new(
        name.to_string(),
        hand,
        time,
        None,
        "marker",
        clip.map(str::to_string),
        false,
    );
    dispatch_listeners(&mut m);
    m.listeners_done = true;
    enqueue(m);
}

/// Java's `input`: fire a cancelable input moment. Listeners
/// dispatch immediately; returns true when the moment was
/// canceled (the caller then swallows the underlying action —
/// see the module doc's cancellation divergence). While quiet,
/// or when nothing wants moments, the input is only stamped
/// (for `pulsed`) and not delivered.
pub fn input(name: &str, hand: i32, value: f64, detail: Option<&str>) -> bool {
    if with_state(|s| s.quiet) > 0 {
        return false;
    }
    if !wanted() {
        stamp(name, hand);
        return false;
    }
    if !running() {
        return false;
    }
    let source = with_state(|s| s.source_override.clone()).unwrap_or_else(|| "punchy".to_string());
    let mut m = MomentImpl::new(
        name.to_string(),
        hand,
        value,
        detail.map(str::to_string),
        &source,
        None,
        true,
    );
    dispatch_listeners(&mut m);
    m.listeners_done = true;
    if m.canceled {
        diagnostics::moment(&m.describe(), true);
        return true;
    }
    enqueue(m);
    false
}

/// Java's `played`: a moment for something that already played
/// (not cancelable); stamped only when nothing wants moments.
pub fn played(name: &str, hand: i32, value: f64) {
    if with_state(|s| s.quiet) > 0 {
        return;
    }
    if !wanted() {
        stamp(name, hand);
    } else if running() {
        enqueue(MomentImpl::new(
            name.to_string(),
            hand,
            value,
            None,
            "punchy",
            None,
            false,
        ));
    }
}

/// Java's `quiet(on)`: nesting counter that silences `input`
/// and `played` while positive.
pub fn quiet(on: bool) {
    with_state(|s| s.quiet = (s.quiet + if on { 1 } else { -1 }).max(0));
}

/// Java's `sourceOverride`: the source name inputs fired while
/// it is set carry instead of `punchy`.
pub fn source_override(source: Option<String>) {
    with_state(|s| s.source_override = source);
}

/// Java's `listen`: subscribe a listener under a prefix
/// (normalized with `name_of`). Registration acceptance (the
/// API's disabled-ids gate, Java's `ApiRegistry.accepted`) is
/// the caller's, as in the public API's own registration path.
pub fn listen(id: &str, prefix: &str, listener: crate::api::punchy_api::MomentListener) {
    kinds::MOMENT_LISTENERS.put(id, MomentSubscription::new(name_of(prefix), listener));
}

/// Java's `reset`: clear the queue, cooldowns and edge state,
/// and unsettle the pack conditions.
pub fn reset() {
    with_state(|s| {
        s.queue.clear();
        s.cooldowns.clear();
        s.conditions_settle_at = 0;
    });
    edges::reset();
    forget_conditions();
}

/// Java's `settleConditions`: after a respawn, condition edges
/// stay quiet for `CONDITION_SETTLE_TICKS` ticks.
pub fn settle_conditions() {
    with_state(|s| s.conditions_settle_at = engine::tick() + CONDITION_SETTLE_TICKS);
    forget_conditions();
}

fn forget_conditions() {
    for reg in kinds::MOMENT_DEFS.list() {
        reg.value.state.set(-1);
    }
}

/// Java's `takeBindingReason`: the `moment:<name>` reason of
/// the binding played since the last take, if any.
pub fn take_binding_reason() -> Option<String> {
    with_state(|s| s.binding_reason.take())
}

/// Java's `pulsed(emitter, raw)`: has a moment matching `raw`
/// pulsed within the last 2 ticks, not yet seen by this
/// emitter? `emitter` is an opaque identity key (Java compares
/// the emitter object by identity in a weak map). A `_left` /
/// `_right` suffix selects the arm: the pulse's hand must match
/// the suffix side given the player's handedness
/// (`left_handed`, Java's sampled `leftHanded`, here read from
/// the installed game facts' sample).
pub fn pulsed(emitter: u64, raw: &str) -> bool {
    let left_handed = game_facts().is_some_and(|facts| {
        let mut sample = super::game_facts::Sample::default();
        facts.sample(&mut sample) && sample.left_handed
    });
    with_state(|s| {
        if s.pulses.is_empty() {
            return false;
        }
        let name = name_of(raw);
        let mut arm = 0_i64;
        let mut base = name.clone();
        let mut pulse = s.pulses.get(&name).copied();
        if pulse.is_none() {
            if let Some(stripped) = name.strip_suffix("_left") {
                base = stripped.to_string();
                arm = 1;
            } else if let Some(stripped) = name.strip_suffix("_right") {
                base = stripped.to_string();
                arm = 2;
            }
            pulse = if arm == 0 {
                None
            } else {
                s.pulses.get(&base).copied()
            };
        }
        let Some(pulse) = pulse else { return false };
        if engine::tick() - pulse[2] > 2 {
            return false;
        }
        let seen = s.seen.entry(emitter).or_default();
        if seen.get(&name).copied() == Some(pulse[0]) {
            return false;
        }
        seen.insert(name.clone(), pulse[0]);
        if arm != 0 && pulse[1] != 0 {
            let flag1 = (arm == 1) == left_handed;
            return flag1 == (pulse[1] == 1);
        }
        true
    })
}

/// Java's `tickStart`: run the edge detector, fire condition
/// edges, then drain the queue and deliver every moment,
/// playing the winning bindings. Called by
/// [`engine`](super::engine)'s tick start; a detector failure
/// is caught and reported like Java's
/// `Engine.failed("state edges", …)`.
pub fn tick_start() {
    with_state(|s| s.binding_reason = None);
    if let Some(facts) = game_facts() {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            edges::detect(&*facts);
        }));
        if result.is_err() {
            engine::failed("state edges", "edge detector panicked");
        }
    }
    condition_edges();
    let drained: Vec<MomentImpl> = with_state(|s| s.queue.drain(..).collect());
    let mut candidates: Vec<Candidate> = Vec::new();
    for m in drained {
        let m = with_played_clip(m);
        deliver(m, &mut candidates, 0);
    }
    if !candidates.is_empty() {
        play(&candidates);
    }
}

/// Java's `deliverMade`: deliver a moment a pack definition's
/// edge just made.
fn deliver_made(name: &str) {
    let m = MomentImpl::new(name.to_string(), 0, 1.0, None, "pack", None, false);
    with_state(|s| s.last.insert(name.to_string(), now_nanos()));
    let mut candidates = Vec::new();
    deliver(m, &mut candidates, 1);
    if !candidates.is_empty() {
        play(&candidates);
    }
}

fn wanted() -> bool {
    !kinds::MOMENT_LISTENERS.is_empty()
        || !kinds::MOMENT_DEFS.is_empty()
        || !kinds::CAMERA_KICKS.is_empty()
        || !kinds::PACK_VARIABLES.is_empty()
        || engine::data_wants_moments()
}

fn now_nanos() -> i64 {
    super::budget::nanos()
}

fn stamp(name: &str, hand: i32) {
    if !running() {
        return;
    }
    let now = now_nanos();
    with_state(|s| {
        s.last.insert(name.to_string(), now);
        let tick = engine::tick();
        s.pulses
            .entry(name.to_string())
            .and_modify(|p| {
                p[0] += 1;
                p[1] = hand as i64;
                p[2] = tick;
            })
            .or_insert([1, hand as i64, tick]);
    });
}

fn enqueue(m: MomentImpl) {
    let now = now_nanos();
    with_state(|s| {
        s.last.insert(m.name.clone(), now);
        if s.queue.len() >= QUEUE_LIMIT {
            s.queue.pop_front();
            s.dropped += 1;
            if now - s.dropped_log_at > DROP_LOG_NANOS {
                s.dropped_log_at = now;
                log::warn!(
                    "Punchy API: more than {} moments waited for delivery, so {} older ones were dropped",
                    QUEUE_LIMIT,
                    s.dropped
                );
                s.dropped = 0;
            }
        }
        s.queue.push_back(m);
    });
}

fn with_played_clip(m: MomentImpl) -> MomentImpl {
    if m.clip.is_some() || m.source != "punchy" || !PLAYED.contains(&m.name.as_str()) {
        return m;
    }
    if m.name == "shield_block" {
        return m;
    }
    let state = clip_events::state();
    let clip = state
        .clip("action")
        .or_else(|| state.clip("overlay"))
        .map(|clip| clip.name.clone());
    match clip {
        Some(clip) => MomentImpl {
            clip: Some(clip),
            ..m
        },
        None => m,
    }
}

fn deliver(m: MomentImpl, candidates: &mut Vec<Candidate>, level: i32) {
    let mut m = m;
    if !m.listeners_done {
        m.listeners_done = true;
        dispatch_listeners(&mut m);
    }
    diagnostics::moment(&m.describe(), false);
    with_state(|s| {
        let tick = engine::tick();
        s.pulses
            .entry(m.name.clone())
            .and_modify(|p| {
                p[0] += 1;
                p[1] = m.hand as i64;
                p[2] = tick;
            })
            .or_insert([1, m.hand as i64, tick]);
    });
    if m.name == "respawn" {
        variables::reset_counters();
    }
    variables::on_moment(&m.name, m.value);
    if level < MAX_MADE_DEPTH && !kinds::MOMENT_DEFS.is_empty() {
        let facts = condition_facts();
        for reg in kinds::MOMENT_DEFS.list() {
            let def = &reg.value;
            if def.edge.is_none() && def.feeds(&m, &facts) {
                let made = MomentImpl::new(
                    def.name.clone(),
                    m.hand,
                    m.value,
                    m.detail.clone(),
                    "pack",
                    m.clip.clone(),
                    false,
                );
                with_state(|s| s.last.insert(made.name.clone(), now_nanos()));
                deliver(made, candidates, level + 1);
            }
        }
    }
    camera_kicks::on_moment(&m.name, m.value);
    if let Some(bridge) = engine::bridge() {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            bridge.moment_delivered(&m.name, m.hand);
            bridge.bindings(&m.name, m.hand, m.value)
        }));
        match result {
            Ok(bindings) => {
                for binding in bindings {
                    candidates.push(Candidate {
                        moment: m.clone(),
                        binding,
                    });
                }
            }
            Err(_) => {
                log::warn!(
                    "Punchy API: could not look up the moment bindings of {}",
                    m.name
                );
            }
        }
    }
}

fn dispatch_listeners(m: &mut MomentImpl) {
    if kinds::MOMENT_LISTENERS.is_empty() {
        return;
    }
    let flag = super::api_registry::built_in_mod_support();
    let facts = game_facts();
    for reg in kinds::MOMENT_LISTENERS.list() {
        if !reg.counts(flag) || !reg.value.hears(&m.name) {
            continue;
        }
        let public = m.to_public(facts.as_deref());
        let _ = kind::call(&kinds::MOMENT_LISTENERS, &reg, |sub| {
            (sub.listener)(public.clone());
        });
    }
}

fn play(candidates: &[Candidate]) {
    let now = now_nanos();
    let mut chosen: Option<&Candidate> = None;
    for candidate in candidates {
        let binding = &candidate.binding;
        let key = format!(
            "{}{}",
            binding.id,
            if binding.main_hand { "@main" } else { "@off" }
        );
        if binding.cooldown > 0.0 {
            let cooling = with_state(|s| s.cooldowns.get(&key).copied());
            if let Some(last) = cooling {
                if now - last < (binding.cooldown * 1.0e9) as i64 {
                    diagnostics::binding(&format!(
                        "{} -> {}: skipped, cooling down",
                        candidate.moment.name, binding.id
                    ));
                    continue;
                }
            }
        }
        if chosen.is_none_or(|c| binding.priority > c.binding.priority) {
            chosen = Some(candidate);
        }
    }
    let Some(candidate) = chosen else { return };
    let binding = &candidate.binding;
    let key = format!(
        "{}{}",
        binding.id,
        if binding.main_hand { "@main" } else { "@off" }
    );
    with_state(|s| {
        s.cooldowns.insert(key, now);
    });
    if let Some(kick) = &binding.kick {
        camera_kicks::fire(kick, candidate.moment.value);
    }
    if let Some(sound) = &binding.sound {
        if let Some(hook) = with_state(|s| s.sound_hook.clone()) {
            hook(sound, binding.clip.as_deref(), binding.main_hand);
        }
    }
    if let Some(clip) = &binding.clip {
        if !clip.is_empty() {
            with_state(|s| {
                s.binding_reason = Some(format!("moment:{}", candidate.moment.name));
            });
            if let Some(bridge) = engine::bridge() {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    bridge.play_binding(binding.main_hand, &binding.id);
                }));
                if result.is_err() {
                    log::warn!(
                        "Punchy API: could not play the moment binding {}",
                        binding.id
                    );
                }
            }
        }
    }
    diagnostics::binding(&format!(
        "{} -> {} ({}), priority {}, {} hand",
        candidate.moment.name,
        binding.id,
        binding.clip.as_deref().unwrap_or("kick only"),
        binding.priority,
        if binding.main_hand { "main" } else { "off" }
    ));
    if candidates.len() > 1 {
        for other in candidates {
            if !std::ptr::eq(other, candidate) {
                diagnostics::binding(&format!(
                    "{} -> {}: skipped, a binding of higher priority played",
                    other.moment.name, other.binding.id
                ));
            }
        }
    }
}

fn condition_edges() {
    if kinds::MOMENT_DEFS.is_empty() {
        return;
    }
    let settling = engine::tick() < with_state(|s| s.conditions_settle_at);
    let facts = condition_facts();
    for reg in kinds::MOMENT_DEFS.list() {
        let def = &reg.value;
        let Some(edge) = &def.edge else { continue };
        let value =
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| edge.test_with(&facts)))
            {
                Ok(value) => value,
                Err(_) => {
                    kinds::MOMENT_DEFS.drop_reg(&reg);
                    continue;
                }
            };
        let previous = def.state.get();
        def.state.set(if value { 1 } else { 0 });
        if !settling
            && previous >= 0
            && previous != def.state.get()
            && (if def.edge_is_start { value } else { !value })
        {
            deliver_made(&def.name);
        }
    }
}

/// The held stack a moment's hand names, for the public
/// `Moment::stack` shape (Java's `MomentImpl.stack()`).
pub fn stack_for(hand: i32) -> ItemSnapshot {
    if hand == 0 {
        return ItemSnapshot::default();
    }
    let Some(facts) = game_facts() else {
        return ItemSnapshot::default();
    };
    let Some(player) = facts.local_player().cloned() else {
        return ItemSnapshot::default();
    };
    facts.held_stack(&player, hand == 1).unwrap_or_default()
}
