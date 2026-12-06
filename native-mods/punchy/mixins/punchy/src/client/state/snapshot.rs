//! The engine's input, as data: everything the Java state machines read out
//! of `Minecraft` / `LocalPlayer` / `ItemStack` each tick, flattened into one
//! snapshot the host glue builds once per tick (and tests build by hand).
//!
//! The Java code reads the client directly (`client.player.getUseItem()`,
//! `player.isUsingItem()`, `options.keyUse.isDown()`, …). Horizon state
//! machines may not reach into the game, so the mapping is: every field here
//! is one of those reads, taken at the same moment (the tick). Fields the
//! current host hooks cannot supply yet are marked GAP in STAGE2_NOTES.md
//! and fed their closest available value by the glue.

/// Which hand, as Java's `InteractionHand`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Hand {
    #[default]
    Main,
    Off,
}

impl Hand {
    pub fn opposite(self) -> Self {
        match self {
            Hand::Main => Hand::Off,
            Hand::Off => Hand::Main,
        }
    }

    /// The arm this hand renders on, given the player's main arm (Java's
    /// `PunchyAnimationManager.getUseArm`).
    pub fn arm(self, main_arm: Arm) -> Arm {
        match self {
            Hand::Main => main_arm,
            Hand::Off => main_arm.opposite(),
        }
    }
}

/// Java's `HumanoidArm`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Arm {
    Left,
    #[default]
    Right,
}

impl Arm {
    pub fn opposite(self) -> Self {
        match self {
            Arm::Left => Arm::Right,
            Arm::Right => Arm::Left,
        }
    }

    /// The clip-name suffix for this arm (`use_bow` → `use_bow_right`).
    pub fn suffix(self) -> &'static str {
        match self {
            Arm::Left => "_left",
            Arm::Right => "_right",
        }
    }

    /// The hand that renders on this arm, given the player's main arm
    /// (Java's `PunchyAnimationManager.getHandForArm`).
    pub fn hand(self, main_arm: Arm) -> Hand {
        if self == main_arm {
            Hand::Main
        } else {
            Hand::Off
        }
    }
}

/// What the player is riding, at the granularity the machines branch on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RideKind {
    #[default]
    None,
    Horse,
    Boat,
    Minecart,
    Other,
}

/// One held stack, as the fields the machines read from an `ItemStack`.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemSnapshot {
    /// Registry id (`minecraft:bow`); empty/air when the hand is empty.
    pub id: String,
    pub count: u32,
    /// Java's `ItemUseAnimation` name, lower-case (`eat`, `drink`, `bow`,
    /// `crossbow`, `block`, `spear`, `trident`, `brush`, `spyglass`,
    /// `toot_horn`, `none`).
    pub use_animation: String,
    /// `ItemStack.getUseDuration` in ticks.
    pub use_duration_ticks: i32,
    /// Crossbow with a projectile loaded (`ChargedProjectile` component).
    pub charged_crossbow: bool,
    /// Crossbow charge time in ticks (`CrossbowItem.getChargeDuration`);
    /// 25 in vanilla. Zero when not a crossbow.
    pub crossbow_charge_ticks: i32,
    pub has_loyalty: bool,
    pub has_riptide: bool,
    pub on_cooldown: bool,
    /// Has the `KINETIC_WEAPON` component or is in the spears tag (Java's
    /// `ThrowUse.realSpear`).
    pub kinetic_weapon: bool,
}

impl Default for ItemSnapshot {
    fn default() -> Self {
        Self {
            id: String::new(),
            count: 0,
            use_animation: "none".to_string(),
            use_duration_ticks: 0,
            charged_crossbow: false,
            crossbow_charge_ticks: 0,
            has_loyalty: false,
            has_riptide: false,
            on_cooldown: false,
            kinetic_weapon: false,
        }
    }
}

impl ItemSnapshot {
    pub fn of(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            count: 1,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0 || self.id.is_empty() || self.id == "minecraft:air"
    }

    fn name_is(&self, name: &str) -> bool {
        self.id.rsplit(':').next() == Some(name)
    }

    pub fn is_shield(&self) -> bool {
        self.name_is("shield") || self.use_animation == "block"
    }

