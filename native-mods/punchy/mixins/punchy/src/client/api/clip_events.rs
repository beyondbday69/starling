//! Port of `punchy.client.api.ClipEvents`: the clip event and
//! state machinery behind the public API — the current *reason* a
//! clip is starting (and its priority), the ticket ↔ playback
//! bookkeeping for API-requested clips, the per-tick diff that
//! turns layer playbacks into `start` / `stop` / `finish` / `loop`
//! / `hold` events for `ClipListener`s, the timeline markers those
//! playbacks cross (fed to the moments module), and the per-tick
//! state snapshot the API's `state()` returns.
//!
//! The engine seam is the sibling `engine_bridge` module:
//! [`tick_end`] takes the bridge and its `Sample` exactly as
//! Java's `tickEnd(EngineBridge, Sample)` does, reads the engine
//! tick from `engine::tick()`, delivers events through
//! `kinds::CLIP_LISTENERS` (via `kind::call`, which owns the
//! busy/budget/drop bookkeeping) and reports crossed markers to
//! `moments::marker` with Java's handedness translation. The
//! state snapshot implements the public API's `State` trait
//! (`crate::api::punchy_api`), so [`state`] returns it directly.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use crate::api::punchy_api;
use crate::client::animation::data::animation_clip::AnimationClip;

use super::engine_bridge::{EngineBridge, Layer, Sample};
use super::{api_registry, conditions, engine, kind, kinds, moments};

/// The layer indices and names (Java's `ACTION` / `OVERLAY`).
pub const LAYERS: [&str; 2] = ["action", "overlay"];

/// One clip event, as delivered (Java's `ClipEvents.Event`).
/// Listeners receive the public API's `punchy_api::ClipEvent`
/// value built from this (see [`tick_end`]'s delivery).
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub phase: String,
    pub clip: Option<String>,
    pub layer: String,
    pub arms: i32,
    pub playback: i64,
    pub ticket: i64,
    pub time: f32,
    pub length: f32,
    pub reason: String,
    pub next: Option<String>,
}

impl Event {
    /// The public event value a listener receives (Java hands out
    /// its shared `EVENT`, overwritten per listener; the port's
    /// listener shape takes the value, so each delivery builds
    /// one — the fields are identical).
    fn to_api(&self) -> punchy_api::ClipEvent {
        punchy_api::ClipEvent {
            phase: self.phase.clone(),
            clip: self.clip.clone().unwrap_or_default(),
            layer: self.layer.clone(),
            arms: self.arms,
            playback: self.playback,
            ticket: self.ticket,
            time: self.time,
            length: self.length,
            reason: self.reason.clone(),
            next: self.next.clone().unwrap_or_default(),
        }
    }
}

/// One crossed timeline marker (Java's `Marker`).
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub name: String,
    pub time: f64,
    pub clip: Option<String>,
    pub arms: i32,
}

/// Java's marker hand translation in `tickEnd`: both/neither arms
/// → 0, else 1 when the single arm is the left-handed player's
/// main-arm side, else 2.
pub fn marker_hand(arms: i32, left_handed: bool) -> i32 {
    if arms != 3 && arms != 0 {
        if (arms == 1) == left_handed { 1 } else { 2 }
    } else {
        0
    }
}

/// The per-tick state snapshot (Java's `StateImpl`), implementing
/// the public API's `State`.
#[derive(Clone, Debug, Default)]
pub struct StateSnapshot {
    pub tick: i64,
    pub active: bool,
    pub first_person: bool,
    pub left_handed: bool,
    pub action: Option<punchy_api::Clip>,
    pub overlay: Option<punchy_api::Clip>,
    pub main_phase: String,
    pub off_phase: String,
    pub main_kind: Option<String>,
    pub off_kind: Option<String>,
}

impl StateSnapshot {
    /// Java's `StateImpl.OFF`.
    pub fn off() -> StateSnapshot {
        StateSnapshot {
            tick: 0,
            active: false,
            first_person: false,
            left_handed: false,
            action: None,
            overlay: None,
            main_phase: "idle".to_string(),
            off_phase: "idle".to_string(),
            main_kind: None,
            off_kind: None,
        }
    }
}

