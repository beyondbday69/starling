//! Port of `punchy.client.config.LegacyConfigScreen`: the pre-menu
//! config screen, kept in Java as the fallback when the menu fails
//! to build. The port's fallback is the settings-row surface the
//! glue serves from `client::menu::punchy::punchy_settings`: the
//! Options > Mods page shows an Open-Menu row, the five tab rows
//! and the current tab's setting rows, and the HUD menu overlay
//! draws the same rows. All labels resolve through the mod's lang
//! files — nothing user-facing is hardcoded here.

use crate::client::menu::api::format::Format;
use crate::client::menu::api::text::{Lang, Text};
use crate::client::menu::punchy::punchy_settings;
use crate::client::menu::punchy::setting::{Kind, Setting, SettingValue, Tab};
use crate::config::punchy_config::PunchyConfig;

/// The legacy screen's rows for a tab: the settings rows,
/// unadorned. The pinned enable row leads the General page (Java
/// pins it above every page; the settings page has no pin strip).
pub fn fallback_rows(tab: Tab) -> Vec<Setting> {
    let mut rows = Vec::new();
    if tab == Tab::General {
        rows.extend(punchy_settings::settings_for_tab(Tab::Pinned));
    }
    rows.extend(punchy_settings::settings_for_tab(tab));
    rows
}

/// The legacy screen shows the pinned + General rows first.
pub fn first_tab() -> Tab {
    Tab::General
}

/// The tabs the settings page and the menu overlay switch between,
/// in display order (the pinned rows lead the General page, as in
/// Java's `forTab`).
pub const PAGE_TABS: [Tab; 5] = [
    Tab::General,
    Tab::Movement,
    Tab::Effects,
    Tab::World,
    Tab::Compat,
];

/// Resolve a `Text` against any lang table (the `MapLang` rule:
/// the lang value when keyed and present, else the fallback).
fn resolve(lang: &dyn Lang, text: &Text) -> String {
    if text.is_keyed() {
        if let Some(v) = lang.get(&text.key) {
            return v.to_string();
        }
    }
    text.fallback.clone()
}

/// The Open-Menu row's label (Java's open-menu keybind name,
/// `key.punchy.open_config`).
pub fn open_menu_label(lang: &dyn Lang) -> String {
    resolve(lang, &Text::t("key.punchy.open_config", "Open Punchy Menu"))
}

/// A tab row's label.
pub fn tab_label(lang: &dyn Lang, tab: Tab) -> String {
    resolve(lang, &Text::t(&tab.title_key(), tab.page_id()))
}

/// One setting row's label: `<title>: <value>`, the value from the
/// lang file (`punchy.menu.value.on/off`) or the slider's format.
pub fn row_label(lang: &dyn Lang, config: &PunchyConfig, setting: &Setting) -> String {
    let title = resolve(lang, &setting.title);
    let value = match punchy_settings::get(config, setting) {
        SettingValue::Bool(on) => resolve(
            lang,
            &Text::t(
                if on {
                    "punchy.menu.value.on"
                } else {
                    "punchy.menu.value.off"
                },
                if on { "On" } else { "Off" },
            ),
        ),
        SettingValue::Number(v) => {
            let format = setting.range.map(|r| r.3).unwrap_or(Format::OneDecimal);
            format.apply(v)
        }
    };
    format!("{title}: {value}")
}

/// The settings page's full button list for `tab`: the Open-Menu
/// row, one row per tab (the current one marked), then the tab's
/// setting rows.
pub fn settings_labels(lang: &dyn Lang, config: &PunchyConfig, tab: Tab) -> Vec<String> {
    let mut labels = vec![open_menu_label(lang)];
    for t in PAGE_TABS {
        let mut label = tab_label(lang, t);
        if t == tab {
            label = format!("[{label}]");
        }
        labels.push(label);
    }
    for setting in fallback_rows(tab) {
        labels.push(row_label(lang, config, &setting));
    }
    labels
}

/// What a settings-page click did.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsEffect {
    /// Open the HUD menu overlay.
    OpenMenu,
    /// Switch the settings page to this tab.
    SwitchTab(Tab),
    /// The config changed; the glue saves and re-applies it.
    Save(PunchyConfig),
    /// Nothing (out-of-range click).
    None,
}

/// Handle a settings-page click. The button layout matches
/// `settings_labels`: 0 = Open Menu, 1..=5 = tabs, the rest are
/// the current tab's rows. Toggles flip; sliders step forward by
/// their step, wrapping to the range minimum past the maximum
/// (a button carries no click position, so — like the sibling
/// mods' settings pages — stepping is one-directional here; the
/// overlay's mouse path steps both ways).
pub fn settings_click(config: &PunchyConfig, tab: Tab, button: usize) -> SettingsEffect {
    if button == 0 {
        return SettingsEffect::OpenMenu;
    }
    if (1..=PAGE_TABS.len()).contains(&button) {
        return SettingsEffect::SwitchTab(PAGE_TABS[button - 1]);
    }
    let rows = fallback_rows(tab);
    let Some(setting) = rows.get(button - 1 - PAGE_TABS.len()) else {
        return SettingsEffect::None;
    };
    let mut next = config.clone();
    match punchy_settings::get(&next, setting) {
        SettingValue::Bool(on) => {
            punchy_settings::set(&mut next, setting, SettingValue::Bool(!on));
        }
        SettingValue::Number(v) => {
            let (min, max, step, _) = setting.range.unwrap_or((0.0, 1.0, 0.1, Format::OneDecimal));
            let mut stepped = v + step;
            if stepped > max + 1e-9 {
                stepped = min;
            }
            punchy_settings::set(&mut next, setting, SettingValue::Number(stepped));
        }
    }
    SettingsEffect::Save(next)
}

/// Apply one overlay interaction to a setting: a toggle flips; a
/// slider steps by `dir` (+1/-1) times its step, clamped to its
/// range. Returns whether the value changed.
pub fn overlay_activate(config: &mut PunchyConfig, setting: &Setting, dir: i32) -> bool {
    match setting.kind {
        Kind::Toggle => {
            if let SettingValue::Bool(on) = punchy_settings::get(config, setting) {
                punchy_settings::set(config, setting, SettingValue::Bool(!on));
                return true;
            }
            false
        }
        Kind::Slider => {
            let Some((min, max, step, _)) = setting.range else {
                return false;
            };
            if let SettingValue::Number(v) = punchy_settings::get(config, setting) {
                let stepped = (v + dir as f64 * step).clamp(min, max);
                if (stepped - v).abs() > 1e-9 {
                    punchy_settings::set(config, setting, SettingValue::Number(stepped));
                    return true;
                }
            }
            false
        }
    }
}
