//! Port of `punchy.client.menu.api.GroupSpec`: a titled group of
//! rows inside a tab section.

use super::row_spec::RowSpec;
use super::text::Text;

/// A group of rows under one heading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupSpec {
    pub title: Option<Text>,
    pub rows: Vec<RowSpec>,
}