impl punchy_api::State for StateSnapshot {
    fn tick(&self) -> i64 {
        self.tick
    }

    fn active(&self) -> bool {
        self.active
    }

    fn first_person(&self) -> bool {
        self.first_person
    }

    fn left_handed(&self) -> bool {
        self.left_handed
    }

    /// Java's `clip(layer)`: `"action"` / `"overlay"`, else none.
    fn clip(&self, layer: &str) -> Option<punchy_api::Clip> {
        match layer {
            "overlay" => self.overlay.clone(),
            "action" => self.action.clone(),
            _ => None,
        }
    }

    /// Java's `clipOn`: the clip covering the given hand's arm —
    /// action first, then overlay. (The public trait's parameter
    /// is the main-hand flag; the arm bit follows the player's
    /// handedness.)
    fn clip_on(&self, main_hand: bool) -> Option<punchy_api::Clip> {
        let arm_is_left = main_hand == self.left_handed;
        let bit = if arm_is_left { 1 } else { 2 };
        if let Some(action) = &self.action {
            if action.arms & bit != 0 {
                return Some(action.clone());
            }
        }
        match &self.overlay {
            Some(overlay) if overlay.arms & bit != 0 => Some(overlay.clone()),
            _ => None,
        }
    }

    fn equip_phase(&self, main_hand: bool) -> String {
        if main_hand {
            self.main_phase.clone()
        } else {
            self.off_phase.clone()
        }
    }

    fn kind(&self, main_hand: bool) -> String {
        let kind = if main_hand {
            &self.main_kind
        } else {
            &self.off_kind
        };
        kind.clone().unwrap_or_default()
    }

    /// Java's `is(condition)`: a pack condition text test.
    fn is(&self, condition: &str) -> bool {
        conditions::test(condition)
    }
}

#[derive(Clone, Debug)]
struct Started {
    playback: i64,
    clip: Option<String>,
    arms: i32,
    reason: String,
    ticket: i64,
    // Java's entry-time record; the port's reason/window logic reads
    // the sibling fields, so this stays write-only.
    #[allow(dead_code)]
    entry: f32,
}

#[derive(Clone, Debug, Default)]
struct Prev {
    playing: bool,
    playback: i64,
    clip: Option<String>,
    time: f32,
    length: f32,
    arms: i32,
    looping: bool,
    hold_fired: bool,
    reason: Option<String>,
    ticket: i64,
}

#[derive(Default)]
struct Inner {
    reason_now: Option<String>,
    ticket_now: i64,
    next_request_reason: Option<String>,
    next_request_ticket: i64,
    in_triggerable: bool,
    starts: [Vec<Started>; 2],
    prev: [Prev; 2],
    marker_cache:
        HashMap<usize, BTreeMap<crate::client::animation::data::math::TimeKey, BTreeSet<String>>>,
    state: Option<StateSnapshot>,
    ticket_clips: HashMap<i64, String>,
    reason_by_playback: HashMap<i64, String>,
    ticket_by_playback: HashMap<i64, i64>,
    playback_by_ticket: HashMap<i64, i64>,
    owners: HashMap<i64, String>,
    expected: Vec<(i64, String, Option<String>)>,
}

thread_local! {
    static INNER: RefCell<Inner> = RefCell::new(Inner {
        state: Some(StateSnapshot::off()),
        ..Inner::default()
    });
}

fn with_inner<R>(f: impl FnOnce(&mut Inner) -> R) -> R {
    INNER.with(|inner| f(&mut inner.borrow_mut()))
}

/// Java's `Ids.childOf`: equal, or a `/`-child of the parent.
pub fn child_of(id: &str, parent: &str) -> bool {
    id == parent
        || (id.len() > parent.len()
            && id.starts_with(parent)
            && id.as_bytes()[parent.len()] == b'/')
}

