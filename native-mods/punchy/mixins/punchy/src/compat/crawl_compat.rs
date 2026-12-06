//! Port of `punchy.compat.CrawlCompat`: the is-crawling test
//! the crawl state machine asks.
//!
//! Java's fallback (`original$isCrawling`) is pure vanilla pose
//! logic: the Crawl mod's CRAWLING pose counts, and so does the
//! vanilla SWIMMING pose on land (forced-swim under a slab or
//! in a 1-block gap is what vanilla crawling looks like). The
//! API's movement-state answer (`ItemAsks.movementState`) wins
//! when a mod provides one. Only the availability check touches
//! the other mod, and it is a plain presence lookup.

use super::installed_mods;

pub const MOD_ID: &str = "crawl";

/// Java's `CrawlCompat.isAvailable`: the Crawl mod is loaded.
pub fn is_available() -> bool {
    installed_mods::is_installed(MOD_ID)
}

/// Java's `CrawlCompat.original$isCrawling`, over the pose
/// facts: `pose_crawling` / `pose_swimming` are the player's
/// pose being the CRAWLING / SWIMMING pose.
pub fn original_is_crawling(
    pose_crawling: bool,
    pose_swimming: bool,
    in_water: bool,
    under_water: bool,
) -> bool {
    if pose_crawling {
        true
    } else if pose_swimming {
        !in_water && !under_water
    } else {
        false
    }
}

/// Java's `CrawlCompat.isCrawling`: the API override when one
/// is registered, else the pose test.
pub fn is_crawling(
    api_override: Option<bool>,
    pose_crawling: bool,
    pose_swimming: bool,
    in_water: bool,
    under_water: bool,
) -> bool {
    match api_override {
        Some(answer) => answer,
        None => original_is_crawling(pose_crawling, pose_swimming, in_water, under_water),
    }
}
