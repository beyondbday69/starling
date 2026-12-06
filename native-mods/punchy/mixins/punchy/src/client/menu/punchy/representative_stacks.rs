//! Port of `punchy.client.menu.punchy.RepresentativeStacks`: the
//! representative item of a tuning group (the first item, used for
//! the group's icon/preview).

/// The representative item id of a group (its first entry).
pub fn representative(items: &[String]) -> Option<&str> {
    items.first().map(String::as_str)
}