/// Java's `Ids.rootOf`: the part before the first `/`.
pub fn root_of(id: &str) -> &str {
    match id.find('/') {
        Some(i) => &id[..i],
        None => id,
    }
}

/// Java's `reasonFor`: the request reason of an engine source.
pub fn reason_for(source: Option<&str>) -> &'static str {
    match source {
        Some("ACTION_VARIATION") => "variation",
        Some("EQUIP") => "equip",
        Some("MINING") => "mining",
        Some("ATTACK") => "attack",
        Some("SUSTAINED_USE") => "use",
        Some("TWO_HANDED_USE") => "two_handed_use",
        Some("SAFETY_STOP") => "safety",
        _ => "unknown",
    }
}

/// Java's `nextRequest`: the next request runs under this reason
/// and ticket.
pub fn next_request(reason: Option<String>, ticket: i64) {
    with_inner(|inner| {
        inner.next_request_reason = reason;
        inner.next_request_ticket = ticket;
    });
}

/// Java's `bindingContext`: clip requests are being made from a
/// triggerable binding.
pub fn binding_context(on: bool) {
    with_inner(|inner| inner.in_triggerable = on);
}

/// Java's `wrapRequest`, run immediately: resolve the reason (a
/// pending `next_request` wins; else, inside a triggerable
/// binding, the binding reason `Moments.takeBindingReason`
/// supplies; else the source's reason) and run `inner` under it,
/// restoring the previous context afterwards. (Java returns a
/// deferred `Runnable`; the caller wraps `inner` in a closure of
/// its own when it needs the deferred form.)
pub fn wrap_request(source: Option<&str>, inner: impl FnOnce()) {
    let (reason, ticket) = with_inner(|inner| {
        let mut reason = inner
            .next_request_reason
            .clone()
            .unwrap_or_else(|| reason_for(source).to_string());
        if inner.in_triggerable && inner.next_request_reason.is_none() {
            if let Some(bound) = moments::take_binding_reason() {
                reason = bound;
            }
        }
        let ticket = if inner.next_request_reason.is_some() {
            inner.next_request_ticket
        } else {
            0
        };
        inner.next_request_reason = None;
        inner.next_request_ticket = 0;
        (reason, ticket)
    });
    let before_reason = enter_reason(Some(reason));
    let before_ticket = with_inner(|inner| std::mem::replace(&mut inner.ticket_now, ticket));
    inner();
    with_inner(|inner| inner.ticket_now = before_ticket);
    leave_reason(before_reason);
}

/// Java's `enterReason`: set the current reason, returning the
/// previous one.
pub fn enter_reason(reason: Option<String>) -> Option<String> {
    with_inner(|inner| std::mem::replace(&mut inner.reason_now, reason))
}

/// Java's `leaveReason`.
pub fn leave_reason(before: Option<String>) {
    with_inner(|inner| inner.reason_now = before);
}

/// Java's `reasonNow()`.
pub fn reason_now() -> String {
    with_inner(|inner| {
        inner
            .reason_now
            .clone()
            .unwrap_or_else(|| "unknown".to_string())
    })
}

/// Java's `priorityNow`: the current reason's priority.
pub fn priority_now() -> i32 {
    with_inner(|inner| match inner.reason_now.as_deref() {
        None => 0,
        Some("variation") => 10,
        Some("equip") => 20,
        Some("mining") => 60,
        Some("attack") => 70,
        Some("use") => 80,
        Some("two_handed_use") => 90,
        Some("safety") => 100,
        Some(reason) if reason.starts_with("moment:") => 80,
        Some(reason) if reason.starts_with("api:") => 70,
        Some(_) => 0,
    })
}

/// Java's `heldPriority`: the priority of an unticketed action
/// playback being held by a use reason.
pub fn held_priority() -> i32 {
    with_inner(|inner| {
        let prev = &inner.prev[0];
        if prev.playing && prev.ticket == 0 {
            match prev.reason.as_deref() {
                Some("two_handed_use") => 90,
                Some("use") => 80,
                _ => 0,
            }
        } else {
            0
        }
    })
}

