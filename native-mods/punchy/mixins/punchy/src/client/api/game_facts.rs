//! Port of `punchy.client.api.GameFacts`: the game-world reads
//! the API layer needs, behind one interface so the engine logic
//! never touches Minecraft objects directly.
//!
//! Java's `Object` player/entity/stack/container handles become
//! the port's snapshots: a player is a `PlayerSnapshot`, a stack
//! an `ItemSnapshot` (see `client::state::snapshot`). Where Java
//! returns an opaque handle only for identity comparison (the
//! `Sample`'s `player` / `level` / `mainItem` / `offItem`), the
//! port carries identity keys / item ids instead: `player` and
//! `level` are opaque `u64` keys that only need to change when
//! the underlying object changes, and the items are registry ids
//! (`None` = empty hand, as in Java).
//!
//! Java's default methods keep their bodies here as trait
//! defaults: `lacks` is false, `equipmentStack` delegates slot 1
//! (chest) to `chest_stack` and answers `None` otherwise,
//! `sample` is false, `useStack` / `newStack` are `None`,
//! `cameraPosition` / `guiSize` / `hasPackEntry` are false, and
//! `isEmpty` is "no item".

use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

/// Equipment slot indices (Java's `HEAD` / `CHEST` / `LEGS` /
/// `FEET` constants on the interface).
pub const HEAD: i32 = 0;
pub const CHEST: i32 = 1;
pub const LEGS: i32 = 2;
pub const FEET: i32 = 3;

/// Java's `GameFacts.Sample`: one tick of the facts the moment
/// edge detector (`Edges`) diffs against the previous tick.
/// `clear()` in Java only nulls the object fields; here it resets
/// the identity/item fields and leaves the scalars, as in Java.
#[derive(Clone, Debug, Default)]
pub struct Sample {
    /// Identity key of the local player object.
    pub player: Option<u64>,
    /// Identity key of the level object.
    pub level: Option<u64>,
    pub health: f32,
    pub max_health: f32,
    pub food: i32,
    pub on_ground: bool,
    pub fall_distance: f32,
    pub velocity_y: f64,
    pub in_water: bool,
    pub eye_in_water: bool,
    pub on_fire: bool,
    pub sleeping: bool,
    pub dead: bool,
    pub screen_open: bool,
    pub left_handed: bool,
    pub xp_level: i32,
    pub slot: i32,
    /// Registry id of the main hand's item (`None` = empty).
    pub main_item: Option<String>,
    /// Registry id of the off hand's item (`None` = empty).
    pub off_item: Option<String>,
    pub main_near_break: bool,
    pub off_near_break: bool,
}

impl Sample {
    /// Java's `Sample.clear()`.
    pub fn clear(&mut self) {
        self.player = None;
        self.level = None;
        self.main_item = None;
        self.off_item = None;
    }
}

/// Java's `GameFacts` interface, over snapshots.
pub trait GameFacts {
    /// Java's `localPlayer()`: the local player, when in a world.
    fn local_player(&self) -> Option<&PlayerSnapshot>;

    /// Java's `cameraEntity()`: the camera entity's snapshot. The
    /// port's snapshot only models the local player, so adapters
    /// answer the local player (the camera entity in first person).
    fn camera_entity(&self) -> Option<&PlayerSnapshot>;

    /// Java's `firstPerson()`.
    fn first_person(&self) -> bool;

    /// Java's `invisible(entity)`.
    fn invisible(&self, player: &PlayerSnapshot) -> bool;

    /// Java's `heldStack(player, mainHand)`.
    fn held_stack(&self, player: &PlayerSnapshot, main_hand: bool) -> Option<ItemSnapshot>;

    /// Java's `item(stack)`: whether the stack holds an item at
    /// all — `Some(id)` in Java is the `Item`; here the registry
    /// id stands in, `None` for an empty stack.
    fn item(&self, stack: &ItemSnapshot) -> Option<String>;

    /// Java's `itemId(stack)`.
    fn item_id(&self, stack: &ItemSnapshot) -> Option<String>;

    /// Java's `itemClass(stack)`: the item's class name, when the
    /// adapter knows it. The snapshot carries no class, so the
    /// built-in adapter answers `None` (Java's neutral result for
    /// an unreadable stack).
    fn item_class(&self, stack: &ItemSnapshot) -> Option<String>;

    /// Java's `hasItemTag(stack, tag)`.
    fn has_item_tag(&self, stack: &ItemSnapshot, tag: &str) -> bool;

    /// Java's `chestStack(player)`: the chest-slot stack.
    fn chest_stack(&self, player: &PlayerSnapshot) -> Option<ItemSnapshot>;

    /// Java's `containerSize(container)`: containers are not part
    /// of the snapshot model; adapters answer 0, Java's result
    /// for a non-container.
    fn container_size(&self) -> i32 {
        0
    }

    /// Java's `containerStack(container, slot)`.
    fn container_stack(&self, slot: i32) -> Option<ItemSnapshot> {
        let _ = slot;
        None
    }

    /// Java's `lacks(feature)`: a feature this adapter's game
    /// build does not have.
    fn lacks(&self, feature: &str) -> bool {
        let _ = feature;
        false
    }

    /// Java's default `equipmentStack(entity, slot)`: only the
    /// chest slot is answered (by `chest_stack`).
    fn equipment_stack(&self, player: &PlayerSnapshot, slot: i32) -> Option<ItemSnapshot> {
        if slot == CHEST {
            self.chest_stack(player)
        } else {
            None
        }
    }

    /// Java's default `sample(out)`: fill one edge-detector
    /// sample; false when there is no player/level to sample.
    fn sample(&self, out: &mut Sample) -> bool {
        let _ = out;
        false
    }

    /// Java's default `useStack(player)`: the stack in use.
    fn use_stack(&self, player: &PlayerSnapshot) -> Option<ItemSnapshot> {
        let _ = player;
        None
    }

    /// Java's default `cameraPosition(out)`: write the camera
    /// position into `out` ([x, y, z]); false when unknown.
    fn camera_position(&self, out: &mut [f64; 3]) -> bool {
        let _ = out;
        false
    }

    /// Java's default `guiSize(out)`: write the GUI-scaled
    /// [width, height] into `out`; false when unknown.
    fn gui_size(&self, out: &mut [i32; 2]) -> bool {
        let _ = out;
        false
    }

    /// Java's default `hasPackEntry(stack)`: the stack has a
    /// pack-authored tuning profile.
    fn has_pack_entry(&self, stack: &ItemSnapshot) -> bool {
        let _ = stack;
        false
    }

    /// Java's default `newStack(itemId)`: a fresh one-count stack
    /// of the item, or `None` when the id names no item.
    fn new_stack(&self, item_id: &str) -> Option<ItemSnapshot> {
        let _ = item_id;
        None
    }

    /// Java's default `isEmpty(stack)`: no item in the stack.
    fn is_empty(&self, stack: &ItemSnapshot) -> bool {
        self.item(stack).is_none()
    }
}
