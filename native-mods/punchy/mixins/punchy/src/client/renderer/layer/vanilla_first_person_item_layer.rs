//! Port of `punchy.client.renderer.layer.VanillaFirstPersonItemLayer`:
//! the first-person item layer Punchy poses — its `ToolKind` enum
//! (the classification `ToolKindResolver` produces and the tuning
//! tables key on) and the layer's per-kind grip choice: most kinds
//! render on the item grip bone; blocks and the special in-hand
//! items (boat, chest, minecart, buckets) render through their
//! own proxy contexts.

/// The kind of a held item, for animations and tuning.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolKind {
    #[default]
    EmptyHand,
    Sword,
    Axe,
    Pickaxe,
    Shovel,
    Hoe,
    Spear,
    Lantern,
    CreatureBucket,
    Bucket,
    Minecart,
    Boat,
    Bow,
    Arrow,
    Crossbow,
    Shield,
    FishingRod,
    Trident,
    Spyglass,
    Flint,
    Mace,
    Torch,
    Chest,
    ButtonPlate,
    Redstone,
    Block,
    Other,
}

impl ToolKind {
    /// Kinds rendered by a dedicated in-hand proxy renderer
    /// rather than on the grip bone.
    pub fn has_proxy_renderer(self) -> bool {
        matches!(
            self,
            ToolKind::Boat
                | ToolKind::Chest
                | ToolKind::Minecart
                | ToolKind::CreatureBucket
                | ToolKind::Bucket
        )
    }

    /// Kinds whose swing is a tool swing (the mining/attack
    /// families apply); the rest use the generic hand swing.
    pub fn is_tool(self) -> bool {
        matches!(
            self,
            ToolKind::Sword
                | ToolKind::Axe
                | ToolKind::Pickaxe
                | ToolKind::Shovel
                | ToolKind::Hoe
                | ToolKind::Spear
                | ToolKind::Mace
                | ToolKind::Trident
        )
    }
}