/// Java's `ticketNow()`.
pub fn ticket_now() -> i64 {
    with_inner(|inner| inner.ticket_now)
}

/// Java's `started`: record a clip start on a layer (at most 16
/// queued per layer per tick; a repeat of the last playback is
/// ignored). Unknown layers are ignored.
pub fn started(layer: &str, playback: i64, clip: Option<String>, arms: i32) {
    let index = match layer {
        "overlay" => 1,
        "action" => 0,
        _ => return,
    };
    let entry = Started {
        playback,
        clip: clip.clone(),
        arms,
        reason: reason_now(),
        ticket: ticket_now(),
        entry: 0.0,
    };
    with_inner(|inner| {
        {
            let list = &mut inner.starts[index];
            if list.last().is_some_and(|last| last.playback == playback) {
                return;
            }
            if list.len() >= 16 {
                list.remove(0);
            }
            list.push(entry.clone());
        }
        if index == 0 {
            if inner.reason_by_playback.len() > 64 {
                inner.reason_by_playback.clear();
            }
            inner
                .reason_by_playback
                .insert(playback, entry.reason.clone());
        }
        if entry.ticket != 0 {
            if let Some(clip) = &entry.clip {
                inner.ticket_clips.insert(entry.ticket, clip.clone());
            }
            inner.ticket_by_playback.insert(playback, entry.ticket);
            inner.playback_by_ticket.insert(entry.ticket, playback);
            if inner.ticket_by_playback.len() > 64 {
                inner.ticket_by_playback.clear();
                inner.playback_by_ticket.clear();
                inner.ticket_by_playback.insert(playback, entry.ticket);
                inner.playback_by_ticket.insert(entry.ticket, playback);
            }
            inner
                .expected
                .retain(|(ticket, _, _)| *ticket != entry.ticket);
        }
    });
}

/// Java's `expect`: an API clip request is outstanding under this
/// ticket; if it never starts, tick end reports a `stop` for it.
pub fn expect(ticket: i64, id: &str, clip: &str) {
    with_inner(|inner| {
        inner.owners.insert(ticket, id.to_string());
        inner
            .expected
            .push((ticket, id.to_string(), Some(clip.to_string())));
    });
}

/// Java's `refused`: a no-op kept for call-site parity.
pub fn refused(_ticket: i64) {}

/// Java's `ticketsOf(id)`: the tickets owned by `id` or its
/// children.
pub fn tickets_of(id: &str) -> Vec<i64> {
    with_inner(|inner| {
        inner
            .owners
            .iter()
            .filter(|(_, owner)| child_of(owner, id))
            .map(|(ticket, _)| *ticket)
            .collect()
    })
}

/// Java's `ownedByCaller`: the current `api:` reason's root is
/// the ticket owner's root.
pub fn owned_by_caller(ticket: i64) -> bool {
    with_inner(|inner| {
        let (Some(owner), Some(reason)) = (inner.owners.get(&ticket), inner.reason_now.as_ref())
        else {
            return false;
        };
        match reason.strip_prefix("api:") {
            Some(caller) => root_of(owner) == root_of(caller),
            None => false,
        }
    })
}

/// Java's `ticketOfPlayback`.
pub fn ticket_of_playback(playback: i64) -> i64 {
    with_inner(|inner| {
        inner
            .ticket_by_playback
            .get(&playback)
            .copied()
            .unwrap_or(0)
    })
}

/// Java's `playbackOfTicket`.
pub fn playback_of_ticket(ticket: i64) -> i64 {
    with_inner(|inner| inner.playback_by_ticket.get(&ticket).copied().unwrap_or(0))
}

/// Java's `reasonOfPlayback`.
pub fn reason_of_playback(playback: i64) -> String {
    with_inner(|inner| {
        inner
            .reason_by_playback
            .get(&playback)
            .cloned()
            .unwrap_or_else(|| "unknown".to_string())
    })
}

