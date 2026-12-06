//! Port of `punchy.client.api.Queries`: the `q.*` values loaded
//! data (expressions, conditions) can read about the player —
//! health, speeds, hand contents, weather and time — each behind a
//! lazily created slot that is sampled only while something
//! references it (or asked within the last 40 ticks).
//!
//! Divergences: Java samples through `PlayerFacts`, the package's
//! Minecraft-facing facts object, into a reusable `Sample`. The
//! port has no live player object: the glue installs a snapshot
//! provider ([`set_snapshot_provider`]) that fills a [`Sample`]
//! from the port's `PlayerSnapshot` and host data; fields the
//! snapshot does not carry stay at their defaults until the glue
//! supplies them, and the effect-level read is a second hook
//! ([`set_effect_level_provider`]). Java delegates each slot's
//! smoothing to `Values.Slot`; the slot here keeps the same
//! surface (`advance`/`current`/`forget`) with the current value
//! stored directly.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// Java's `Queries.NAMES`: the known query names, in index order.
pub const NAMES: &[&str] = &[
    "animation_speed",
    "is_first_person",
    "health",
    "max_health",
    "health_fraction",
    "food",
    "saturation",
    "air_fraction",
    "armor",
    "frozen",
    "experience_level",
    "experience_progress",
    "ground_speed",
    "vertical_speed",
    "walk_distance",
    "yaw_speed",
    "head_x_rotation",
    "fall_distance",
    "is_on_ground",
    "is_sneaking",
    "is_sprinting",
    "is_swimming",
    "is_in_water",
    "is_in_water_or_rain",
    "is_on_fire",
    "is_riding",
    "is_gliding",
    "is_using_item",
    "use_progress",
    "use_time",
    "attack_cooldown",
    "attack_speed",
    "main_hand_durability",
    "off_hand_durability",
    "main_hand_count",
    "off_hand_count",
    "selected_slot",
    "light_level",
    "rain_level",
    "thunder_level",
    "time_of_day",
    "moon_phase",
];

/// One sampled player state (Java's `PlayerFacts.Sample`, field
/// names snake-cased).
#[derive(Clone, Debug, Default)]
pub struct Sample {
    pub animation_speed: f64,
    pub first_person: bool,
    pub health: f64,
    pub max_health: f64,
    pub food: f64,
    pub saturation: f64,
    pub air: f64,
    pub armor: f64,
    pub frozen: f64,
    pub xp_level: f64,
    pub xp_progress: f64,
    pub ground_speed: f64,
    pub vertical_speed: f64,
    pub walk_distance: f64,
    pub yaw_speed: f64,
    pub head_x: f64,
    pub fall_distance: f64,
    pub on_ground: bool,
    pub sneaking: bool,
    pub sprinting: bool,
    pub swimming: bool,
    pub in_water: bool,
    pub in_water_or_rain: bool,
    pub on_fire: bool,
    pub riding: bool,
    pub gliding: bool,
    pub using_item: bool,
    pub use_progress: f64,
    pub use_time: f64,
    pub attack_cooldown: f64,
    pub attack_speed: f64,
    pub main_durability: f64,
    pub off_durability: f64,
    pub main_count: f64,
    pub off_count: f64,
    pub selected_slot: f64,
    pub light: f64,
    pub rain: f64,
    pub thunder: f64,
    pub time_of_day: f64,
    pub moon_phase: f64,
}

/// One query slot (the part of Java's `Values.Slot` Queries uses).
#[derive(Clone, Debug)]
pub struct Slot {
    /// The slot's full name (`q.<name>`).
    pub name: String,
    /// Index into [`NAMES`], or -1 for an effect query.
    pub query: i32,
    /// The effect id (`namespace:path`) for `effect.*` queries.
    pub effect: Option<String>,
    /// Live references; a slot with references is always sampled.
    pub refs: i32,
    /// The tick the slot was last asked for.
    pub asked_tick: i64,
    current: f64,
}

impl Slot {
    fn new(name: String) -> Self {
        Self {
            name,
            query: -1,
            effect: None,
            refs: 0,
            asked_tick: 0,
            current: 0.0,
        }
    }

