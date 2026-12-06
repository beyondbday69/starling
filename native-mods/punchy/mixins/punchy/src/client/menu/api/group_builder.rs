//! Port of `punchy.client.menu.api.GroupBuilder`: builds a row group.

use super::group_spec::GroupSpec;
use super::row_builder::RowBuilder;
use super::row_spec::RowSpec;
use super::text::Text;

/// A group's builder.
pub struct GroupBuilder {
    title: Option<Text>,
    rows: Vec<RowSpec>,
}

impl GroupBuilder {
    pub fn new(title: Option<Text>) -> Self {
        Self {
            title,
            rows: Vec::new(),
        }
    }

    pub fn row(&mut self, build: impl FnOnce(&mut RowBuilder)) {
        let mut builder = RowBuilder::default();
        build(&mut builder);
        self.rows.push(builder.build());
    }

    pub fn add(&mut self, row: RowSpec) {
        self.rows.push(row);
    }

    pub fn build(self) -> GroupSpec {
        GroupSpec {
            title: self.title,
            rows: self.rows,
        }
    }
}