/// Java's `clipOfTicket`.
pub fn clip_of_ticket(ticket: i64) -> Option<String> {
    with_inner(|inner| inner.ticket_clips.get(&ticket).cloned())
}

/// Java's `state()`: the current tick's state snapshot, as the
/// public API's `State`.
pub fn state() -> Rc<dyn punchy_api::State> {
    with_inner(|inner| {
        Rc::new(inner.state.clone().unwrap_or_else(StateSnapshot::off)) as Rc<dyn punchy_api::State>
    })
}

/// The current snapshot value (the same data [`state`] exposes,
/// for this package's own readers).
pub fn snapshot() -> StateSnapshot {
    with_inner(|inner| inner.state.clone().unwrap_or_else(StateSnapshot::off))
}

/// Java's `off()`: no engine — the state reads OFF and the start
/// queues and previous playbacks clear.
pub fn off() {
    with_inner(|inner| {
        inner.state = Some(StateSnapshot::off());
        for prev in inner.prev.iter_mut() {
            prev.playing = false;
            prev.playback = 0;
            prev.reason = None;
        }
        inner.starts[0].clear();
        inner.starts[1].clear();
    });
}

/// Java's `reset()`: `off` plus every ticket/marker table
/// cleared.
pub fn reset() {
    off();
    with_inner(|inner| {
        inner.ticket_clips.clear();
        inner.reason_by_playback.clear();
        inner.owners.clear();
        inner.ticket_by_playback.clear();
        inner.playback_by_ticket.clear();
        inner.expected.clear();
        inner.marker_cache.clear();
    });
}

/// Java's `tickEnd`: diff both layers against the previous tick,
/// build the new state snapshot, deliver the events to the clip
/// listeners, and report the crossed markers to the moments
/// module.
pub fn tick_end(bridge: &Rc<dyn EngineBridge>, sample: &Sample) {
    let tick = engine::tick();
    let mut events: Vec<Event> = Vec::new();
    let mut markers: Vec<Marker> = Vec::new();
    let mut clips: [Option<punchy_api::Clip>; 2] = [None, None];
    with_inner(|inner| {
        for layer in 0..2 {
            let now = if layer == 0 {
                &sample.action
            } else {
                &sample.overlay
            };
            let starts = std::mem::take(&mut inner.starts[layer]);
            let started = diff(layer, now, &starts, &mut events, inner);
            if now.playing {
                let (reason, ticket) = match &started {
                    Some(started) if started.playback == now.playback => {
                        (started.reason.clone(), started.ticket)
                    }
                    _ if inner.prev[layer].playback == now.playback => (
                        inner.prev[layer]
                            .reason
                            .clone()
                            .unwrap_or_else(|| "unknown".to_string()),
                        inner.prev[layer].ticket,
                    ),
                    _ => ("unknown".to_string(), 0),
                };
                clips[layer] = Some(clip_view(bridge, layer, now, reason, ticket));
                find_markers(bridge, inner, layer, now, &mut markers);
            }
            let prev = &mut inner.prev[layer];
            let same_playback = prev.playing && now.playing && prev.playback == now.playback;
            if !same_playback {
                prev.hold_fired = false;
            }
            prev.playing = now.playing;
            prev.playback = now.playback;
            prev.clip = now.clip.clone();
            prev.time = now.time;
            prev.length = now.length;
            prev.arms = now.arms;
            prev.looping = now.looping;
            if now.playing {
                if let Some(clip) = &clips[layer] {
                    prev.reason = Some(clip.reason.clone());
                    prev.ticket = clip.ticket;
                }
            } else {
                prev.reason = None;
                prev.ticket = 0;
            }
        }
        let expected = std::mem::take(&mut inner.expected);
        for (ticket, id, clip) in expected {
            events.push(make_event(
                "stop",
                clip,
                "action",
                0,
                0,
                ticket,
                0.0,
                0.0,
                Some(format!("api:{id}")),
                None,
            ));
        }
        inner.state = Some(StateSnapshot {
            tick,
            active: true,
            first_person: sample.first_person,
            left_handed: sample.left_handed,
            action: clips[0].clone(),
            overlay: clips[1].clone(),
            main_phase: sample.equip_phase[0].clone(),
            off_phase: sample.equip_phase[1].clone(),
            main_kind: sample.kind[0].clone(),
            off_kind: sample.kind[1].clone(),
        });
    });
    for event in &events {
        deliver(event);
    }
    for marker in &markers {
        moments::marker(
            &marker.name,
            marker_hand(marker.arms, sample.left_handed),
            marker.time,
            marker.clip.as_deref(),
        );
    }
}

