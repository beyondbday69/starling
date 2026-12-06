//! Port of `punchy.client.menu.punchy.GroupHeaderRow`: a group
//! header row in a list page.

use crate::client::menu::api::text::Text;

/// A group header.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupHeaderRow {
    pub title: Text,
}
