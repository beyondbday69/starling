//! Port of `punchy.client.menu.api.RowSpec`: one row of a menu page.

use super::action_style::ActionStyle;
use super::flags::Flags;
use super::format::Format;
use super::glyph::Glyph;
use super::option::Option as MenuOption;
use super::text::Text;

/// What a row does.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    Toggle,
    Slider {
        min: f64,
        max: f64,
        step: f64,
        format: Format,
    },
    Cycle {
        options: Vec<MenuOption>,
    },
    Action {
        style: ActionStyle,
    },
    Key,
    Text,
    Link,
}

/// One menu row.
#[derive(Clone, Debug, PartialEq)]
pub struct RowSpec {
    pub id: String,
    pub title: Text,
    pub description: Option<Text>,
    pub kind: RowKind,
    pub flags: Flags,
    pub glyph: Option<Glyph>,
    /// Search keywords (Java's `keywords(...)`).
    pub keywords: Vec<String>,
}

impl RowSpec {
    /// The text search matches against (title key/fallback + keywords).
    pub fn searchable(&self) -> String {
        let mut s = format!("{} {}", self.title.key, self.title.fallback);
        for k in &self.keywords {
            s.push(' ');
            s.push_str(k);
        }
        s.to_lowercase()
    }
}