/// Build the public clip view of a playing layer (Java's
/// `ClipImpl`), including its active-token map: Java answers
/// `token` / `tokenTime` live through the bridge; the port's
/// `punchy_api::Clip` carries the answers, computed here from the
/// clip's own effect activity at the current time (the bridge's
/// Minecraft implementation answers the same way).
fn clip_view(
    _bridge: &Rc<dyn EngineBridge>,
    layer: usize,
    now: &Layer,
    reason: String,
    ticket: i64,
) -> punchy_api::Clip {
    let mut tokens: BTreeMap<String, f32> = BTreeMap::new();
    if let Some(clip) = now.clip_ref.as_deref() {
        for token in clip.active_effects(now.time) {
            let at = clip.last_effect_time(&token, now.time);
            tokens.insert(token, if at.is_nan() { 0.0 } else { at });
        }
    }
    punchy_api::Clip {
        name: now.clip.clone().unwrap_or_default(),
        layer: LAYERS[layer].to_string(),
        time: now.time,
        length: now.length,
        looping: now.looping,
        holding: now.holding,
        arms: now.arms,
        playback: now.playback,
        ticket,
        reason,
        tokens,
    }
}

/// Java's `diff`: the start/stop/loop/hold events of one layer.
fn diff(
    layer: usize,
    now: &Layer,
    starts: &[Started],
    out: &mut Vec<Event>,
    inner: &mut Inner,
) -> Option<Started> {
    let prev = inner.prev[layer].clone();
    let layer_name = LAYERS[layer];
    let mut playing = prev.playing;
    let mut playback = prev.playback;
    let mut clip = prev.clip.clone();
    let mut arms = prev.arms;
    let mut reason = prev.reason.clone();
    let mut ticket = prev.ticket;
    let mut time = prev.time;
    let mut length = prev.length;
    let mut last_started: Option<Started> = None;
    for started in starts {
        if playing && playback != started.playback {
            out.push(make_event(
                "stop",
                clip.clone(),
                layer_name,
                arms,
                playback,
                ticket,
                time,
                length,
                reason.clone(),
                started.clip.clone(),
            ));
        }
        out.push(make_event(
            "start",
            started.clip.clone(),
            layer_name,
            started.arms,
            started.playback,
            started.ticket,
            0.0,
            if now.playing && now.playback == started.playback {
                now.length
            } else {
                0.0
            },
            Some(started.reason.clone()),
            None,
        ));
        playing = true;
        playback = started.playback;
        clip = started.clip.clone();
        arms = started.arms;
        reason = Some(started.reason.clone());
        ticket = started.ticket;
        time = 0.0;
        length = 0.0;
        last_started = Some(started.clone());
    }
    if now.playing {
        if playing && playback != now.playback {
            out.push(make_event(
                "stop",
                clip.clone(),
                layer_name,
                arms,
                playback,
                ticket,
                time,
                length,
                reason.clone(),
                now.clip.clone(),
            ));
            playing = false;
        }
        if !playing {
            out.push(make_event(
                "start",
                now.clip.clone(),
                layer_name,
                now.arms,
                now.playback,
                0,
                now.time,
                now.length,
                None,
                None,
            ));
        } else if starts.is_empty() {
            if now.looping && now.time < prev.time - 1.0e-4 {
                out.push(make_event(
                    "loop",
                    now.clip.clone(),
                    layer_name,
                    now.arms,
                    now.playback,
                    ticket,
                    now.time,
                    now.length,
                    reason.clone(),
                    None,
                ));
            }
            if now.holding
                && now.time >= now.length - 1.0e-4
                && !prev.hold_fired
                && prev.time < now.length - 1.0e-4
            {
                out.push(make_event(
                    "hold",
                    now.clip.clone(),
                    layer_name,
                    now.arms,
                    now.playback,
                    ticket,
                    now.time,
                    now.length,
                    reason.clone(),
                    None,
                ));
                inner.prev[layer].hold_fired = true;
            }
        }
    } else if playing {
        out.push(make_event(
            if now.finished_naturally {
                "finish"
            } else {
                "stop"
            },
            clip.clone(),
            layer_name,
            arms,
            playback,
            ticket,
            time,
            length,
            reason.clone(),
            None,
        ));
    }
    last_started
}

