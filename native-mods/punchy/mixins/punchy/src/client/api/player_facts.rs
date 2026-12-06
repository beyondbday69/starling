//! Port of `punchy.client.api.PlayerFacts`: the player facts the
//! API's queries read, behind an interface the Minecraft-backed
//! implementation (`mc_player_facts`, the facts group) fills in.
//!
//! Divergences: Java's `Loader` reflectively loads
//! `punchy.client.api.McPlayerFacts` on first use; the port has no
//! reflection, so the implementation registers itself with
//! [`set`] (the glue does this at startup) and [`get`] returns
//! `None` until then — the same observable result as Java's failed
//! load. Java's `Object` player identity in `Motion` becomes an
//! opaque `u64` owner token the implementation assigns per player.
//! The snapshot mapping in [`Sample::from_snapshot`] covers the
//! fields `PlayerSnapshot` carries; the rest keep Java's defaults
//! (0 / false) until the facts implementation samples them live.

use std::sync::{Mutex, OnceLock};

use crate::client::state::snapshot::{Hand, PlayerSnapshot};

/// Java's `PlayerFacts`: one live read of the local player.
pub trait PlayerFacts: Send {
    /// Fill `out` with the player's current sample; false when there
    /// is no player to sample (Java's `sample`). Mutable, as in
    /// Java: implementations accumulate motion state across samples.
    fn sample(&mut self, out: &mut Sample) -> bool;
    /// The level (amplifier + 1) of the named effect, 0 when absent.
    fn effect_level(&self, effect: &str) -> i32;
    /// The current dimension's id, if known.
    fn dimension(&self) -> Option<String>;
    /// The ridden vehicle's type id, if riding.
    fn vehicle(&self) -> Option<String>;
    /// The hand the player is using an item with: 0 main, 1 off,
    /// -1 when not using (Java's `usingHand` int encoding).
    fn using_hand(&self) -> i32;
    fn in_lava(&self) -> bool;
    fn in_rain(&self) -> bool;
    fn wet(&self) -> bool;
    fn frozen(&self) -> bool;
    fn invisible(&self) -> bool;
    fn left_handed(&self) -> bool;
    fn screen_open(&self) -> bool;
}

/// Java's `PlayerFacts.Sample`: the flat per-tick sample the query
/// language reads. All fields are plain values, as in Java.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    pub animation_speed: f32,
    pub first_person: bool,
    pub health: f32,
    pub max_health: f32,
    pub food: f32,
    pub saturation: f32,
    pub air: f32,
    pub armor: f32,
    pub frozen: f32,
    pub xp_level: f32,
    pub xp_progress: f32,
    pub ground_speed: f32,
    pub vertical_speed: f32,
    pub walk_distance: f32,
    pub yaw_speed: f32,
    pub head_x: f32,
    pub fall_distance: f32,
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
    pub use_progress: f32,
    pub use_time: f32,
    pub attack_cooldown: f32,
    pub attack_speed: f32,
    pub main_durability: f32,
    pub off_durability: f32,
    pub main_count: f32,
    pub off_count: f32,
    pub selected_slot: f32,
    pub light: f32,
    pub rain: f32,
    pub thunder: f32,
    pub time_of_day: f32,
    pub moon_phase: f32,
}

