//! Port of `punchy.client.menu.api.TabSpec`: one tab (page) of the
//! menu.

use super::group_spec::GroupSpec;
use super::text::Text;

/// A menu section: a titled run of groups.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionSpec {
    pub title: Option<Text>,
    pub groups: Vec<GroupSpec>,
}

/// One tab.
#[derive(Clone, Debug, PartialEq)]
pub struct TabSpec {
    pub id: String,
    pub title: Text,
    pub subtitle: Option<Text>,
    pub icon: Option<super::glyph::Glyph>,
    pub sections: Vec<SectionSpec>,
    pub keywords: Vec<String>,
}

impl TabSpec {
    /// All rows of the tab, in display order.
    pub fn rows(&self) -> impl Iterator<Item = &super::row_spec::RowSpec> {
        self.sections
            .iter()
            .flat_map(|s| s.groups.iter())
            .flat_map(|g| g.rows.iter())
    }

    pub fn row(&self, id: &str) -> Option<&super::row_spec::RowSpec> {
        self.rows().find(|r| r.id == id)
    }
}
