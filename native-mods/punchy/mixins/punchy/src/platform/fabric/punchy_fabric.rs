//! Port of `punchy.fabric.PunchyFabric`: Java's common `ModInitializer`
//! whose `onInitialize` is empty. In Horizon it is a documented no-op
//! lifecycle marker — the native-mod bundle has no common-side entry
//! point, and nothing in Java's empty body needs porting.

/// Java's `onInitialize` (empty). Kept as the named lifecycle marker.
pub fn on_initialize() {}