impl Sample {
    /// The parts of the sample the engine's per-tick snapshot
    /// already carries; the facts implementation layers the rest
    /// (effect/dimension reads, durability, light, weather) on top.
    pub fn from_snapshot(snapshot: &PlayerSnapshot) -> Self {
        let mut sample = Self {
            first_person: snapshot.first_person,
            health: snapshot.health_ratio * 20.0,
            max_health: 20.0,
            food: snapshot.food_ratio * 20.0,
            ground_speed: (snapshot.forward_speed.powi(2) + snapshot.strafe_speed.powi(2)).sqrt()
                * 20.0,
            vertical_speed: snapshot.vertical_speed * 20.0,
            fall_distance: snapshot.fall_distance,
            on_ground: snapshot.on_ground,
            sneaking: snapshot.sneaking,
            sprinting: snapshot.sprinting,
            swimming: snapshot.swimming,
            in_water: snapshot.in_water,
            in_water_or_rain: snapshot.in_water || snapshot.raining,
            on_fire: snapshot.on_fire,
            riding: snapshot.riding != crate::client::state::snapshot::RideKind::None,
            gliding: snapshot.gliding,
            using_item: snapshot.using_item,
            use_time: snapshot.use_ticks as f32,
            main_count: snapshot.main_hand.count as f32,
            off_count: snapshot.off_hand.count as f32,
            rain: if snapshot.raining { 1.0 } else { 0.0 },
            ..Self::default()
        };
        if snapshot.using_item {
            let used = snapshot.use_item();
            if used.use_duration_ticks > 0 {
                sample.use_progress = snapshot.use_ticks as f32 / used.use_duration_ticks as f32;
            }
        }
        sample
    }

    /// Java's `usingHand` encoding for this snapshot (helper for
    /// implementations): 0 main, 1 off, -1 when not using.
    pub fn using_hand_of(snapshot: &PlayerSnapshot) -> i32 {
        if !snapshot.using_item {
            -1
        } else {
            match snapshot.used_hand {
                Hand::Main => 0,
                Hand::Off => 1,
            }
        }
    }
}

/// Java's `PlayerFacts.Motion`: derives ground/vertical/walk/yaw
/// speeds from successive positions, reset when the owner changes.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    owner: Option<u64>,
    walked: f64,
    last_yaw: f32,
    last_age: i32,
}

impl Motion {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `Motion.fill`: `owner` is the player token, `age` the
    /// player's tick count, `d*` this tick's movement delta and
    /// `yaw` the current head yaw in degrees.
    pub fn fill(
        &mut self,
        out: &mut Sample,
        owner: u64,
        age: i32,
        dx: f64,
        dy: f64,
        dz: f64,
        yaw: f32,
    ) {
        let same = self.owner == Some(owner);
        if !same {
            self.owner = Some(owner);
            self.walked = 0.0;
        }
        let flat = (dx * dx + dz * dz).sqrt();
        self.walked += flat;
        out.ground_speed = flat as f32 * 20.0;
        out.vertical_speed = dy as f32 * 20.0;
        out.walk_distance = self.walked as f32;
        out.yaw_speed = if same && age == self.last_age + 1 {
            wrap_degrees(yaw - self.last_yaw) * 20.0
        } else {
            0.0
        };
        self.last_yaw = yaw;
        self.last_age = age;
    }
}

/// Java's `Motion.wrapDegrees`.
fn wrap_degrees(degrees: f32) -> f32 {
    let mut f = degrees % 360.0;
    if f >= 180.0 {
        f -= 360.0;
    }
    if f < -180.0 {
        f += 360.0;
    }
    f
}

fn state() -> &'static Mutex<Option<Box<dyn PlayerFacts + Send>>> {
    static STATE: OnceLock<Mutex<Option<Box<dyn PlayerFacts + Send>>>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(None))
}

/// Java's `PlayerFacts.set`: replace the facts implementation
/// (Java's reflective default is the glue's `McPlayerFacts`,
/// rebuilt per tick from the live snapshot and registered the
/// same way).
pub fn set(replacement: Option<Box<dyn PlayerFacts + Send>>) {
    if let Ok(mut slot) = state().lock() {
        *slot = replacement;
    }
}

/// Java's `PlayerFacts.get`, in the port's shape: run `f` against
/// the registered facts (sampling needs `&mut`, so the facts are
/// handed over under the lock rather than cloned out). `None`
/// when no facts are registered.
pub fn with<R>(f: impl FnOnce(&mut (dyn PlayerFacts + Send)) -> R) -> Option<R> {
    let mut slot = state().lock().ok()?;
    let facts = slot.as_mut()?;
    Some(f(facts.as_mut()))
}
