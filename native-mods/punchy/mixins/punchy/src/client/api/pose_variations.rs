//! Port of `punchy.client.api.PoseVariations`: per-item pose
//! adjustments from compat data — for an item kind (or one
//! specific item id, or the empty hand), a prioritised list of
//! gated variations, each carrying per-arm transform deltas for
//! the item and/or the arm (`scale, offX/Y/Z, rotX/Y/Z,
//! pivotX/Y/Z`). The first variation whose gates all hold wins;
//! its deltas are eased into the live pose with an exponential
//! blend, and ease back out when no variation holds.
//!
//! Divergences: Java resolved the entry through `GameFacts`
//! (empty check + item id of a live stack); the port takes the
//! held stack as an `ItemSnapshot` — empty means the
//! `emptyHand` entry, otherwise the entry keyed by the stack's
//! id, falling back to the entry keyed by the upper-cased kind.
//! Java's installed map was a `volatile` immutable map swapped
//! whole; the port's is thread-local (game thread only), with
//! each entry's easing state behind a `RefCell` as Java's entry
//! state was mutable.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use serde_json::{Map, Value};

use super::gates::Gates;
use super::selector::Selector;
use crate::client::state::snapshot::ItemSnapshot;

/// The transform keys, in pose-array order (Java's `KEYS`).
pub const KEYS: [&str; 10] = [
    "scale", "offX", "offY", "offZ", "rotX", "rotY", "rotZ", "pivotX", "pivotY", "pivotZ",
];

/// The key of the empty-hand entry (Java's `EMPTY_HAND`).
pub const EMPTY_HAND: &str = "emptyHand";

thread_local! {
    static ENTRIES: RefCell<HashMap<String, Rc<RefCell<Entry>>>> =
        RefCell::new(HashMap::new());
}

/// Java's `PoseVariations.any`: any variation is installed.
pub fn any() -> bool {
    ENTRIES.with(|entries| !entries.borrow().is_empty())
}

/// Java's `PoseVariations.install`: rebuild the whole table
/// from compat file texts (each may carry `item` (by kind),
/// `itemSpecific` (by item id) and `emptyHand` maps of
/// `{ poses: [...] }`). Unreadable texts are skipped at debug
/// level, as in Java.
pub fn install(compat_texts: &[String]) {
    let mut map: HashMap<String, Rc<RefCell<Entry>>> = HashMap::new();
    for text in compat_texts {
        let parsed: Result<Value, _> = serde_json::from_str(text);
        let Ok(value) = parsed else {
            log::debug!("Punchy: a compat file could not be read for poses");
            continue;
        };
        let Some(obj) = value.as_object() else {
            continue;
        };
        read_map(obj.get("item"), true, &mut map);
        read_map(obj.get("itemSpecific"), false, &mut map);
        if let Some(empty) = obj.get("emptyHand").and_then(Value::as_object) {
            read_entry(EMPTY_HAND, empty, &mut map);
        }
    }
    ENTRIES.with(|entries| *entries.borrow_mut() = map);
}

fn read_map(element: Option<&Value>, group: bool, into: &mut HashMap<String, Rc<RefCell<Entry>>>) {
    let Some(obj) = element.and_then(Value::as_object) else {
        return;
    };
    for (key, value) in obj {
        if let Some(entry_obj) = value.as_object() {
            let key = if group {
                key.to_uppercase()
            } else {
                key.to_lowercase()
            };
            read_entry(&key, entry_obj, into);
        }
    }
}

fn read_entry(
    key: &str,
    entry: &Map<String, Value>,
    into: &mut HashMap<String, Rc<RefCell<Entry>>>,
) {
    let Some(poses) = entry.get("poses").and_then(Value::as_array) else {
        return;
    };
    let mut list: Vec<Variation> = poses
        .iter()
        .filter_map(Value::as_object)
        .filter_map(|obj| Variation::of(obj, key))
        .collect();
    if list.is_empty() {
        return;
    }
    list.sort_by(|a, b| b.priority.cmp(&a.priority));
    into.insert(key.to_string(), Rc::new(RefCell::new(Entry::new(list))));
}

/// Java's `PoseVariations.apply`: ease the matching entry's
/// deltas into `pose` (a 10-slot transform array in [`KEYS`]
/// order). Returns true when the pose was moved (or is still
/// easing back). `arm` selects the arm transforms over the item
/// transforms.
pub fn apply(
    stack: &ItemSnapshot,
    kind: Option<&str>,
    left_arm: bool,
    arm: bool,
    pose: &mut [f32],
) -> bool {
    let entry = ENTRIES.with(|entries| {
        let entries = entries.borrow();
        if entries.is_empty() {
            return None;
        }
        entry_for(&entries, stack, kind).cloned()
    });
    match entry {
        Some(entry) => entry.borrow_mut().apply(left_arm, arm, pose),
        None => false,
    }
}

fn entry_for<'a>(
    all: &'a HashMap<String, Rc<RefCell<Entry>>>,
    stack: &ItemSnapshot,
    kind: Option<&str>,
) -> Option<&'a Rc<RefCell<Entry>>> {
    if stack.is_empty() {
        return all.get(EMPTY_HAND);
    }
    if let Some(entry) = all.get(&stack.id) {
        return Some(entry);
    }
    kind.and_then(|kind| all.get(&kind.to_uppercase()))
}

