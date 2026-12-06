//! Port of `punchy.client.menu.api.RowBuilder`: builds one row.

use super::action_style::ActionStyle;
use super::flags::Flags;
use super::format::Format;
use super::option::Option as MenuOption;
use super::row_spec::{RowKind, RowSpec};
use super::text::Text;

/// One row's builder.
#[derive(Default)]
pub struct RowBuilder {
    id: String,
    title: Option<Text>,
    description: Option<Text>,
    kind: RowKind,
    flags: Flags,
    keywords: Vec<String>,
}

impl Default for RowKind {
    fn default() -> Self {
        RowKind::Text
    }
}

impl RowBuilder {
    pub fn id(mut self, id: &str) -> Self {
        self.id = id.to_string();
        self
    }

    pub fn title(mut self, title: Text) -> Self {
        self.title = Some(title);
        self
    }

    pub fn description(mut self, description: Text) -> Self {
        self.description = Some(description);
        self
    }

    pub fn toggle(mut self) -> Self {
        self.kind = RowKind::Toggle;
        self
    }

    pub fn slider(mut self, min: f64, max: f64, step: f64, format: Format) -> Self {
        self.kind = RowKind::Slider {
            min,
            max,
            step,
            format,
        };
        self
    }

    pub fn cycle(mut self, options: Vec<MenuOption>) -> Self {
        self.kind = RowKind::Cycle { options };
        self
    }

    pub fn action(mut self, style: ActionStyle) -> Self {
        self.kind = RowKind::Action { style };
        self
    }

    pub fn key(mut self) -> Self {
        self.kind = RowKind::Key;
        self
    }

    pub fn keywords(mut self, keywords: &[&str]) -> Self {
        self.keywords = keywords.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn build(self) -> RowSpec {
        RowSpec {
            id: self.id,
            title: self.title.unwrap_or_default_text(),
            description: self.description,
            kind: self.kind,
            flags: self.flags,
            glyph: None,
            keywords: self.keywords,
        }
    }
}

trait UnwrapText {
    fn unwrap_or_default_text(self) -> Text;
}

impl UnwrapText for Option<Text> {
    fn unwrap_or_default_text(self) -> Text {
        self.unwrap_or_else(|| Text::plain(""))
    }
}
