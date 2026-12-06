// Punchy's host glue: builds the engine's `PlayerSnapshot` out of the
// game each tick and drives the engine from the native_frame /
// native_tick / native_command hooks. This file is bundle glue (it is
// only compiled by the native-mod build, like the sibling mods'
// runtime files); the engine itself lives in the `punchy` module and
// has no game dependency.
//
// Snapshot mapping (Java read -> here) and the gaps are listed in
// STAGE2_NOTES.md / STAGE3_NOTES.md. Stage 3 adds: the hand-render
// injection (item_activation_geometry HEAD, the point Hold My Items
// uses), the camera-shake and key injections, real item components
// in the snapshot (enchantments, charged projectiles, consumable,
// kinetic weapon — read from the stack's data at the tick, the same
// reads the game's own item-use code makes), the real main arm, and
// the inspect key (Java's default: GLFW_KEY_I, `key.punchy.inspect`).

use crate::game::punchy::client::animation::data::mat4::Mat4 as PunchyMat4;
use crate::game::punchy::client::render::render_pipelines_bridge::is_identity_delta;
use crate::game::punchy::client::state::{
    Arm, Hand, ItemSnapshot, PlayerSnapshot, RideKind,
};
use crate::game::Screen;
use crate::mesher::Vertex;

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
    /// Set by the key injection, consumed by the next tick's snapshot.
    inspect_pending: bool,
    /// Set by the key injection for pack-defined triggerables
    /// (Stage 5's definitions write here), consumed by the snapshot.
    triggerable_pending: Option<String>,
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
    // Stage 3: the player geometry the arm posing composes against.
    if !crate::game::punchy::player_geo_ready() {
        let geo = crate::native_data!("punchy", "player.geo.json");
        match std::str::from_utf8(geo) {
            Ok(text) => crate::game::punchy::ensure_player_geo(text),
            Err(_) => log::warn!("[Punchy] bundled player.geo.json is not UTF-8"),
        }
    }
}

/// Java's `ItemUseAnimation` name for a resolved animation (the
/// snapshot carries the name, as Java's machines compare it).
fn punchy_use_animation_name(animation: horizon_core::use_animation::UseAnimation) -> &'static str {
    use horizon_core::use_animation::UseAnimation;
    match animation {
        UseAnimation::None => "none",
        UseAnimation::Eat => "eat",
        UseAnimation::Drink => "drink",
        UseAnimation::Block => "block",
        UseAnimation::Bow => "bow",
        UseAnimation::Trident => "trident",
        UseAnimation::Crossbow => "crossbow",
        UseAnimation::Spyglass => "spyglass",
        UseAnimation::TootHorn => "toot_horn",
        UseAnimation::Brush => "brush",
        UseAnimation::Bundle => "bundle",
        UseAnimation::Spear => "spear",
    }
}

/// The snapshot's view of one held stack, with real components
/// (Stage 3): the use animation resolves the way the game's own
/// `item_use_state` resolves it (fixed per-item animations, then
/// the consumable component, then blocks-attacks, then kinetic),
/// enchantments and charged projectiles come off the stack's
/// data, and the use duration is the consumable's seconds or the
/// vanilla fixed durations. `on_cooldown` still has no read at
/// these hooks and stays false (see STAGE3_NOTES.md).
fn punchy_item_snapshot(
    items: &horizon_client::items::Items,
    stack: Option<&horizon_client::items::ItemStack>,
) -> ItemSnapshot {
    let Some(stack) = stack else {
        return ItemSnapshot::default();
    };
    use horizon_core::use_animation::UseAnimation;
    let id = stack.item.to_string();
    let name = id.rsplit(':').next().unwrap_or("");
    let data = stack.data();
    let info = items.get(&stack.item);
    let consumable = horizon_client::item_sync::consumable(stack, items);
    let kinetic = data.is_some_and(|d| d.kinetic_weapon().is_some())
        || name.ends_with("_spear")
        || name == "spear";
    let fixed = match &*stack.item {
        "minecraft:bow" => Some(UseAnimation::Bow),
        "minecraft:crossbow" => Some(UseAnimation::Crossbow),
        "minecraft:trident" => Some(UseAnimation::Trident),
        "minecraft:brush" => Some(UseAnimation::Brush),
        "minecraft:spyglass" => Some(UseAnimation::Spyglass),
        "minecraft:goat_horn" => Some(UseAnimation::TootHorn),
        _ if info.is_some_and(|i| i.bundle) => Some(UseAnimation::Bundle),
        _ => None,
    };
    let blocks_attacks = data.is_some_and(|d| d.other("minecraft:blocks_attacks").is_some())
        || (data.is_none_or(|d| d.other("!minecraft:blocks_attacks").is_none())
            && info.is_some_and(|i| i.blocks_attacks.is_some()));
    let animation = fixed
        .or_else(|| consumable.as_ref().map(|c| c.animation))
        .unwrap_or(if blocks_attacks {
            UseAnimation::Block
        } else if kinetic {
            UseAnimation::Spear
        } else {
            UseAnimation::None
        });
    let use_duration_ticks = match animation {
        UseAnimation::Eat | UseAnimation::Drink => {
            consumable.map_or(0, |c| (c.seconds * 20.0) as i32)
        }
        UseAnimation::Bow | UseAnimation::Trident | UseAnimation::Spear => 72000,
        _ => 0,
    };
    ItemSnapshot {
        id,
        count: stack.count as u32,
        use_animation: punchy_use_animation_name(animation).to_string(),
        use_duration_ticks,
        charged_crossbow: name == "crossbow" && data.is_some_and(|d| !d.charged.is_empty()),
        crossbow_charge_ticks: if name == "crossbow" { 25 } else { 0 },
        has_loyalty: stack.enchantment_level("minecraft:loyalty") > 0,
        has_riptide: stack.enchantment_level("minecraft:riptide") > 0,
        on_cooldown: false,
        kinetic_weapon: kinetic,
    }
}

