//! Port of the Java packages `punchy` (root), `punchy.fabric` and
//! `punchy.platform`: the mod identity, the (former) Fabric entry
//! points, and the platform service traits with their Horizon
//! implementation. There is no Fabric in Horizon: the native-mod
//! bundle glue (list.rs / runtime.rs) is the loader, and
//! `platform::platform` holds the service implementations over it.

pub mod fabric;
pub mod platform;
pub mod punchy;
