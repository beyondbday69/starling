// Punchy's host glue: builds the engine's `PlayerSnapshot` out of the
// game each tick and drives the engine from the native_frame /
// native_tick / native_command hooks. This file is bundle glue (it is
// only compiled by the native-mod build, like the sibling mods'
// runtime files); the engine itself lives in the `punchy` module and
// has no game dependency.
//
// Snapshot mapping (Java read -> here) and the gaps are listed in
// STAGE2_NOTES.md. In short: everything the sibling mods already read
// at these hooks is wired; event edges the tick hook cannot see
// (inspect key, container close, wake) stay unset until the key/screen
// injections land in Stage 5, and item component data the held-stack
// view does not expose (enchantments, charged projectiles, food) is
// approximated from the item id.

use crate::game::punchy::client::state::{
    Arm, Hand, ItemSnapshot, PlayerSnapshot, RideKind,
};

/// The `/punchy` debug command name (registered for chat completion).
pub const COMMAND_PUNCHY: &str = "punchy";

/// Glue-side edge/counter state the snapshot derivation needs (the
/// tick hook sees levels, the engine's snapshot carries edges).
#[derive(Default)]
struct GlueState {
    attack_held: bool,
    mining: bool,
    using_ticks: i32,
    fall_distance: f32,
}

static GLUE: std::sync::Mutex<GlueState> = std::sync::Mutex::new(GlueState {
    attack_held: false,
    mining: false,
    using_ticks: 0,
    fall_distance: 0.0,
});

/// Loads the bundled animation files and builds the shared engine,
/// once. The texts come from the bundle's `data/` folder, staged as
/// `native-data/punchy/` (the same macro the list hook uses).
fn punchy_ensure_engine() {
    if crate::game::punchy::engine_started() {
        return;
    }
    let first = crate::native_data!("punchy", "player.animation.json");
    let third = crate::native_data!("punchy", "player_3_p.animation.json");
    let (Ok(first), Ok(third)) = (std::str::from_utf8(first), std::str::from_utf8(third)) else {
        log::warn!("[Punchy] bundled animation files are not UTF-8");
        return;
    };
    crate::game::punchy::ensure_engine(first, third);
}

/// The snapshot's view of one held stack. Component-level data the
/// stack view does not expose is approximated from the item id (see
/// STAGE2_NOTES.md).
fn punchy_item_snapshot(stack: Option<&horizon_client::items::ItemStack>) -> ItemSnapshot {
    let Some(stack) = stack else {
        return ItemSnapshot::default();
    };
    let id = stack.item.to_string();
    let name = id.rsplit(':').next().unwrap_or("").to_string();
    let use_animation = match name.as_str() {
        "shield" => "block",
        "bow" => "bow",
        "crossbow" => "crossbow",
        "trident" => "trident",
        _ if name.ends_with("_spear") || name == "spear" => "spear",
        _ => "none",
    }
    .to_string();
    ItemSnapshot {
        id,
        count: stack.count as u32,
        use_animation,
        use_duration_ticks: 0,
        charged_crossbow: false,
        crossbow_charge_ticks: if name == "crossbow" { 25 } else { 0 },
        has_loyalty: false,
        has_riptide: false,
        on_cooldown: false,
        kinetic_weapon: name.ends_with("_spear") || name == "spear",
    }
}

impl<'a> crate::game::Game<'a> {
    /// native_tick: build the snapshot and tick the engine.
    pub(crate) fn punchy_tick(&mut self) {
        punchy_ensure_engine();
        let snapshot = self.punchy_snapshot();
        crate::game::punchy::engine_tick(&snapshot);
    }

    /// native_frame: advance the engine's handlers. Nothing renders
    /// the pose matrices yet (Stage 3); the frame step keeps playback
    /// time honest between ticks.
    pub(crate) fn punchy_frame(&mut self, elapsed: std::time::Duration) {
        punchy_ensure_engine();
        let _ = crate::game::punchy::engine_frame(elapsed.as_secs_f32(), 0.0);
    }