/// Punchy's column-major Mat4 → glam (both are column-major; the
/// array is the columns verbatim).
fn punchy_to_glam(m: PunchyMat4) -> glam::Mat4 {
    glam::Mat4::from_cols_array(&m.m)
}

/// The player's main arm, from the vanilla main-hand setting.
fn punchy_main_arm(game: &crate::game::Game<'_>) -> Arm {
    if game.settings.main_hand_left {
        Arm::Left
    } else {
        Arm::Right
    }
}

impl<'a> crate::game::Game<'a> {
    /// native_tick: build the snapshot and tick the engine.
    pub(crate) fn punchy_tick(&mut self) {
        punchy_ensure_engine();
        let snapshot = self.punchy_snapshot();
        crate::game::punchy::engine_tick(&snapshot);
    }

    /// native_frame: advance the engine's handlers and build the
    /// frame's posed arms + camera (Stage 3), stored for the frame's
    /// hand-render and camera-shake hooks.
    pub(crate) fn punchy_frame(&mut self, elapsed: std::time::Duration) {
        punchy_ensure_engine();
        let partial = self.clock.fraction() as f32;
        let main_arm = punchy_main_arm(self);
        let _ = crate::game::punchy::engine_frame_pose(
            elapsed.as_secs_f32(),
            partial,
            main_arm,
        );
    }

    /// item_activation_geometry HEAD (Stage 3): post-transform the
    /// vanilla hand pass's vertices by the frame's pose deltas.
    /// `out` holds the hand pass in camera-relative world space
    /// (hand_geometry converts view → world with the sway matrix);
    /// each vertex is taken back to view space, classified to a
    /// side (by view x against the ±0.64 arm anchors) and to arm
    /// vs item (the arm box around the anchor), transformed by
    /// that side's arm/grip view delta, and put back. An identity
    /// pose (no clip playing) leaves the buffer untouched, so the
    /// vanilla pass renders byte-identical — Punchy's safety
    /// property. The classification is a heuristic over the
    /// buffer (the pass carries no per-vertex part ids); see
    /// STAGE3_NOTES.md.
    pub(crate) fn punchy_render_hands(&self, partial: f32, out: &mut Vec<Vertex>) {
        if out.is_empty()
            || self.spectator()
            || self.ui.hide_gui
            || self.sleeping.is_some()
            || !self.camera_type.is_first_person()
            || self.scoping()
            || self.screen != Screen::Playing
            || self
                .player
                .as_ref()
                .is_none_or(|p| p.health.dead_or_dying())
        {
            return;
        }
        let Some(pose) = crate::game::punchy::last_frame_pose() else {
            return;
        };
        if !pose.any_posed() {
            return;
        }
        // The posed arm for the view's right side is the main hand's
        // when the main arm is right, the off hand's otherwise.
        let (right, left) = if punchy_main_arm(self) == Arm::Right {
            (&pose.main, &pose.off)
        } else {
            (&pose.off, &pose.main)
        };
        let deltas = [
            (punchy_to_glam(right.arm_delta_view), !is_identity_delta(right.arm_delta_view)),
            (punchy_to_glam(right.grip_delta_view), !is_identity_delta(right.grip_delta_view)),
            (punchy_to_glam(left.arm_delta_view), !is_identity_delta(left.arm_delta_view)),
            (punchy_to_glam(left.grip_delta_view), !is_identity_delta(left.grip_delta_view)),
        ];
        if deltas.iter().all(|(_, active)| !active) {
            return;
        }
        let to_world = self.sway.to_world(partial, &self.view);
        let to_view = to_world.inverse();
        for vertex in out.iter_mut() {
            let view_pos = to_view.transform_point3(glam::Vec3::from_array(vertex.pos));
            let (anchor, arm_delta, grip_delta) = if view_pos.x >= 0.0 {
                (0.64, deltas[0], deltas[1])
            } else {
                (-0.64, deltas[2], deltas[3])
            };
            // The vanilla arm hangs in a box around its anchor; the
            // held item reaches up and forward from the grip.
            let is_arm = (view_pos.x - anchor).abs() < 0.17
                && view_pos.y < -0.25
                && view_pos.z > -0.5;
            let (delta, active) = if is_arm { arm_delta } else { grip_delta };
            if !active {
                continue;
            }
            vertex.pos = to_world
                .transform_point3(delta.transform_point3(view_pos))
                .to_array();
            let normal = glam::Vec3::new(
                vertex.normal[0] as f32,
                vertex.normal[1] as f32,
                vertex.normal[2] as f32,
            ) / 127.0;
            if normal.length_squared() > 0.001 {
                let rotated = to_world
                    .transform_vector3(delta.transform_vector3(to_view.transform_vector3(normal)))
                    .normalize();
                vertex.normal = [
                    (rotated.x * 127.0).round().clamp(-127.0, 127.0) as i8,
                    (rotated.y * 127.0).round().clamp(-127.0, 127.0) as i8,
                    (rotated.z * 127.0).round().clamp(-127.0, 127.0) as i8,
                    vertex.normal[3],
                ];
            }
        }
    }

