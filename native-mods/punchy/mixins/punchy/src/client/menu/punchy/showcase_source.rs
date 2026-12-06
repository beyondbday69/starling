//! Port of `punchy.client.menu.punchy.ShowcaseSource`: where the
//! showcase gets its clips — the loaded registries, grouped into
//! the feed's categories.

use super::showcase_clips::ShowcaseFeed;

/// Build the feed from clip names (grouped by the name's family
/// prefix, Java's grouping rule of thumb).
pub fn feed_from(clip_names: &[String]) -> ShowcaseFeed {
    let mut feed = ShowcaseFeed::new();
    for name in clip_names {
        let category = if name.contains("attack") || name.contains("swing") {
            "attack"
        } else if name.contains("use") || name.contains("eat") || name.contains("drink") {
            "use"
        } else if name.contains("walk") || name.contains("sprint") || name.contains("swim") {
            "movement"
        } else if name.contains("idle") {
            "idle"
        } else {
            "special"
        };
        feed.entry(category.to_string())
            .or_default()
            .push(name.clone());
    }
    for clips in feed.values_mut() {
        clips.sort();
    }
    feed
}
