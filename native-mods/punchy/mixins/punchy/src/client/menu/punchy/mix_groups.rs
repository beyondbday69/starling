//! Port of `punchy.client.menu.punchy.MixGroups`: grouping of the
//! Mix page's slots (by entry family).

//! The group a slot belongs to, by its id's prefix.
pub fn group_of(slot_id: &str) -> &str {
    match slot_id.split(':').next() {
        Some("item") => "items",
        Some("hand") => "hands",
        _ => "general",
    }
}
