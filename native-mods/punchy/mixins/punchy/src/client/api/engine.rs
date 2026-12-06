//! Port of `punchy.client.api.Engine`: the API's engine-facing
//! coordinator. It owns the bridge singleton, the queue of API
//! calls made between ticks (applied at tick start, dropped when
//! over a second old, capped at 256), the driven-clip bookkeeping,
//! and the tick start/end fan-out — every step individually
//! guarded so one failing step is logged once (in
//! [`failed_steps`]) and never stops the others.
//!
//! Divergences from Java:
//! - Java loads `McEngineBridge` reflectively in `bridge()`; the
//!   port constructs [`McEngineBridge`](super::mc_engine_bridge)
//!   directly (and tests/glue can replace it through
//!   [`set_bridge`], Java's package-private `setBridge`).
//! - Java's state is static and thread-safe (atomics, concurrent
//!   queues); the port is game-thread only and keeps it in
//!   thread-locals.
//! - Java's `GameFacts.localPlayer()` checks become
//!   [`api_registry::local_player_present`].
//! - Step failures are caught with `catch_unwind` instead of
//!   `catch (RuntimeException | LinkageError | StackOverflowError)`.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use crate::api::punchy_api::ClipRequest;

use super::api_registry;
use super::arm_poses;
use super::budget;
use super::camera_kicks;
use super::clip_events;
use super::compat_data;
use super::diagnostics;
use super::engine_bridge::{EngineBridge, Sample};
use super::ids;
use super::kind::{self, Kind};
use super::kinds::{self, Runnable};
use super::mc_engine_bridge::McEngineBridge;
use super::moments;
use super::movement_scales;
use super::variables;

/// Java's `STALE_NANOS`: queued calls older than a second are
/// dropped unapplied.
const STALE_NANOS: i64 = 1_000_000_000;
/// Java's `CONTROL_LIMIT`.
const CONTROL_LIMIT: usize = 256;

// Control kinds (Java's `Engine.Control` constants).
const PLAY: i32 = 0;
const STOP: i32 = 1;
const ATTACK: i32 = 2;
const USE: i32 = 3;
const INSPECT: i32 = 4;
const TRIGGER: i32 = 5;
const EQUIP: i32 = 6;
const REACT: i32 = 7;
const RIG: i32 = 8;
const CLEAR_RIG: i32 = 9;
const THIRD: i32 = 10;
const STOP_OWNER: i32 = 11;

struct Control {
    kind: i32,
    at: i64,
    id: Option<String>,
    ticket: i64,
    request: Option<ClipRequest>,
    flag: bool,
    flag2: bool,
    text: Option<String>,
}

impl Control {
    fn new(kind: i32) -> Self {
        Self {
            kind,
            at: budget::nanos(),
            id: None,
            ticket: 0,
            request: None,
            flag: false,
            flag2: false,
            text: None,
        }
    }
}

struct Driven {
    ticket: i64,
    clip: String,
}

thread_local! {
    static BRIDGE: RefCell<Option<Rc<dyn EngineBridge>>> = const { RefCell::new(None) };
    static BRIDGE_LOADED: Cell<bool> = const { Cell::new(false) };
    static TICK: Cell<i64> = const { Cell::new(0) };
    static CONTROLS: RefCell<VecDeque<Control>> = RefCell::new(VecDeque::new());
    static TICKETS: Cell<i64> = const { Cell::new(0) };
    static DRIVEN: RefCell<HashMap<String, Driven>> = RefCell::new(HashMap::new());
    static NOTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static CATALOG: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
    static SETTINGS_BUSY: Cell<bool> = const { Cell::new(false) };
    static FAILED: RefCell<BTreeMap<String, String>> = RefCell::new(BTreeMap::new());
}

/// Java's `Engine.bridge`: the bridge singleton, built on first
/// use.
pub fn bridge() -> Option<Rc<dyn EngineBridge>> {
    if !BRIDGE_LOADED.with(|loaded| loaded.get()) {
        BRIDGE.with(|bridge| {
            *bridge.borrow_mut() = Some(Rc::new(McEngineBridge::new()));
        });
        BRIDGE_LOADED.with(|loaded| loaded.set(true));
    }
    BRIDGE.with(|bridge| bridge.borrow().clone())
}

