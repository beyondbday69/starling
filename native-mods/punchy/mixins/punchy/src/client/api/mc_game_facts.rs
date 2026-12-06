//! Port of `punchy.client.api.McGameFacts`: the `GameFacts`
//! implementation backed by the live game.
//!
//! Java reads `Minecraft.getInstance()` directly. The port's
//! adapter is built over the tick's `PlayerSnapshot` (the host
//! glue's flattening of exactly those reads), plus the two
//! identity keys `Sample` needs: the glue bumps `player_key` when
//! the player object changes and `level_key` when the level
//! changes, which is all `Edges` compares them for.
//!
//! Reads the snapshot does not carry return Java's neutral
//! defaults and are noted inline: item tags (no tag data —
//! false), the chest slot (no equipment — `None`), camera
//! position and GUI size (host window state — false, so callers
//! keep their fallback), item class (no class objects — `None`),
//! and pack entries (the tuning profile lookup lives with the
//! render glue — false). `newStack` cannot check the item
//! registry, so it builds the snapshot for any well-formed id;
//! an empty id answers `None`, matching Java's unknown-item
//! result for the ids callers actually pass.

use crate::client::state::snapshot::{Arm, Hand, ItemSnapshot, PlayerSnapshot};

use super::game_facts::{GameFacts, Sample};

/// Java's `McGameFacts`, as an adapter over one tick's snapshot.
#[derive(Clone, Debug)]
pub struct McGameFacts {
    /// The tick's player snapshot (`None` = no local player).
    pub snapshot: Option<PlayerSnapshot>,
    /// Identity key of the player object (see the module doc).
    pub player_key: u64,
    /// Identity key of the level object.
    pub level_key: u64,
}

impl McGameFacts {
    pub fn new(snapshot: Option<PlayerSnapshot>, player_key: u64, level_key: u64) -> Self {
        Self {
            snapshot,
            player_key,
            level_key,
        }
    }
}

impl GameFacts for McGameFacts {
    fn local_player(&self) -> Option<&PlayerSnapshot> {
        self.snapshot.as_ref().filter(|s| s.in_world)
    }

    fn camera_entity(&self) -> Option<&PlayerSnapshot> {
        // The snapshot models only the local player; in first
        // person (the only view Punchy poses) that is the camera
        // entity.
        self.local_player()
    }

    fn first_person(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|s| s.first_person)
    }

    fn invisible(&self, _player: &PlayerSnapshot) -> bool {
        // The snapshot carries no invisibility flag; Java's
        // `Entity.isInvisible()` on the local player is false in
        // the cases the snapshot models, so the neutral default
        // is false.
        false
    }

    fn held_stack(&self, player: &PlayerSnapshot, main_hand: bool) -> Option<ItemSnapshot> {
        Some(
            player
                .item_in_hand(if main_hand { Hand::Main } else { Hand::Off })
                .clone(),
        )
    }

    fn item(&self, stack: &ItemSnapshot) -> Option<String> {
        if stack.is_empty() {
            None
        } else {
            Some(stack.id.clone())
        }
    }

    fn item_id(&self, stack: &ItemSnapshot) -> Option<String> {
        if stack.is_empty() {
            None
        } else {
            Some(stack.id.clone())
        }
    }

    fn item_class(&self, _stack: &ItemSnapshot) -> Option<String> {
        None
    }

    fn has_item_tag(&self, _stack: &ItemSnapshot, _tag: &str) -> bool {
        false
    }

    fn chest_stack(&self, _player: &PlayerSnapshot) -> Option<ItemSnapshot> {
        None
    }

    fn sample(&self, out: &mut Sample) -> bool {
        let Some(player) = self.local_player() else {
            return false;
        };
        out.player = Some(self.player_key);
        out.level = Some(self.level_key);
        // Java reads absolute health/food; the snapshot carries
        // ratios, scaled here by the vanilla maxima (20) — the
        // edge detector only diffs health, so the scale cancels.
        out.health = player.health_ratio * 20.0;
        out.max_health = 20.0;
        out.food = (player.food_ratio * 20.0).round() as i32;
        out.on_ground = player.on_ground;
        out.fall_distance = player.fall_distance;
        out.velocity_y = player.vertical_speed as f64;
        out.in_water = player.in_water;
        out.eye_in_water = player.head_in_water;
        out.on_fire = player.on_fire;
        out.sleeping = player.sleeping;
        out.dead = player.dead;
        out.screen_open = player.screen_open;
        out.left_handed = player.main_arm == Arm::Left;
        // The snapshot carries no xp level or selected slot; both
        // read Java's zero default, so `level_up` / `slot_change`
        // edges stay silent until the glue supplies them.
        out.xp_level = 0;
        out.slot = 0;
        out.main_item = self.item_id(&player.main_hand);
        out.off_item = self.item_id(&player.off_hand);
        // Near-break needs damage values the snapshot does not
        // carry; false is Java's result for an undamageable item.
        out.main_near_break = false;
        out.off_near_break = false;
        true
    }

    fn use_stack(&self, player: &PlayerSnapshot) -> Option<ItemSnapshot> {
        if player.using_item {
            Some(player.use_item().clone())
        } else {
            None
        }
    }

    fn new_stack(&self, item_id: &str) -> Option<ItemSnapshot> {
        let id = item_id.trim();
        if id.is_empty() {
            None
        } else {
            Some(ItemSnapshot::of(id))
        }
    }

    fn is_empty(&self, stack: &ItemSnapshot) -> bool {
        stack.is_empty()
    }
}
