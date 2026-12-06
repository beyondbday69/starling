//! Port of `punchy.client.boat.HandsFree`: in Java this clears the
//! vanilla `LocalPlayer.handsBusy` flag (found by reflection) while
//! the player rows, so the vanilla hand renderer does not hide the
//! hands the boat driver is posing.
//!
//! There is nothing to port mechanically: the host has no
//! hands-busy flag on the paths the port hooks (the first-person hand
//! pass Punchy post-transforms never consults one), and reflection
//! over private fields has no equivalent in the bundle. `release` is
//! therefore an intentional no-op, kept so the driver's call sequence
//! matches Java's line for line; if a future host hook surfaces a
//! busy-hands state, this is where it gets cleared.

/// Java's `HandsFree.ENABLED`.
pub const ENABLED: bool = true;

/// Java's `release(player)`: clear the player's hands-busy flag.
/// No-op in the port (see the module note).
pub fn release() {}