/// Java's `Engine.setBridge`.
pub fn set_bridge(replacement: Option<Rc<dyn EngineBridge>>) {
    BRIDGE.with(|bridge| *bridge.borrow_mut() = replacement);
    BRIDGE_LOADED.with(|loaded| loaded.set(true));
}

/// Java's `Engine.tick`.
pub fn tick() -> i64 {
    TICK.with(|tick| tick.get())
}

/// Java's `Engine.running`: Punchy is on and a local player
/// exists.
pub fn running() -> bool {
    api_registry::punchy_on() && api_registry::local_player_present()
}

/// Java's `dataWantsMoments`.
pub fn data_wants_moments() -> bool {
    bridge().is_some_and(|bridge| bridge.any_bindings() || bridge.wants_moments())
}

fn queue(control: Control) {
    let lost = CONTROLS.with(|controls| {
        let mut controls = controls.borrow_mut();
        let lost = if controls.len() >= CONTROL_LIMIT {
            controls.pop_front()
        } else {
            None
        };
        controls.push_back(control);
        lost
    });
    if let Some(lost) = lost {
        lost_control(&lost);
    }
}

fn lost_control(control: &Control) {
    if control.kind == PLAY {
        if let (Some(request), Some(id)) = (&control.request, &control.id) {
            clip_events::expect(control.ticket, id, request.clip_name());
        }
    }
}

/// Java's `Engine.playClip`: queue a clip play for the next tick;
/// returns the ticket, or 0 when the id is refused, Punchy is not
/// running, or the clip is unknown.
pub fn play_clip(id: &str, request: ClipRequest) -> i64 {
    if !api_registry::accepted(id) || !running() {
        return 0;
    }
    if !clip_known(request.clip_name()) {
        note(
            &format!("clip:{}", request.clip_name()),
            &format!("playClip: there is no clip named {}", request.clip_name()),
        );
        return 0;
    }
    let ticket = TICKETS.with(|tickets| {
        tickets.set(tickets.get() + 1);
        tickets.get()
    });
    let mut control = Control::new(PLAY);
    control.id = Some(id.to_string());
    control.ticket = ticket;
    control.request = Some(request);
    queue(control);
    ticket
}

/// Java's `Engine.stopClip`.
pub fn stop_clip(_id: &str, ticket: i64) {
    let mut control = Control::new(STOP);
    control.id = Some(_id.to_string());
    control.ticket = ticket;
    queue(control);
}

/// Java's `Engine.attack`.
pub fn attack(main_hand: bool, critical: bool) {
    let mut control = Control::new(ATTACK);
    control.flag = main_hand;
    control.flag2 = critical;
    queue(control);
}

/// Java's `Engine.use`.
pub fn use_item(main_hand: bool) {
    let mut control = Control::new(USE);
    control.flag = main_hand;
    queue(control);
}

/// Java's `Engine.inspect`.
pub fn inspect() {
    queue(Control::new(INSPECT));
}

/// Java's `Engine.trigger`.
pub fn trigger(trigger_id: &str, main_hand: bool) {
    let mut control = Control::new(TRIGGER);
    control.text = Some(trigger_id.to_string());
    control.flag = main_hand;
    queue(control);
}

/// Java's `Engine.equipCycle`.
pub fn equip_cycle(main_hand: bool, immediate: bool) {
    let mut control = Control::new(EQUIP);
    control.flag = main_hand;
    control.flag2 = immediate;
    queue(control);
}

/// Java's `Engine.react`.
pub fn react(left_arm: bool, kind: &str) {
    let mut control = Control::new(REACT);
    control.flag = left_arm;
    control.text = Some(kind.to_string());
    queue(control);
}

/// Java's `Engine.itemRig`.
pub fn item_rig(main_hand: bool, type_: &str, persistent: bool) {
    let mut control = Control::new(RIG);
    control.flag = main_hand;
    control.flag2 = persistent;
    control.text = Some(type_.to_string());
    queue(control);
}

/// Java's `Engine.clearItemRig`.
pub fn clear_item_rig(main_hand: bool, type_: &str) {
    let mut control = Control::new(CLEAR_RIG);
    control.flag = main_hand;
    control.text = Some(type_.to_string());
    queue(control);
}

