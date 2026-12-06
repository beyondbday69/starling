//! Port of `punchy.client.menu.mc.ShowcaseClipsImpl`: the
//! showcase clips' host implementation — the feed built from the
//! engine's loaded clip names.

use crate::client::menu::punchy::showcase_clips::ShowcaseFeed;
use crate::client::menu::punchy::showcase_source;

/// Build the feed from the loaded registries' clip names.
pub fn feed(first_person: &[String], third_person: &[String]) -> ShowcaseFeed {
    let mut names: Vec<String> = first_person.to_vec();
    names.extend(third_person.iter().cloned());
    showcase_source::feed_from(&names)
}
