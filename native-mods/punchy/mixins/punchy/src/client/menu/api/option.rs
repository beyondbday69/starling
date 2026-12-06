//! Port of `punchy.client.menu.api.Option`: one choice of a
//! segmented/cycle row.

use super::text::Text;

/// A selectable option: stable id + display text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Option {
    pub id: String,
    pub text: Text,
}

impl Option {
    pub fn of(id: &str, text: Text) -> Self {
        Self {
            id: id.to_string(),
            text,
        }
    }
}