/// Java's `Engine.playThirdPersonClip`.
pub fn play_third_person_clip(clip: &str) {
    let mut control = Control::new(THIRD);
    control.text = Some(clip.to_string());
    queue(control);
}

/// Java's `Engine.removed`: queue a stop for everything the id
/// owns, and forget its driven clips.
pub fn removed(id: &str) {
    let mut control = Control::new(STOP_OWNER);
    control.id = Some(id.to_string());
    queue(control);
    DRIVEN.with(|driven| {
        driven.borrow_mut().retain(|key, _| !ids::child_of(key, id));
    });
}

fn clip_known(clip: &str) -> bool {
    let catalog = CATALOG.with(|catalog| catalog.borrow().clone());
    match catalog {
        Some(catalog) => catalog.contains(clip),
        None => bridge().is_none_or(|bridge| bridge.clip_exists(clip)),
    }
}

/// Java's `catalogLoaded`: snapshot the bridge's clip catalog.
pub fn catalog_loaded() {
    if let Some(bridge) = bridge() {
        let names = catch_unwind(AssertUnwindSafe(|| bridge.clip_names()));
        CATALOG.with(|catalog| {
            *catalog.borrow_mut() = match names {
                Ok(names) => Some(names.into_iter().collect()),
                Err(_) => None,
            };
        });
    }
}

/// Java's `Engine.afterMachines` (the public entry the game calls
/// after the state machines ran).
pub fn after_machines() {
    let bridge = BRIDGE.with(|bridge| bridge.borrow().clone());
    if let Some(bridge) = bridge {
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| bridge.after_machines())) {
            failed("after machines", &kind::panic_line(&*payload));
        }
    }
}

/// Run one guarded step (Java's per-step try/catch in
/// `tickStart`/`tickEnd`).
fn step(name: &str, f: impl FnOnce()) {
    if let Err(payload) = catch_unwind(AssertUnwindSafe(f)) {
        failed(name, &kind::panic_line(&*payload));
    }
}

/// Java's `Engine.tickStart`.
pub fn tick_start() {
    TICK.with(|tick| tick.set(tick.get() + 1));
    let Some(bridge) = bridge() else {
        return;
    };
    step("values", variables::tick_start);
    step("compat data", compat_data::tick);
    step("queued calls", || apply_controls(&bridge));
    step("moments", moments::tick_start);
    step("clip drivers", || drive(&bridge));
    step("movement scales", || {
        movement_scales::tick(&mut |factors| bridge.movement_scales(&factors))
    });
    step("tick start listeners", || run_tick(&kinds::TICK_START));
    step("mix packs reload", || bridge.drain_mix_reload());
}

/// Java's `Engine.tickEnd`.
pub fn tick_end() {
    let Some(bridge) = bridge() else {
        return;
    };
    step("clip events", || {
        let mut sample = Sample::new();
        bridge.sample(&mut sample);
        clip_events::tick_end(&bridge, &sample);
    });
    step("tick end listeners", || run_tick(&kinds::TICK_END));
}

/// Java's `Engine.failed`: record a step's first failure and log
/// it once.
pub fn failed(step_name: &str, cause: &str) {
    let first = FAILED.with(|failed| {
        let mut failed = failed.borrow_mut();
        if failed.contains_key(step_name) {
            false
        } else {
            failed.insert(step_name.to_string(), diagnostics::first_line(cause));
            true
        }
    });
    if first {
        log::warn!("Punchy API: the {step_name} step failed; this step is logged once: {cause}");
    }
}

/// Java's `Engine.failedSteps`, in step order.
pub fn failed_steps() -> BTreeMap<String, String> {
    FAILED.with(|failed| failed.borrow().clone())
}

/// Java's `forgetFailedSteps`.
pub fn forget_failed_steps() {
    FAILED.with(|failed| failed.borrow_mut().clear());
}

/// Java's `runTick`: run a kind of no-argument listeners.
fn run_tick(kind: &Kind<Runnable>) {
    if kind.is_empty() {
        return;
    }
    let flag = api_registry::built_in_mod_support();
    for reg in kind.list() {
        if reg.counts(flag) {
            kind::call(kind, &reg, |run| run());
        }
    }
}

