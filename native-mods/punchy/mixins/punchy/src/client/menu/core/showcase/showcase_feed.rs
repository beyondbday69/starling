//! Port of `punchy.client.menu.core.showcase.ShowcaseFeed`: the
//! feed of clips the showcase can preview (clip names by category).

use std::collections::BTreeMap;

/// Clips by category (`idle`, `attack`, …).
pub type ShowcaseFeed = BTreeMap<String, Vec<String>>;

/// Whether the feed has any clip at all.
pub fn is_empty(feed: &ShowcaseFeed) -> bool {
    feed.values().all(|clips| clips.is_empty())
}