    /// native_camera_shake (Stage 3): add the camera bone's shake
    /// and offset for this frame (the pose the frame hook built).
    pub(crate) fn punchy_shake(
        &self,
        _partial: f32,
        shake: &mut crate::game::native_hooks::NativeShake,
    ) {
        if !self.native_playing() {
            return;
        }
        let Some(pose) = crate::game::punchy::last_frame_pose() else {
            return;
        };
        if !pose.camera.active {
            return;
        }
        let (pitch, yaw, roll) = pose.camera.shake_degrees();
        shake.pitch += pitch;
        shake.yaw += yaw;
        shake.roll += roll;
        shake.offset[0] += pose.camera.offset.x;
        shake.offset[1] += pose.camera.offset.y;
        shake.offset[2] += pose.camera.offset.z;
    }

    /// native_key (Stage 3): the inspect key. Java binds
    /// `key.punchy.inspect` to GLFW_KEY_I (73) by default and
    /// records a press at tick end when no screen is open; the
    /// host has no per-mod keybind registration at this hook, so
    /// the glue matches the default key's bare name (`i`) and the
    /// snapshot consumes the pending edge next tick. Pack-defined
    /// triggerables (Stage 5) resolve through the same pending
    /// slot.
    pub(crate) fn punchy_key(&mut self, key: &str, pressed: bool) {
        if !pressed || !self.native_playing() {
            return;
        }
        let lower = key.to_ascii_lowercase();
        let short = lower.strip_prefix("key.keyboard.").unwrap_or(&lower);
        if short == "i"
            && let Ok(mut glue) = GLUE.lock()
        {
            glue.inspect_pending = true;
        }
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
        snap.main_arm = punchy_main_arm(self);
        let items = self.res.items();
        snap.main_hand = punchy_item_snapshot(
            items,
            self.inventory.get(self.selected).and_then(|s| s.as_ref()),
        );
        snap.off_hand = punchy_item_snapshot(items, self.offhand.as_ref());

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
        snap.first_person = self.camera_type.is_first_person();
        // Riding (Stage 4a): the host tracks the ridden vehicle's
        // entity id, and its vehicle lists expose the same surface
        // the Java machines read from the vehicle entity — the boat's
        // paddle state / rowing time / input keys, and any mount's
        // kind and speed. Everything the boat and riding machines
        // read is live from here; see STAGE4_NOTES.md.
        snap.riding = RideKind::None;
        if let Some(vehicle_id) = self.riding {
            if let Some(boat) = self.boats.iter().find(|b| b.id == vehicle_id) {
                snap.riding = RideKind::Boat;
                snap.boat_paddle_left = boat.paddle_state(0);
                snap.boat_paddle_right = boat.paddle_state(1);
                snap.boat_rowing_time = [boat.rowing_time(0, 1.0), boat.rowing_time(1, 1.0)];
                snap.boat_input = boat.input;
                snap.mount_speed =
                    (boat.velocity.x * boat.velocity.x + boat.velocity.z * boat.velocity.z)
                        .sqrt() as f32;
            } else if let Some(cart) = self.carts.iter().find(|c| c.id == vehicle_id) {
                snap.riding = RideKind::Minecart;
                snap.mount_speed =
                    (cart.velocity.x * cart.velocity.x + cart.velocity.z * cart.velocity.z)
                        .sqrt() as f32;
            } else if let Some(mob) = self.mobs.iter().find(|m| m.id == vehicle_id) {
                snap.riding = match mob.kind.id.as_str() {
                    "minecraft:horse"
                    | "minecraft:donkey"
                    | "minecraft:mule"
                    | "minecraft:skeleton_horse"
                    | "minecraft:zombie_horse"
                    | "minecraft:camel" => RideKind::Horse,
                    _ => RideKind::Other,
                };
                snap.mount_speed =
                    (mob.velocity.x * mob.velocity.x + mob.velocity.z * mob.velocity.z).sqrt()
                        as f32;
            }
        }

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
            // Key-injection edges (Stage 3): consumed once.
            snap.inspect_event = std::mem::take(&mut glue.inspect_pending);
            snap.triggerable_event = glue.triggerable_pending.take();
        }
        snap
    }
}
