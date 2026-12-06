//! Port of `punchy.client.menu.core.showcase.SkinSurface`: the
//! player's skin texture region the preview samples arm pixels
//! from (the arm UV box of the player skin layout).

//! The right arm's skin region (x, y, w, h in a 64×64 skin).
pub const ARM_RIGHT_REGION: (i32, i32, i32, i32) = (40, 16, 4, 12);
/// The left arm's skin region (64×64 layout, 1.18+).
pub const ARM_LEFT_REGION: (i32, i32, i32, i32) = (32, 48, 4, 12);