    pub fn is_bow(&self) -> bool {
        self.name_is("bow") && !self.is_crossbow()
    }

    pub fn is_crossbow(&self) -> bool {
        self.name_is("crossbow")
    }

    pub fn is_trident(&self) -> bool {
        self.name_is("trident")
    }

    /// A real spear (Java's `ThrowUse.realSpear`): the spears tag or the
    /// kinetic-weapon component.
    pub fn is_spear(&self) -> bool {
        self.kinetic_weapon || self.name_is("spear") || self.id.ends_with("_spear")
    }

    /// Java's `ThrowUse.tridentAnimation`: use animation TRIDENT, or SPEAR
    /// on a stack that is not a real spear.
    pub fn trident_animation(&self) -> bool {
        self.use_animation == "trident" || (self.use_animation == "spear" && !self.is_spear())
    }

    pub fn is_food(&self) -> bool {
        self.use_animation == "eat"
    }

    pub fn is_drink(&self) -> bool {
        self.use_animation == "drink"
    }

    /// Tool/ weapon family by registry name, for the attack/mining machines'
    /// per-family clips (`attack_mace`, the mining fallbacks, …).
    pub fn family(&self) -> &'static str {
        let name = self.id.rsplit(':').next().unwrap_or("");
        if name == "mace" {
            "mace"
        } else if name.ends_with("_pickaxe") {
            "pickaxes"
        } else if name.ends_with("_axe") {
            "axes"
        } else if name.ends_with("_shovel") {
            "shovels"
        } else if name.ends_with("_hoe") {
            "hoes"
        } else if name.ends_with("_sword") {
            "swords"
        } else if self.is_spear() {
            "spears"
        } else if self.is_trident() {
            "trident"
        } else {
            ""
        }
    }
}

/// One tick of player/action state: the engine's only input.
#[derive(Clone, Debug)]
pub struct PlayerSnapshot {
    /// A local player exists and is in a world.
    pub in_world: bool,
    /// `player.tickCount + partialTick`, for age-based logic.
    pub age_ticks: f32,
    pub main_arm: Arm,
    pub main_hand: ItemSnapshot,
    pub off_hand: ItemSnapshot,

    // Item use (Java: isUsingItem / getUsedItemHand / getUseItemRemainingTicks).
    pub using_item: bool,
    pub used_hand: Hand,
    /// Ticks the current use has been held for.
    pub use_ticks: i32,
    /// The use key is physically down (kept shield holds read this).
    pub use_held: bool,
    pub attack_held: bool,

    // One-tick events, consumed by the tick that sees them.
    /// A swing started this tick (Java: a `swing` call on the hand).
    pub swing_event: Option<Hand>,
    /// The attack input was pressed this tick (tracker input).
    pub attack_event: bool,
    /// This swing is a critical hit (falling attack, per Java's tracker).
    pub swing_critical: bool,
    /// The inspect key was pressed this tick.
    pub inspect_event: bool,
    /// Mining started / stopped edges this tick.
    pub mine_started: bool,
    pub mine_stopped: bool,
    /// A GUI container was closed this tick.
    pub container_closed_event: bool,
    /// The player woke from a bed this tick.
    pub woke_event: bool,
    /// A triggerable key was pressed; the value is its clip/type name.
    pub triggerable_event: Option<String>,

    // Sustained action state.
    /// Mining (destroying a block) is in progress.
    pub mining: bool,
    /// Mining style from the targeted face/motion: 0 forward, 1 sideways,
    /// 2 digging (Java picks from the block face and player motion).
    pub mining_style: u8,
    /// Swing progress 0..1 of the active swing, when known.
    pub swing_progress: f32,

    // Movement / posture.
    pub on_ground: bool,
    pub sprinting: bool,
    pub sneaking: bool,
    pub moving: bool,
    /// Signed forward speed in blocks/tick (negative = backward), and
    /// strafe (positive = right).
    pub forward_speed: f32,
    pub strafe_speed: f32,
    pub vertical_speed: f32,
    pub fall_distance: f32,
    pub jumping: bool,
    pub climbing: bool,
    pub crawling: bool,
    pub swimming: bool,
    pub in_water: bool,
    pub submerged: bool,
    pub head_in_water: bool,
    pub gliding: bool,
    pub riptide: bool,
    pub on_fire: bool,
    pub sleeping: bool,
    pub dead: bool,
    pub screen_open: bool,