/// Java's `PoseVariations.Entry`: one key's variations plus the
/// live easing state per (arm, item/arm) slot.
struct Entry {
    list: Vec<Variation>,
    current: [[f32; KEYS.len()]; 4],
    moved: [bool; 4],
    at: [Option<Instant>; 4],
    blend: [f32; 4],
}

impl Entry {
    fn new(list: Vec<Variation>) -> Self {
        Self {
            list,
            current: [[0.0; KEYS.len()]; 4],
            moved: [false; 4],
            at: [None; 4],
            blend: [0.0; 4],
        }
    }

    fn apply(&mut self, left_arm: bool, arm: bool, pose: &mut [f32]) -> bool {
        let i = (if left_arm { 0 } else { 1 }) + (if arm { 2 } else { 0 });
        let now = Instant::now();
        let dt = match self.at[i] {
            None => 0.0,
            Some(at) => (now.duration_since(at).as_secs_f32()).min(1.0),
        };
        self.at[i] = Some(now);
        let variation = self.list.iter().find(|v| v.holds());
        if variation.is_none() && !self.moved[i] {
            return false;
        }
        if let Some(variation) = variation {
            self.blend[i] = variation.blend;
        }
        let blend = self.blend[i];
        let factor = if blend <= 0.0 {
            1.0
        } else {
            1.0 - (-3.0 * dt / blend).exp()
        };
        let targets: Option<[f32; KEYS.len()]> = variation.and_then(|v| {
            let sides = if arm { &v.arm } else { &v.item };
            sides.as_ref().and_then(|s| s[if left_arm { 0 } else { 1 }])
        });
        let replace = variation.is_some_and(|v| v.replace);
        let mut flag = false;
        for k in 0..pose.len().min(KEYS.len()) {
            let mut goal = 0.0f32;
            if let Some(target) = targets {
                if !target[k].is_nan() {
                    goal = if replace {
                        if k == 0 {
                            if pose[0] == 0.0 {
                                0.0
                            } else {
                                target[0] / pose[0] - 1.0
                            }
                        } else {
                            target[k] - pose[k]
                        }
                    } else if k == 0 {
                        target[0] - 1.0
                    } else {
                        target[k]
                    };
                }
            }
            let mut eased = self.current[i][k] + (goal - self.current[i][k]) * factor;
            if variation.is_none() && eased.abs() < 1.0e-4 {
                eased = 0.0;
            }
            self.current[i][k] = eased;
            flag |= eased != 0.0;
            if k == 0 {
                pose[0] *= 1.0 + eased;
            } else {
                pose[k] += eased;
            }
        }
        self.moved[i] = flag || variation.is_some();
        self.moved[i]
    }
}

/// Java's `PoseVariations.Variation`.
struct Variation {
    gates: Vec<Gates>,
    replace: bool,
    blend: f32,
    priority: i32,
    /// Per-arm transform rows ([left, right]), `None` side = the
    /// whole set is absent for that arm.
    item: Option<[Option<[f32; KEYS.len()]>; 2]>,
    arm: Option<[Option<[f32; KEYS.len()]>; 2]>,
}

impl Variation {
    /// Java's `Variation.of`: build from one pose object
    /// (`states` names become `when` gates, plus the object's
    /// own gates; `transforms` / `armTransforms` per arm;
    /// `mode: replace`, `blend`, `priority`).
    fn of(obj: &Map<String, Value>, source: &str) -> Option<Variation> {
        let mut gates = Vec::new();
        for state in Selector::strings(obj.get("states")) {
            let mut gate_obj = Map::new();
            gate_obj.insert("when".to_string(), Value::String(state));
            gates.push(Gates::of(&gate_obj, &format!("poses of {source}")));
        }
        let own = Gates::of(obj, &format!("poses of {source}"));
        if !own.is_none() {
            gates.push(own);
        }
        let item = sides(obj.get("transforms"));
        let arm = sides(obj.get("armTransforms"));
        if item.is_none() && arm.is_none() {
            log::warn!(
                "Punchy: a pose of {source} has no transforms or armTransforms, so it was skipped"
            );
            return None;
        }
        let replace = obj
            .get("mode")
            .and_then(Value::as_str)
            .is_some_and(|mode| mode.eq_ignore_ascii_case("replace"));
        let blend = obj
            .get("blend")
            .and_then(Value::as_f64)
            .map(|v| (v as f32).max(0.0))
            .unwrap_or(0.2);
        let priority = obj.get("priority").and_then(Value::as_i64).unwrap_or(0) as i32;
        Some(Variation {
            gates,
            replace,
            blend,
            priority,
            item,
            arm,
        })
    }

    fn holds(&self) -> bool {
        self.gates.iter().all(|gates| gates.holds())
    }
}

/// Java's `Variation.sides`: the `left` / `right` rows of a
/// transforms object.
fn sides(element: Option<&Value>) -> Option<[Option<[f32; KEYS.len()]>; 2]> {
    let obj = element.and_then(Value::as_object)?;
    let left = values(obj.get("left"));
    let right = values(obj.get("right"));
    if left.is_none() && right.is_none() {
        None
    } else {
        Some([left, right])
    }
}

/// Java's `Variation.values`: one arm's row — each key's number,
/// or NaN when absent.
fn values(element: Option<&Value>) -> Option<[f32; KEYS.len()]> {
    let obj = element.and_then(Value::as_object)?;
    let mut row = [f32::NAN; KEYS.len()];
    for (i, key) in KEYS.iter().enumerate() {
        if let Some(n) = obj.get(*key).and_then(Value::as_f64) {
            row[i] = n as f32;
        }
    }
    Some(row)
}
