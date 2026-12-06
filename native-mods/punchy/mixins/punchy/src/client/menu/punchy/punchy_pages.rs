//! Port of `punchy.client.menu.punchy.PunchyPages`: Punchy's menu
//! pages — one tab per settings tab, plus the Blacklist, Mix,
//! Custom, Profiles and Tuning pages. Rows come from the settings
//! table; text is lang keys throughout.

use super::punchy_settings::{section_title_key, settings_for_tab};
use super::setting::{Kind, Setting, Tab};
use crate::client::menu::api::format::Format;
use crate::client::menu::api::menu_builder::MenuBuilder;
use crate::client::menu::api::menu_context::MenuContext;
use crate::client::menu::api::row_spec::{RowKind, RowSpec};
use crate::client::menu::api::tab_builder::TabBuilder;
use crate::client::menu::api::text::Text;
use crate::client::menu::core::tab_icons;

/// The page builder.
pub struct PunchyPages;

impl PunchyPages {
    /// Build every Punchy tab into the menu.
    pub fn build(ctx: &mut MenuContext, builder: &mut MenuBuilder) {
        let _ = ctx;
        for tab in [
            Tab::General,
            Tab::Movement,
            Tab::Effects,
            Tab::World,
            Tab::Compat,
        ] {
            builder.tab(tab.page_id(), |t| {
                fill_settings_tab(t, tab);
            });
        }
        builder.tab("blacklist", |t| {
            t.title = Text::t("punchy.menu.tab.blacklist", "Item Blacklist");
            if let Some(icon) = tab_icons::icon_for("blacklist") {
                t.icon = Some(crate::client::menu::api::glyph::Glyph { texture: icon });
            }
            t.section(Some(Text::t(
                "punchy.menu.page.blacklist.subtitle",
                "Items Punchy leaves alone.",
            )));
        });
        builder.tab("mix", |t| {
            t.title = Text::t("punchy.menu.tab.mix", "Mix Packs");
            t.section(None);
        });
        builder.tab("profiles", |t| {
            t.title = Text::t("punchy.menu.tab.profiles", "Profiles");
            t.section(None);
        });
    }
}

/// Fill a settings tab from the settings table, grouped by section,
/// with the pinned rows first.
pub fn fill_settings_tab(tab: &mut TabBuilder, which: Tab) {
    tab.title = Text::t(&which.title_key(), which.page_id());
    if let Some(icon) = tab_icons::icon_for(which.page_id()) {
        tab.icon = Some(crate::client::menu::api::glyph::Glyph { texture: icon });
    }
    tab.subtitle = Some(Text::t(
        &format!("punchy.menu.page.{}.subtitle", which.page_id()),
        "",
    ));
    let mut current_section: Option<&str> = None;
    for setting in settings_for_tab(which) {
        if !setting.section.is_empty() && current_section != Some(setting.section) {
            current_section = Some(setting.section);
            tab.section(Some(Text::t(
                &section_title_key(setting.section),
                setting.section,
            )));
        }
        tab.row(row_for(&setting));
    }
}

/// The row spec for one setting.
pub fn row_for(setting: &Setting) -> RowSpec {
    let kind = match setting.kind {
        Kind::Toggle => RowKind::Toggle,
        Kind::Slider => {
            let (min, max, step, format) =
                setting.range.unwrap_or((0.0, 1.0, 0.1, Format::OneDecimal));
            RowKind::Slider {
                min,
                max,
                step,
                format,
            }
        }
    };
    RowSpec {
        id: setting.id.to_string(),
        title: setting.title.clone(),
        description: Some(setting.desc.clone()),
        kind,
        flags: Default::default(),
        glyph: None,
        keywords: vec![setting.field.to_string()],
    }
}
