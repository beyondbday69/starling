//! Port of `punchy.client.menu.api.TabBuilder`: builds one tab —
//! title, subtitle, icon, keywords and its sections of rows.

use super::group_builder::GroupBuilder;
use super::group_spec::GroupSpec;
use super::row_spec::RowSpec;
use super::tab_spec::{SectionSpec, TabSpec};
use super::text::Text;

/// One tab's builder.
pub struct TabBuilder {
    pub id: String,
    pub title: Text,
    pub subtitle: Option<Text>,
    pub icon: Option<super::glyph::Glyph>,
    pub keywords: Vec<String>,
    pub sections: Vec<SectionSpec>,
}

impl TabBuilder {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            title: Text::plain(id),
            subtitle: None,
            icon: None,
            keywords: Vec::new(),
            sections: Vec::new(),
        }
    }

    pub fn title(mut self, title: Text) -> Self {
        self.title = title;
        self
    }

    pub fn subtitle(mut self, subtitle: Text) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    pub fn icon(mut self, icon: super::glyph::Glyph) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn keywords(mut self, keywords: &[&str]) -> Self {
        self.keywords = keywords.iter().map(|s| s.to_string()).collect();
        self
    }

    /// Open a section; rows added afterwards belong to it until the
    /// next section starts.
    pub fn section(&mut self, title: Option<Text>) {
        self.sections.push(SectionSpec {
            title,
            groups: vec![GroupSpec::default()],
        });
    }

    fn current_group(&mut self) -> &mut GroupSpec {
        if self.sections.is_empty() {
            self.section(None);
        }
        let section = self.sections.last_mut().expect("section just ensured");
        if section.groups.is_empty() {
            section.groups.push(GroupSpec::default());
        }
        section.groups.last_mut().expect("group just ensured")
    }

    pub fn row(&mut self, row: RowSpec) {
        self.current_group().rows.push(row);
    }

    pub fn group(&mut self, title: Option<Text>, build: impl FnOnce(&mut GroupBuilder)) {
        let mut builder = GroupBuilder::new(title);
        build(&mut builder);
        let group = builder.build();
        if self.sections.is_empty() {
            self.section(None);
        }
        self.sections
            .last_mut()
            .expect("section just ensured")
            .groups
            .push(group);
    }

    pub fn build(self) -> TabSpec {
        TabSpec {
            id: self.id,
            title: self.title,
            subtitle: self.subtitle,
            icon: self.icon,
            sections: self.sections,
            keywords: self.keywords,
        }
    }
}