    /// Java's `Values.Slot.advance`: move the slot to a fresh
    /// sampled value.
    pub fn advance(&mut self, value: f64, _now: i64) {
        self.current = value;
    }

    /// Java's `Values.Slot.current`.
    pub fn current(&self) -> f64 {
        self.current
    }

    /// Java's `Values.Slot.forget`: drop the sampled value.
    pub fn forget(&mut self) {
        self.current = 0.0;
    }
}

thread_local! {
    static SLOTS: RefCell<HashMap<String, Rc<RefCell<Slot>>>> = RefCell::new(HashMap::new());
    static NOTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static SAMPLE: RefCell<Sample> = RefCell::new(Sample::default());
    static SNAPSHOT_PROVIDER: RefCell<Option<Rc<dyn Fn(&mut Sample) -> bool>>> =
        const { RefCell::new(None) };
    static EFFECT_PROVIDER: RefCell<Option<Rc<dyn Fn(&str) -> i32>>> =
        const { RefCell::new(None) };
}

/// Install the provider that fills a [`Sample`] and reports
/// whether a player exists (Java's `PlayerFacts.sample`); the glue
/// supplies it from the live snapshot.
pub fn set_snapshot_provider(provider: Option<Rc<dyn Fn(&mut Sample) -> bool>>) {
    SNAPSHOT_PROVIDER.with(|slot| *slot.borrow_mut() = provider);
}

/// Install the effect-level provider (Java's
/// `PlayerFacts.effectLevel`).
pub fn set_effect_level_provider(provider: Option<Rc<dyn Fn(&str) -> i32>>) {
    EFFECT_PROVIDER.with(|slot| *slot.borrow_mut() = provider);
}

/// Java's `Queries.slot`: the slot for a query name (lower-cased),
/// creating it on first use. `effect.<namespace>.<path>` names
/// become effect queries. Unknown names log once (the first 200)
/// and return `None`.
pub fn slot(name: &str) -> Option<Rc<RefCell<Slot>>> {
    let lowered = name.to_lowercase();
    if let Some(existing) = SLOTS.with(|slots| slots.borrow().get(&lowered).cloned()) {
        existing.borrow_mut().refs += 1;
        return Some(existing);
    }
    let index = index_of(&lowered);
    let mut effect: Option<String> = None;
    if index < 0
        && let Some(rest) = lowered.strip_prefix("effect.")
    {
        if let Some(dot) = rest.find('.') {
            if dot > 0 && dot < rest.len() - 1 {
                effect = Some(format!("{}:{}", &rest[..dot], &rest[dot + 1..]));
            }
        }
    }
    if index < 0 && effect.is_none() {
        let fresh = NOTED.with(|noted| {
            let mut noted = noted.borrow_mut();
            noted.insert(lowered.clone()) && noted.len() < 200
        });
        if fresh {
            log::info!("Punchy: the query q.{lowered} is not one this Punchy has, so it reads 0");
        }
        return None;
    }
    let mut slot = Slot::new(format!("q.{lowered}"));
    slot.query = index;
    slot.effect = effect;
    slot.refs += 1;
    let slot = Rc::new(RefCell::new(slot));
    SLOTS.with(|slots| {
        slots.borrow_mut().insert(lowered, slot.clone());
    });
    Some(slot)
}