/// Java's `findMarkers`: the timeline markers crossed since the
/// previous tick (wrapping on a loop). The bridge's marker list
/// is cached per clip object, as Java caches it in a weak map.
fn find_markers(
    bridge: &Rc<dyn EngineBridge>,
    inner: &mut Inner,
    layer: usize,
    now: &Layer,
    out: &mut Vec<Marker>,
) {
    let Some(clip_rc) = &now.clip_ref else {
        return;
    };
    let clip: &AnimationClip = clip_rc;
    let key = Rc::as_ptr(clip_rc) as usize;
    let markers = inner
        .marker_cache
        .entry(key)
        .or_insert_with(|| {
            bridge
                .markers(Some(clip))
                .into_iter()
                .map(|(at, names)| (crate::client::animation::data::math::TimeKey(at), names))
                .collect::<BTreeMap<crate::client::animation::data::math::TimeKey, BTreeSet<String>>>()
        })
        .clone();
    if markers.is_empty() {
        return;
    }
    let prev = &inner.prev[layer];
    let same_playback = prev.playing && prev.playback == now.playback;
    let (from, wrapped) = if !same_playback {
        (
            if now.entry_time > 0.0 {
                now.entry_time
            } else {
                -1.0
            },
            false,
        )
    } else if now.time < prev.time - 1.0e-4 {
        (prev.time, true)
    } else if now.time <= prev.time {
        return;
    } else {
        (prev.time, false)
    };
    for (at, names) in &markers {
        let at = at.0;
        let crossed = if wrapped {
            at > from || at <= now.time
        } else {
            at > from && at <= now.time
        };
        if crossed {
            for name in names {
                out.push(Marker {
                    name: name.clone(),
                    time: at as f64,
                    clip: now.clip.clone(),
                    arms: now.arms,
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn make_event(
    phase: &str,
    clip: Option<String>,
    layer: &str,
    arms: i32,
    playback: i64,
    ticket: i64,
    time: f32,
    length: f32,
    reason: Option<String>,
    next: Option<String>,
) -> Event {
    Event {
        phase: phase.to_string(),
        clip,
        layer: layer.to_string(),
        arms,
        playback,
        ticket,
        time,
        length,
        reason: reason.unwrap_or_else(|| "unknown".to_string()),
        next,
    }
}

/// Java's `deliver`: the ticket cleanup of a `stop` / `finish`,
/// then every counting clip listener, in order.
fn deliver(event: &Event) {
    if event.ticket != 0 && (event.phase == "stop" || event.phase == "finish") {
        with_inner(|inner| {
            inner.ticket_clips.remove(&event.ticket);
            inner.owners.remove(&event.ticket);
            if let Some(playback) = inner.playback_by_ticket.remove(&event.ticket) {
                inner.ticket_by_playback.remove(&playback);
            }
        });
    }
    if kinds::CLIP_LISTENERS.is_empty() {
        return;
    }
    let built_in = api_registry::built_in_mod_support();
    let api_event = event.to_api();
    for reg in kinds::CLIP_LISTENERS.list() {
        if reg.counts(built_in) {
            kind::call(&kinds::CLIP_LISTENERS, &reg, |listener| {
                listener(api_event.clone());
            });
        }
    }
}
