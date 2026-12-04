//! Mod list row construction, sorting, parent/child grouping, and count stats.

use std::collections::BTreeSet;

use super::config::{ModMenuConfig, Sorting};
use super::model::{Catalog, ModInfo};
use super::search::{SearchTerms, search};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Independent(String),
    Parent {
        id: String,
        shown_children: usize,
        total_children: usize,
        expanded: bool,
    },
    Child {
        id: String,
        last: bool,
    },
}

impl Row {
    pub fn id(&self) -> &str {
        match self {
            Row::Independent(id) | Row::Parent { id, .. } | Row::Child { id, .. } => id,
        }
    }
}

fn sort_mods(mods: &mut [&ModInfo], sorting: Sorting, config: &ModMenuConfig) {
    match sorting {
        Sorting::Ascending => mods.sort_by_key(|m| m.translated_name.to_lowercase()),
        Sorting::Descending => {
            mods.sort_by_key(|m| std::cmp::Reverse(m.translated_name.to_lowercase()))
        }
        Sorting::HasUpdate => {
            mods.sort_by_key(|m| !(m.has_update(config) || m.child_has_update));
        }
    }
}

/// Builds the visible rows for `ModsScreen` from `catalog`, `config`, `query`, and `expanded`.
pub fn rows(
    catalog: &Catalog,
    config: &ModMenuConfig,
    terms: &SearchTerms,
    query: &str,
    expanded: &BTreeSet<String>,
) -> Vec<Row> {
    let mut roots: Vec<&ModInfo> = catalog
        .roots()
        .into_iter()
        .filter(|m| !m.hidden && !config.hidden_mods.contains(&m.id))
        .filter(|m| !config.config_mode || (m.has_config && !config.hidden_configs.contains(&m.id)))
        .collect();
    sort_mods(&mut roots, config.sorting, config);

    let by_parent = |id: &str| catalog.children_of(id);
    let found = search(config, terms, query, &roots, &by_parent);

    let mut out = Vec::new();
    for m in found {
        if config.show_libraries.hide_mod(m.is_library(), m.has_config) {
            continue;
        }
        let mut kids = by_parent(&m.id);
        let visible_kids: Vec<&ModInfo> = kids
            .iter()
            .copied()
            .filter(|c| !config.hides(c))
            .filter(|c| {
                !config.config_mode || (c.has_config && !config.hidden_configs.contains(&c.id))
            })
            .collect();

        if kids.is_empty() || visible_kids.is_empty() {
            out.push(Row::Independent(m.id.clone()));
            continue;
        }

        sort_mods(&mut kids, config.sorting, config);
        let valid: Vec<&ModInfo> = search(config, terms, query, &kids, &|_| Vec::new())
            .into_iter()
            .filter(|c| !config.hides(c))
            .filter(|c| {
                !config.config_mode || (c.has_config && !config.hidden_configs.contains(&c.id))
            })
            .collect();

        let open = expanded.contains(&m.id);
        out.push(Row::Parent {
            id: m.id.clone(),
            shown_children: valid.len(),
            total_children: visible_kids.len(),
            expanded: open,
        });
        if open {
            for (i, c) in valid.iter().enumerate() {
                out.push(Row::Child {
                    id: c.id.clone(),
                    last: i + 1 == valid.len(),
                });
            }
        }
    }
    out
}

/// Counts `(displayed_root_mods, total_root_mods, displayed_root_libs, total_root_libs)`.
pub fn root_counts(catalog: &Catalog, config: &ModMenuConfig, rows: &[Row]) -> [usize; 4] {
    let mut total_mods = 0;
    let mut total_libs = 0;
    for m in catalog.roots() {
        if m.hidden || config.hidden_mods.contains(&m.id) {
            continue;
        }
        if m.is_library() {
            if !config.show_libraries.hide_mod(true, m.has_config) {
                total_libs += 1;
            }
        } else {
            total_mods += 1;
        }
    }
    let mut shown_mods = 0;
    let mut shown_libs = 0;
    for r in rows {
        if matches!(r, Row::Child { .. }) {
            continue;
        }
        if let Some(m) = catalog.get(r.id()) {
            if m.is_library() {
                shown_libs += 1;
            } else {
                shown_mods += 1;
            }
        }
    }
    [shown_mods, total_mods, shown_libs, total_libs]
}
