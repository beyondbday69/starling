//! Port of `punchy.client.api.McPlayerFacts`: the `PlayerFacts`
//! implementation backed by the live local player.
//!
//! Java reads `LocalPlayer` / `Level` directly. The port's
//! adapter is built over the tick's `PlayerSnapshot` plus the
//! config's animation speed (Java's
//! `PunchyConfig.getAnimationSpeed()`); the snapshot-carried
//! fields come from `Sample::from_snapshot`, and the `Motion`
//! helper (in `player_facts`) accumulates walk distance across
//! samples. The trait's `&self` shape puts `Motion` behind a
//! `RefCell`.
//!
//! Reads the snapshot does not carry answer Java's neutral
//! defaults and are noted: saturation / air / armor / xp read
//! their full-or-zero defaults (1.0 air as in Java's no-supply
//! branch, 0 elsewhere), head pitch and yaw speed read 0 (the
//! snapshot has no look angles — `Motion.fill` is fed a yaw of
//! 0, so its yaw speed is 0), light / thunder / moon phase
//! read 0, time of day reads a fixed day/night value from the
//! snapshot's `is_day`, and effect levels read 0. Durability
//! reads 1.0 (no damage values), as in Java for an
//! undamageable stack. Dimension reads empty (the trait's
//! no-dimension value); the vehicle reads approximately from
//! the snapshot's `RideKind`.

use std::cell::RefCell;

use crate::client::state::snapshot::{PlayerSnapshot, RideKind};

use super::player_facts::{Motion, PlayerFacts, Sample};

/// Java's `McPlayerFacts`, as an adapter over one tick's
/// snapshot.
#[derive(Debug)]
pub struct McPlayerFacts {
    /// The tick's player snapshot (`None` = no local player).
    pub snapshot: Option<PlayerSnapshot>,
    /// Java's `PunchyConfig.getAnimationSpeed()`.
    pub animation_speed: f32,
    /// Identity key of the player object, for `Motion`'s
    /// same-player check (Java compares weak references).
    pub player_key: u64,
    motion: RefCell<Motion>,
}

impl McPlayerFacts {
    pub fn new(snapshot: Option<PlayerSnapshot>, animation_speed: f32, player_key: u64) -> Self {
        Self {
            snapshot,
            animation_speed,
            player_key,
            motion: RefCell::new(Motion::new()),
        }
    }
}

impl PlayerFacts for McPlayerFacts {
    fn sample(&mut self, out: &mut Sample) -> bool {
        let Some(player) = self.snapshot.as_ref().filter(|s| s.in_world) else {
            return false;
        };
        *out = Sample::from_snapshot(player);
        out.animation_speed = self.animation_speed;
        // Motion.fill: the snapshot's speeds are per-tick
        // deltas already (blocks/tick); yaw is not carried.
        let age = player.age_ticks as i32;
        let dx = player.forward_speed as f64;
        let dy = player.vertical_speed as f64;
        let dz = player.strafe_speed as f64;
        self.motion
            .borrow_mut()
            .fill(out, self.player_key, age, dx, dy, dz, 0.0);
        out.use_time = player.use_ticks as f32 / 20.0;
        out.attack_cooldown = 1.0;
        out.attack_speed = 4.0;
        out.main_durability = 1.0;
        out.off_durability = 1.0;
        out.time_of_day = if player.is_day { 0.25 } else { 0.75 };
        true
    }

    fn effect_level(&self, _effect: &str) -> i32 {
        0
    }

    fn dimension(&self) -> Option<String> {
        // The snapshot carries no dimension id (documented gap);
        // in-world answers the empty id, out-of-world none.
        self.snapshot.as_ref().map(|_| String::new())
    }

    fn vehicle(&self) -> Option<String> {
        let player = self.snapshot.as_ref()?;
        Some(match player.riding {
            RideKind::None => String::new(),
            RideKind::Horse => "minecraft:horse".to_string(),
            RideKind::Boat => "minecraft:oak_boat".to_string(),
            RideKind::Minecart => "minecraft:minecart".to_string(),
            RideKind::Other => "minecraft:unknown".to_string(),
        })
    }

    fn using_hand(&self) -> i32 {
        // The trait's encoding: 0 main, 1 off, -1 not using
        // (see `Sample::using_hand_of`).
        match self.snapshot.as_ref() {
            Some(player) if player.in_world => Sample::using_hand_of(player),
            _ => -1,
        }
    }

    fn in_lava(&self) -> bool {
        false
    }

    fn in_rain(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|s| s.raining)
    }

    fn wet(&self) -> bool {
        self.snapshot
            .as_ref()
            .is_some_and(|s| s.in_water || s.raining || s.wetness > 0.0)
    }

    fn frozen(&self) -> bool {
        false
    }

    fn invisible(&self) -> bool {
        false
    }

    fn left_handed(&self) -> bool {
        self.snapshot
            .as_ref()
            .is_some_and(|s| s.main_arm == crate::client::state::snapshot::Arm::Left)
    }

    fn screen_open(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|s| s.screen_open)
    }
}