    /// native_command: `/punchy` dumps the engine's current clip/state
    /// to chat (the mod's debug surface).
    pub(crate) fn punchy_command(&mut self, command: &str, ran: &mut bool) {
        let command = command.trim();
        if command != COMMAND_PUNCHY && !command.starts_with("punchy ") {
            return;
        }
        *ran = true;
        punchy_ensure_engine();
        match crate::game::punchy::engine_debug_state() {
            Some(state) => self.native_chat(&format!("[Punchy] {state}")),
            None => self.native_chat("[Punchy] engine not started"),
        }
    }

    /// The tick's snapshot, from the reads the sibling mods already
    /// make at these hooks.
    fn punchy_snapshot(&self) -> PlayerSnapshot {
        let mut snap = PlayerSnapshot::default();
        let Some(p) = self.player.as_ref() else {
            return snap;
        };
        snap.in_world = true;
        snap.age_ticks = self.ticks as f32;
        snap.main_arm = Arm::Right;
        snap.main_hand = punchy_item_snapshot(self.inventory.get(self.selected).and_then(|s| s.as_ref()));
        snap.off_hand = punchy_item_snapshot(self.offhand.as_ref());

        let attack_held = self.left || self.pad.holds_action("key.attack");
        let use_held = self.right || self.pad.holds_action("key.use");
        snap.attack_held = attack_held;
        snap.use_held = use_held;
        snap.using_item = self.using.is_some();
        snap.used_hand = match self.used_hand() {
            Some(horizon_client::first_person::Hand::Off) => Hand::Off,
            _ => Hand::Main,
        };
        snap.mining = self.mining;

        let vx = p.velocity.x as f32;
        let vy = p.velocity.y as f32;
        let vz = p.velocity.z as f32;
        // World velocity into yaw-relative forward/strafe (yaw is the
        // game's own look yaw, as the gyro mod consumes it).
        let (sin, cos) = (self.yaw.sin(), self.yaw.cos());
        snap.forward_speed = -sin * vx - cos * vz;
        snap.strafe_speed = cos * vx - sin * vz;
        snap.vertical_speed = vy;
        snap.moving = (vx * vx + vz * vz).sqrt() > 0.01;
        snap.on_ground = p.ground.on_ground;
        snap.sneaking = p.shift_key_down || p.local_crouching;
        snap.swimming = p.swimming;
        snap.in_water = p.fluids.was_touching_water;
        snap.submerged = p.fluids.was_touching_water && p.swimming;
        snap.climbing = p.last_climbable.is_some();
        snap.crawling = p.pose == crate::pose::Pose::Swimming && !p.fluids.was_touching_water;
        snap.gliding = p.fall_flying;
        snap.riptide = p.auto_spin_attack_ticks > 0;
        snap.screen_open = self.pause;
        snap.riding = RideKind::None;

        if let Ok(mut glue) = GLUE.lock() {
            // Attack press edge -> the tick's swing/attack events.
            if attack_held && !glue.attack_held {
                snap.attack_event = true;
                snap.swing_event = Some(Hand::Main);
                snap.swing_critical = snap.is_falling();
            }
            glue.attack_held = attack_held;
            // Mining edges.
            snap.mine_started = self.mining && !glue.mining;
            snap.mine_stopped = !self.mining && glue.mining;
            glue.mining = self.mining;
            // Use duration counter.
            if snap.using_item {
                glue.using_ticks = glue.using_ticks.saturating_add(1);
            } else {
                glue.using_ticks = 0;
            }
            snap.use_ticks = glue.using_ticks;
            // Fall distance accumulation (the player record the mods
            // read has no fall-distance field at these hooks).
            if !snap.on_ground && vy < 0.0 {
                glue.fall_distance += -vy;
            } else if snap.on_ground {
                glue.fall_distance = 0.0;
            }
            snap.fall_distance = glue.fall_distance;
        }
        snap
    }
}
