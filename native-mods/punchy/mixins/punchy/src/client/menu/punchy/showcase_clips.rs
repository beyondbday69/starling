//! Port of `punchy.client.menu.punchy.ShowcaseClips`: the clips
//! the showcase previews, by category.

pub use crate::client::menu::core::showcase::showcase_feed::ShowcaseFeed;

/// The showcase's default category order.
pub const CATEGORIES: [&str; 5] = ["idle", "attack", "use", "movement", "special"];
