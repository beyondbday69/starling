//! Port of `punchy.client.menu.punchy.Setting`: one typed setting
//! definition — id, config field, tab, section, kind, the title and
//! description `Text`s (lang key + the Java source's fallback, as
//! Java's definitions carry them) and its range for sliders. Value
//! access lives in `punchy_settings` (Java carries getter/setter
//! lambdas on the setting; the port resolves them by field name in
//! one place).

use crate::client::menu::api::format::Format;
use crate::client::menu::api::text::Text;

/// The menu's tabs (Java's `Setting.Tab`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Pinned,
    General,
    Movement,
    Effects,
    World,
    Compat,
}

impl Tab {
    /// The tab's page id in the menu model.
    pub fn page_id(&self) -> &'static str {
        match self {
            Self::Pinned => "pinned",
            Self::General => "general",
            Self::Movement => "movement",
            Self::Effects => "effects",
            Self::World => "world",
            Self::Compat => "compat",
        }
    }

    /// The tab title's lang key.
    pub fn title_key(&self) -> String {
        format!("punchy.menu.tab.{}", self.page_id())
    }
}

/// A setting's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Toggle,
    Slider,
}

/// One setting definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub id: &'static str,
    /// The config field name (its persisted JSON key), or a virtual
    /// field for derived rows (`emptyHandVanilla`).
    pub field: &'static str,
    pub tab: Tab,
    /// The section id, or "" for Java's `null` (no section header).
    pub section: &'static str,
    pub kind: Kind,
    /// The row's title and description texts (key + Java fallback).
    pub title: Text,
    pub desc: Text,
    /// For toggles built with Java's `inverted(...)`: the row shows
    /// the negation of the stored field.
    pub inverted: bool,
    /// Slider range (min, max, step, format); None for toggles.
    pub range: Option<(f64, f64, f64, Format)>,
}

impl Setting {
    #[allow(clippy::too_many_arguments)]
    pub fn toggle(
        id: &'static str,
        field: &'static str,
        tab: Tab,
        section: &'static str,
        inverted: bool,
        title_key: &'static str,
        title_fallback: &'static str,
        desc_key: &'static str,
        desc_fallback: &'static str,
    ) -> Self {
        Self {
            id,
            field,
            tab,
            section,
            kind: Kind::Toggle,
            title: Text::t(title_key, title_fallback),
            desc: Text::t(desc_key, desc_fallback),
            inverted,
            range: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn slider(
        id: &'static str,
        field: &'static str,
        tab: Tab,
        section: &'static str,
        range: (f64, f64, f64, Format),
        title_key: &'static str,
        title_fallback: &'static str,
        desc_key: &'static str,
        desc_fallback: &'static str,
    ) -> Self {
        Self {
            id,
            field,
            tab,
            section,
            kind: Kind::Slider,
            title: Text::t(title_key, title_fallback),
            desc: Text::t(desc_key, desc_fallback),
            inverted: false,
            range: Some(range),
        }
    }
}

/// A setting's live value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettingValue {
    Bool(bool),
    Number(f64),
}
