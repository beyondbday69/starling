//! Port of `punchy.client.api.MenuRows`: rows other mods add
//! to Punchy's settings menu, anchored after a named setting
//! or at the end of a tab.
//!
//! A `MenuRows` value (the `kinds::MENU_ROWS` registry's value
//! type) names a tab and an optional anchor setting; the Stage
//! 5 menu model calls `after` as it emits each setting row and
//! `end` when a tab finishes, and this module splices the
//! contributed rows in. Anchor ids may be bare (`"volume"`,
//! resolved inside the row's tab as `"<tab>.volume"`) or fully
//! qualified (containing a `.`), exactly as Java resolves them.
//!
//! In Java the contributed rows are a
//! `Consumer<ContentBuilder>` over the menu API's builder, and
//! the `label` callback first emits the contributor's section
//! label row (the caller passes the registry id). The port's
//! `ContentBuilder` is the Stage 5 menu model's
//! (`client::menu::api::content_builder`); rows are an
//! `Rc<dyn Fn(&mut ContentBuilder)>`. A panicking contribution
//! is dropped from the registry and logged, mirroring Java's
//! catch around the same calls.

use std::collections::HashSet;

use crate::api::punchy_api;
use crate::client::menu::api::content_builder::ContentBuilder;
use crate::config::punchy_config::PunchyConfig;

use super::kind;
use super::kinds;

/// Java's `MenuRows`: one contribution — the tab it belongs
/// to, the setting it follows (`None` = end of tab only), and
/// the rows themselves (the public API's `MenuRows` callback
/// type over the menu model's `ContentBuilder`).
#[derive(Clone)]
pub struct MenuRows {
    pub tab: String,
    pub after: Option<String>,
    pub rows: punchy_api::MenuRows,
}

impl MenuRows {
    pub fn new(tab: String, after: Option<String>, rows: punchy_api::MenuRows) -> Self {
        Self { tab, after, rows }
    }
}

/// The full setting id an anchor names: itself when it
/// contains a `.`, else `"<tab>.<after>"` (Java's inline
/// resolution, in both `after` and `end`).
fn anchor_id(rows: &MenuRows) -> Option<String> {
    let after = rows.after.as_ref()?;
    if after.contains('.') {
        Some(after.clone())
    } else {
        Some(format!("{}.{}", rows.tab, after))
    }
}

/// The label callback the menu passes in: emits the
/// contributor's label row into the tab under the registry id.
pub type LabelFn<'a> = &'a dyn Fn(&mut ContentBuilder, &str);

/// Java's `MenuRows.after(tab, settingId, label)`: splice in
/// every contribution anchored after `setting_id`, in registry
/// order.
pub fn after(tab: &mut ContentBuilder, setting_id: &str, label: LabelFn, config: &PunchyConfig) {
    if kinds::MENU_ROWS.is_empty() {
        return;
    }
    for reg in kinds::MENU_ROWS.list() {
        if anchor_id(&reg.value).as_deref() == Some(setting_id) {
            add(tab, &reg, label, config);
        }
    }
}

/// Java's `MenuRows.end(tab, tabId, rowsSeen, label)`: splice
/// in the tab's remaining contributions — those with no anchor,
/// and those whose anchor never appeared among `rows_seen`.
pub fn end(
    tab: &mut ContentBuilder,
    tab_id: &str,
    rows_seen: &HashSet<String>,
    label: LabelFn,
    config: &PunchyConfig,
) {
    if kinds::MENU_ROWS.is_empty() {
        return;
    }
    for reg in kinds::MENU_ROWS.list() {
        let rows = &reg.value;
        if rows.tab != tab_id {
            continue;
        }
        let seen = match anchor_id(rows) {
            None => false,
            Some(anchor) => rows_seen.contains(&anchor),
        };
        if !seen {
            add(tab, &reg, label, config);
        }
    }
}

/// Java's `add(tab, r, label)`: emit the label, then the rows,
/// for a contribution that counts; a failure is caught and the
/// contribution dropped by [`kind::call`](super::kind::call),
/// with Java's warning logged here first (the call helper logs
/// its own drop line, as Java's `Kind.drop` did).
fn add(
    tab: &mut ContentBuilder,
    reg: &super::reg::Reg<MenuRows>,
    label: LabelFn,
    config: &PunchyConfig,
) {
    if !reg.counts(config.built_in_mod_support_effective()) {
        return;
    }
    let id = reg.id.clone();
    let result = kind::call(&kinds::MENU_ROWS, reg, |rows| {
        label(tab, &id);
        (rows.rows)(tab);
    });
    if result.is_none() && !reg.stats.borrow().busy {
        // `kind::call` returns None for a dropped (panicking)
        // contribution and for a busy one; Java logs this line
        // only on failure. The busy case is indistinguishable
        // here, so the line is best-effort, as noted.
        log::warn!("Punchy: {id} could not add its rows to the menu");
    }
}