fn apply_controls(bridge: &Rc<dyn EngineBridge>) {
    let now = budget::nanos();
    loop {
        let control = CONTROLS.with(|controls| controls.borrow_mut().pop_front());
        let Some(control) = control else { break };
        if now - control.at > STALE_NANOS {
            lost_control(&control);
        } else {
            step("queued calls", || apply(bridge, &control));
        }
    }
}

fn apply(bridge: &Rc<dyn EngineBridge>, control: &Control) {
    match control.kind {
        PLAY => {
            let (Some(request), Some(id)) = (&control.request, &control.id) else {
                return;
            };
            clip_events::expect(control.ticket, id, request.clip_name());
            if api_registry::counts(id)
                && !bridge.play_clip(request, control.ticket, &format!("api:{id}"))
            {
                clip_events::refused(control.ticket);
            }
        }
        STOP => bridge.stop_clip(control.ticket),
        ATTACK => {
            moments::source_override(Some("mod".to_string()));
            bridge.attack(control.flag, control.flag2);
            moments::source_override(None);
        }
        USE => {
            moments::source_override(Some("mod".to_string()));
            bridge.use_item(control.flag);
            moments::source_override(None);
        }
        INSPECT => {
            moments::source_override(Some("mod".to_string()));
            bridge.inspect();
            moments::source_override(None);
        }
        TRIGGER => {
            moments::source_override(Some("mod".to_string()));
            bridge.trigger(control.text.as_deref().unwrap_or(""), control.flag);
            moments::source_override(None);
        }
        EQUIP => bridge.equip_cycle(control.flag, control.flag2),
        REACT => bridge.react(control.flag, control.text.as_deref().unwrap_or("")),
        RIG => bridge.item_rig(
            control.flag,
            control.text.as_deref().unwrap_or(""),
            control.flag2,
        ),
        CLEAR_RIG => bridge.clear_item_rig(control.flag, control.text.as_deref().unwrap_or("")),
        THIRD => bridge.play_third_person_clip(control.text.as_deref().unwrap_or("")),
        STOP_OWNER => {
            if let Some(id) = &control.id {
                for ticket in clip_events::tickets_of(id) {
                    bridge.stop_clip(ticket);
                }
            }
        }
        _ => {}
    }
}

/// Java's `drive`: ask every clip driver for its request and keep
/// the driven clips playing; stop driven clips whose driver went
/// away or stopped answering.
fn drive(bridge: &Rc<dyn EngineBridge>) {
    if kinds::DRIVERS.is_empty() && DRIVEN.with(|driven| driven.borrow().is_empty()) {
        return;
    }
    let player = api_registry::local_player_present();
    let flag = api_registry::built_in_mod_support();
    let mut seen: HashSet<String> = HashSet::new();
    for reg in kinds::DRIVERS.list() {
        if !reg.counts(flag) || !player {
            continue;
        }
        seen.insert(reg.id.clone());
        let snapshot = snapshot_for_drivers();
        let request = kind::call(&kinds::DRIVERS, &reg, |driver| driver(&snapshot));
        let Some(request) = request else { continue };
        let driven = DRIVEN.with(|driven| {
            driven
                .borrow()
                .get(&reg.id)
                .map(|driven| (driven.ticket, driven.clip.clone()))
        });
        match request {
            None => {
                if let Some((ticket, _)) = driven {
                    bridge.stop_clip(ticket);
                    DRIVEN.with(|driven| {
                        driven.borrow_mut().remove(&reg.id);
                    });
                }
            }
            Some(request) => {
                if !clip_known(request.clip_name()) {
                    note(
                        &format!("clip:{}", request.clip_name()),
                        &format!("driveClip: there is no clip named {}", request.clip_name()),
                    );
                } else {
                    let ticket = match driven {
                        Some((ticket, clip)) if clip == request.clip_name() => ticket,
                        other => {
                            if let Some((old, _)) = other {
                                bridge.stop_clip(old);
                            }
                            let ticket = TICKETS.with(|tickets| {
                                tickets.set(tickets.get() + 1);
                                tickets.get()
                            });
                            clip_events::expect(ticket, &reg.id, request.clip_name());
                            DRIVEN.with(|driven| {
                                driven.borrow_mut().insert(
                                    reg.id.clone(),
                                    Driven {
                                        ticket,
                                        clip: request.clip_name().to_string(),
                                    },
                                );
                            });
                            ticket
                        }
                    };
                    bridge.drive_clip(&request, ticket, &format!("api:{}", reg.id));
                }
            }
        }
    }
    let stale: Vec<(String, i64)> = DRIVEN.with(|driven| {
        driven
            .borrow()
            .iter()
            .filter(|(id, _)| !seen.contains(*id))
            .map(|(id, driven)| (id.clone(), driven.ticket))
            .collect()
    });
    for (id, ticket) in stale {
        bridge.stop_clip(ticket);
        DRIVEN.with(|driven| {
            driven.borrow_mut().remove(&id);
        });
    }
}