    // Riding.
    pub riding: RideKind,
    pub boat_paddle_left: bool,
    pub boat_paddle_right: bool,
    /// Mount speed for the riding machines' `anim_speed_` expressions.
    pub mount_speed: f32,
    /// Stage 4a: the camera is in first person (Java's
    /// `options.getCameraType().isFirstPerson()`, which `BoatDriver`
    /// gates on). The glue reads the host's camera type.
    pub first_person: bool,
    /// Stage 4a: the ridden boat's `rowingTime(side, 1.0)` per side
    /// (index 0 = left paddle, 1 = right), the phase source
    /// `BoatDriver.steer` locks the rowing rig to. Zero when not in a
    /// boat.
    pub boat_rowing_time: [f32; 2],
    /// Stage 4a: the ridden boat's input keys `[left, right, up, down]`
    /// (the host boat's `input` array, Java's `options.keyLeft/...` as
    /// the boat captured them). `BoatDriver`'s reverse-steering branch
    /// reads `down`. All false when not in a boat.
    pub boat_input: [bool; 4],

    // Body / environment, for the ambient machines.
    pub health_ratio: f32,
    pub food_ratio: f32,
    pub in_desert: bool,
    pub raining: bool,
    pub is_day: bool,
    /// Standing in shallow water with a floor under it (walk-on-water).
    pub shallow_water: bool,
    /// Feet in mud (mud block / muddy mangrove roots below).
    pub in_mud: bool,
    /// Hands or body wet recently (dry-out / sweat machines read levels the
    /// snapshot carries as 0..1 wetness and heat).
    pub wetness: f32,
    pub heat: f32,
}

impl Default for PlayerSnapshot {
    fn default() -> Self {
        Self {
            in_world: false,
            age_ticks: 0.0,
            main_arm: Arm::Right,
            main_hand: ItemSnapshot::default(),
            off_hand: ItemSnapshot::default(),
            using_item: false,
            used_hand: Hand::Main,
            use_ticks: 0,
            use_held: false,
            attack_held: false,
            swing_event: None,
            attack_event: false,
            swing_critical: false,
            inspect_event: false,
            mine_started: false,
            mine_stopped: false,
            container_closed_event: false,
            woke_event: false,
            triggerable_event: None,
            mining: false,
            mining_style: 0,
            swing_progress: 0.0,
            on_ground: true,
            sprinting: false,
            sneaking: false,
            moving: false,
            forward_speed: 0.0,
            strafe_speed: 0.0,
            vertical_speed: 0.0,
            fall_distance: 0.0,
            jumping: false,
            climbing: false,
            crawling: false,
            swimming: false,
            in_water: false,
            submerged: false,
            head_in_water: false,
            gliding: false,
            riptide: false,
            on_fire: false,
            sleeping: false,
            dead: false,
            screen_open: false,
            riding: RideKind::None,
            boat_paddle_left: false,
            boat_paddle_right: false,
            mount_speed: 0.0,
            first_person: false,
            boat_rowing_time: [0.0, 0.0],
            boat_input: [false; 4],
            health_ratio: 1.0,
            food_ratio: 1.0,
            in_desert: false,
            raining: false,
            is_day: true,
            shallow_water: false,
            in_mud: false,
            wetness: 0.0,
            heat: 0.0,
        }
    }
}

impl PlayerSnapshot {
    pub fn item_in_hand(&self, hand: Hand) -> &ItemSnapshot {
        match hand {
            Hand::Main => &self.main_hand,
            Hand::Off => &self.off_hand,
        }
    }

    pub fn use_item(&self) -> &ItemSnapshot {
        self.item_in_hand(self.used_hand)
    }

    /// Falling under gravity with real fall distance (the falling machine's
    /// and the critical-hit test's shared condition shape).
    pub fn is_falling(&self) -> bool {
        !self.on_ground && self.vertical_speed < 0.0 && !self.gliding && !self.swimming
    }
}
