//! Port of `punchy.client.render.MinecraftHands`: the rules for
//! which hands vanilla shows in first person, collected in one
//! place so the render pass and the pose pass agree: the main
//! hand always shows (arm when empty, item when held); the off
//! hand shows only while it holds something (or a map with both
//! hands); an invisible player shows no arms but still shows held
//! items.

/// What one hand contributes to the first-person pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandVisibility {
    pub arm: bool,
    pub item: bool,
}

impl HandVisibility {
    pub const HIDDEN: Self = Self {
        arm: false,
        item: false,
    };
}

/// Visibility of both hands for one frame.
pub fn hand_visibility(
    main_holding: bool,
    off_holding: bool,
    holding_map_two_handed: bool,
    invisible: bool,
) -> [HandVisibility; 2] {
    let main = HandVisibility {
        arm: !invisible,
        item: main_holding,
    };
    let off = HandVisibility {
        arm: !invisible && (off_holding || holding_map_two_handed),
        item: off_holding,
    };
    [main, off]
}