/// The snapshot clip drivers are asked with. Java hands the driver
/// the live player object; the port's drivers take the snapshot
/// the glue last installed with the bridge — here, the bridge's
/// current snapshot seam through
/// [`McEngineBridge`](super::mc_engine_bridge) is not reachable
/// from the trait, so an empty snapshot stands in until the glue
/// installs a driver-snapshot provider (see
/// [`set_driver_snapshot`]).
fn snapshot_for_drivers() -> crate::client::state::snapshot::PlayerSnapshot {
    DRIVER_SNAPSHOT.with(|snapshot| snapshot.borrow().clone().unwrap_or_default())
}

thread_local! {
    static DRIVER_SNAPSHOT: RefCell<Option<crate::client::state::snapshot::PlayerSnapshot>> =
        const { RefCell::new(None) };
}

/// Install the snapshot clip drivers are asked with each tick
/// (Java hands them the live player).
pub fn set_driver_snapshot(snapshot: Option<crate::client::state::snapshot::PlayerSnapshot>) {
    DRIVER_SNAPSHOT.with(|slot| *slot.borrow_mut() = snapshot);
}

/// The installed driver snapshot, if any (diagnostics reads the
/// held items from it).
pub fn driver_snapshot() -> Option<crate::client::state::snapshot::PlayerSnapshot> {
    DRIVER_SNAPSHOT.with(|slot| slot.borrow().clone())
}

/// Java's `Engine.reloaded`.
pub fn reloaded(phase: &str) {
    if phase == "loaded" {
        if let Some(bridge) = bridge() {
            step("loaded", || bridge.loaded());
        }
        catalog_loaded();
    }
    if phase == "world_reset" {
        moments::reset();
        moments::settle_conditions();
        camera_kicks::clear();
        clip_events::reset();
        variables::world_left();
        arm_poses::clear();
    }
    if !kinds::RELOAD.is_empty() {
        let flag = api_registry::built_in_mod_support();
        for reg in kinds::RELOAD.list() {
            if reg.counts(flag) {
                kind::call(&kinds::RELOAD, &reg, |listener| listener(phase));
            }
        }
    }
}

/// Java's `Engine.settingsChanged` (re-entrancy guarded, as
/// Java's `settingsBusy` does).
pub fn settings_changed() {
    if SETTINGS_BUSY.with(|busy| busy.get()) || kinds::SETTINGS_CHANGED.is_empty() {
        return;
    }
    SETTINGS_BUSY.with(|busy| busy.set(true));
    run_tick(&kinds::SETTINGS_CHANGED);
    SETTINGS_BUSY.with(|busy| busy.set(false));
}

fn note(key: &str, message: &str) {
    let fresh = NOTED.with(|noted| noted.borrow_mut().insert(key.to_string()));
    if fresh {
        log::warn!("Punchy API: {message}");
    }
}

/// Java's `Engine.waiting`: queued calls not yet applied.
pub fn waiting() -> usize {
    CONTROLS.with(|controls| controls.borrow().len())
}

/// Java's `drivenLines`.
pub fn driven_lines() -> Vec<String> {
    DRIVEN.with(|driven| {
        driven
            .borrow()
            .iter()
            .map(|(id, driven)| format!("{id} drives {}", driven.clip))
            .collect()
    })
}