fn index_of(name: &str) -> i32 {
    NAMES
        .iter()
        .position(|known| *known == name)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

/// Java's `Queries.anyWanted`: any slot is referenced or was asked
/// within the last 40 ticks.
pub fn any_wanted(tick: i64) -> bool {
    SLOTS.with(|slots| {
        slots
            .borrow()
            .values()
            .any(|slot| slot.borrow().refs > 0 || tick - slot.borrow().asked_tick < 40)
    })
}

/// Java's `Queries.sample`: take one sample and advance every
/// wanted slot. A failing provider is reported to the engine's
/// failed-steps log, as Java reports it.
pub fn sample(now: i64, tick: i64) {
    let empty = SLOTS.with(|slots| slots.borrow().is_empty());
    if empty {
        return;
    }
    let sampled = SNAPSHOT_PROVIDER.with(|provider| {
        let provider = provider.borrow().clone();
        match provider {
            None => false,
            Some(provider) => {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    SAMPLE.with(|sample| provider(&mut sample.borrow_mut()))
                }));
                match result {
                    Ok(sampled) => sampled,
                    Err(payload) => {
                        super::engine::failed("player values", &super::kind::panic_line(&*payload));
                        true
                    }
                }
            }
        }
    });
    let slots: Vec<Rc<RefCell<Slot>>> =
        SLOTS.with(|slots| slots.borrow().values().cloned().collect());
    for slot in slots {
        let (wanted, effect, query) = {
            let slot = slot.borrow();
            (
                slot.refs > 0 || tick - slot.asked_tick < 40,
                slot.effect.clone(),
                slot.query,
            )
        };
        if !wanted {
            continue;
        }
        let mut value = 0.0;
        if sampled {
            if let Some(effect) = &effect {
                value = effect_level(effect) as f64;
            } else if query >= 0 {
                value = SAMPLE.with(|sample| value_of(query, &sample.borrow()));
            }
        }
        slot.borrow_mut().advance(value, now);
    }
}

fn effect_level(effect: &str) -> i32 {
    let provider = EFFECT_PROVIDER.with(|slot| slot.borrow().clone());
    let Some(provider) = provider else {
        return 0;
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| provider(effect))) {
        Ok(level) => level,
        Err(payload) => {
            super::engine::failed("player values", &super::kind::panic_line(&*payload));
            0
        }
    }
}

/// Java's `Queries.value`: the sample field behind a query index.
pub fn value_of(index: i32, sample: &Sample) -> f64 {
    match index {
        0 => sample.animation_speed,
        1 => bool_value(sample.first_person),
        2 => sample.health,
        3 => sample.max_health,
        4 => {
            if sample.max_health > 0.0 {
                sample.health / sample.max_health
            } else {
                0.0
            }
        }
        5 => sample.food,
        6 => sample.saturation,
        7 => sample.air,
        8 => sample.armor,
        9 => sample.frozen,
        10 => sample.xp_level,
        11 => sample.xp_progress,
        12 => sample.ground_speed,
        13 => sample.vertical_speed,
        14 => sample.walk_distance,
        15 => sample.yaw_speed,
        16 => sample.head_x,
        17 => sample.fall_distance,
        18 => bool_value(sample.on_ground),
        19 => bool_value(sample.sneaking),
        20 => bool_value(sample.sprinting),
        21 => bool_value(sample.swimming),
        22 => bool_value(sample.in_water),
        23 => bool_value(sample.in_water_or_rain),
        24 => bool_value(sample.on_fire),
        25 => bool_value(sample.riding),
        26 => bool_value(sample.gliding),
        27 => bool_value(sample.using_item),
        28 => sample.use_progress,
        29 => sample.use_time,
        30 => sample.attack_cooldown,
        31 => sample.attack_speed,
        32 => sample.main_durability,
        33 => sample.off_durability,
        34 => sample.main_count,
        35 => sample.off_count,
        36 => sample.selected_slot,
        37 => sample.light,
        38 => sample.rain,
        39 => sample.thunder,
        40 => sample.time_of_day,
        41 => sample.moon_phase,
        _ => 0.0,
    }
}

fn bool_value(value: bool) -> f64 {
    if value { 1.0 } else { 0.0 }
}

/// Java's `Queries.off`: every slot forgets its value.
pub fn off() {
    SLOTS.with(|slots| {
        for slot in slots.borrow().values() {
            slot.borrow_mut().forget();
        }
    });
}

/// Java's `Queries.readings`: the referenced slots' current
/// values, by full name, in name order.
pub fn readings() -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    SLOTS.with(|slots| {
        for (name, slot) in slots.borrow().iter() {
            let slot = slot.borrow();
            if slot.refs > 0 {
                out.insert(format!("q.{name}"), slot.current());
            }
        }
    });
    out
}

/// Java's `Queries.clear`.
pub fn clear() {
    SLOTS.with(|slots| slots.borrow_mut().clear());
    NOTED.with(|noted| noted.borrow_mut().clear());
}
