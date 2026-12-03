//! `WidgetCategory.java` and `ProfileFeature.java`.
//!
//! The Java mod classifies a widget by its class (`AbstractButton`, `EditBox`...).
//! Starling's menus are drawn by functions, not widget objects, so the bundle names the
//! kind of thing it just drew with a [`WidgetKind`] and [`WidgetCategory::from_kind`]
//! maps it the same way.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileFeature {
    Offset,
    Scale,
    Alpha,
    CascadeDelay,
    CascadeDirection,
    CascadePoint,
    Pivot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetCategory {
    ButtonLike,
    Text,
    Scrollable,
    ListEntry,
    Containers,
    Excluded,
    Unknown,
}

/// What the game just drew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetKind {
    Button,
    Slider,
    EditBox,
    /// A label or other string widget.
    StringWidget,
    /// A scrolling list (world list, server list, pack list...).
    SelectionList,
    /// A container screen's panel.
    ContainerScreen,
    /// The page buttons of a book: never animated.
    PageButton,
    /// A link-style text button: never animated.
    PlainTextButton,
    Other,
}

impl WidgetCategory {
    pub fn allowed_features(self) -> Vec<ProfileFeature> {
        use ProfileFeature::*;
        match self {
            WidgetCategory::ButtonLike | WidgetCategory::ListEntry => {
                vec![
                    Offset,
                    Scale,
                    Alpha,
                    CascadeDelay,
                    CascadeDirection,
                    CascadePoint,
                    Pivot,
                ]
            }
            WidgetCategory::Text | WidgetCategory::Containers => vec![Offset, Scale, Alpha, Pivot],
            WidgetCategory::Scrollable => vec![Offset, Scale, Alpha],
            WidgetCategory::Excluded | WidgetCategory::Unknown => vec![],
        }
    }

    pub fn from_kind(kind: WidgetKind) -> WidgetCategory {
        match kind {
            WidgetKind::Button | WidgetKind::Slider | WidgetKind::EditBox => {
                WidgetCategory::ButtonLike
            }
            WidgetKind::StringWidget => WidgetCategory::Text,
            WidgetKind::SelectionList => WidgetCategory::Scrollable,
            WidgetKind::ContainerScreen => WidgetCategory::Containers,
            WidgetKind::PageButton | WidgetKind::PlainTextButton => WidgetCategory::Excluded,
            WidgetKind::Other => WidgetCategory::Unknown,
        }
    }

    /// The categories that have a global profile in the config.
    pub const GLOBAL: [WidgetCategory; 5] = [
        WidgetCategory::ButtonLike,
        WidgetCategory::Text,
        WidgetCategory::Scrollable,
        WidgetCategory::ListEntry,
        WidgetCategory::Containers,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_map_to_the_java_categories() {
        assert_eq!(
            WidgetCategory::from_kind(WidgetKind::Button),
            WidgetCategory::ButtonLike
        );
        assert_eq!(
            WidgetCategory::from_kind(WidgetKind::Slider),
            WidgetCategory::ButtonLike
        );
        assert_eq!(
            WidgetCategory::from_kind(WidgetKind::EditBox),
            WidgetCategory::ButtonLike
        );
        assert_eq!(
            WidgetCategory::from_kind(WidgetKind::StringWidget),
            WidgetCategory::Text
        );
        assert_eq!(
            WidgetCategory::from_kind(WidgetKind::SelectionList),
            WidgetCategory::Scrollable
        );
        assert_eq!(
            WidgetCategory::from_kind(WidgetKind::PageButton),
            WidgetCategory::Excluded
        );
        assert_eq!(
            WidgetCategory::from_kind(WidgetKind::PlainTextButton),
            WidgetCategory::Excluded
        );
        assert_eq!(
            WidgetCategory::from_kind(WidgetKind::Other),
            WidgetCategory::Unknown
        );
    }

    #[test]
    fn excluded_and_unknown_allow_nothing() {
        assert!(WidgetCategory::Excluded.allowed_features().is_empty());
        assert!(WidgetCategory::Unknown.allowed_features().is_empty());
        assert_eq!(WidgetCategory::ButtonLike.allowed_features().len(), 7);
        assert_eq!(WidgetCategory::Scrollable.allowed_features().len(), 3);
        assert!(!WidgetCategory::Text
            .allowed_features()
            .contains(&ProfileFeature::CascadeDelay));
    }

    #[test]
    fn category_names_in_json() {
        assert_eq!(
            serde_json::to_string(&WidgetCategory::ListEntry).unwrap(),
            "\"list_entry\""
        );
        assert_eq!(
            serde_json::to_string(&WidgetCategory::ButtonLike).unwrap(),
            "\"button_like\""
        );
    }
}
