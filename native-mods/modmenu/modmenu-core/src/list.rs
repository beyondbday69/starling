//! `ModListWidget.java` (what it lists), `ModMenu.java` (parents, counts) and `ModListEntry`.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::{ModMenuConfig, Sorting};
use crate::info::ModInfo;
use crate::search::{search, SearchTerms};

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// A mod with no children.
    Independent(String),
    /// A mod with children; they follow it when `expanded`.
    Parent {
        id: String,
        children: usize,
        expanded: bool,
    },
    /// A child; `last` draws the tree line's corner.
    Child { id: String, last: bool },
}

impl Row {
    pub fn id(&self) -> &str {
        match self {
            Row::Independent(id) | Row::Parent { id, .. } | Row::Child { id, .. } => id,
        }
    }
}

/// The mods the menu knows, with their parent links.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub mods: Vec<ModInfo>,
}

impl Catalog {
    pub fn new(mods: Vec<ModInfo>) -> Self {
        Catalog { mods }
    }

    pub fn get(&self, id: &str) -> Option<&ModInfo> {
        self.mods.iter().find(|m| m.id == id)
    }

    /// Children by parent id. A parent that is not installed is not a parent: its children
    /// are listed on their own.
    pub fn children(&self) -> BTreeMap<&str, Vec<&ModInfo>> {
        let ids: BTreeSet<&str> = self.mods.iter().map(|m| m.id.as_str()).collect();
        let mut out: BTreeMap<&str, Vec<&ModInfo>> = BTreeMap::new();
        for m in &self.mods {
            if let Some(p) = m.parent.as_deref() {
                if ids.contains(p) && p != m.id {
                    out.entry(p).or_default().push(m);
                }
            }
        }
        out
    }

    fn is_child(&self, m: &ModInfo) -> bool {
        self.children()
            .values()
            .any(|v| v.iter().any(|c| c.id == m.id))
    }

    /// `ModMenu.getDisplayedModCount`.
    pub fn displayed_count(&self, config: &ModMenuConfig) -> usize {
        self.mods
            .iter()
            .filter(|m| {
                if !config.count_children && m.parent.is_some() {
                    return false;
                }
                if !config.count_libraries && m.is_library() {
                    return false;
                }
                config.count_hidden_mods || !(m.hidden || config.hidden_mods.contains(&m.id))
            })
            .count()
    }

    /// `(mods, libraries)` among the rows the list shows: for `Showing 3 mods and 1 library`.
    pub fn showing(&self, rows: &[Row]) -> (usize, usize) {
        let mut mods = 0;
        let mut libs = 0;
        for r in rows {
            if let Some(m) = self.get(r.id()) {
                if m.is_library() {
                    libs += 1;
                } else {
                    mods += 1;
                }
            }
        }
        (mods, libs)
    }
}

fn sort(mods: &mut Vec<&ModInfo>, sorting: Sorting) {
    match sorting {
        Sorting::Ascending => mods.sort_by_key(|m| m.translated_name.to_lowercase()),
        Sorting::Descending => {
            mods.sort_by_key(|m| std::cmp::Reverse(m.translated_name.to_lowercase()))
        }
        // Mods with an update (or a child with one) first, otherwise as listed.
        Sorting::HasUpdate => mods.sort_by_key(|m| !m.has_update),
    }
}

/// `ModListWidget.filter`: the rows for a search, with the parents in `expanded` opened.
pub fn rows(
    catalog: &Catalog,
    config: &ModMenuConfig,
    terms: &SearchTerms,
    query: &str,
    expanded: &BTreeSet<String>,
) -> Vec<Row> {
    let children = catalog.children();
    let child_update = |m: &ModInfo| {
        m.has_update
            || children
                .get(m.id.as_str())
                .is_some_and(|c| c.iter().any(|x| x.has_update))
    };
    let mut roots: Vec<&ModInfo> = catalog
        .mods
        .iter()
        .filter(|m| !catalog.is_child(m))
        .filter(|m| !m.hidden)
        .filter(|m| !config.config_mode || m.has_config)
        .collect();
    // `HAS_UPDATE` looks at a parent's children too.
    if config.sorting == Sorting::HasUpdate {
        roots.sort_by_key(|m| !child_update(m));
    } else {
        sort(&mut roots, config.sorting);
    }
    let by_parent = |id: &str| children.get(id).cloned().unwrap_or_default();
    let found = search(config, terms, query, &roots, &by_parent);

    let mut out = Vec::new();
    for m in found {
        if config.show_libraries.hide_mod(m.is_library(), m.has_config) {
            continue;
        }
        let mut kids = by_parent(&m.id);
        let visible_kids = kids
            .iter()
            .any(|c| !c.hidden && !config.show_libraries.hide_mod(c.is_library(), c.has_config));
        if kids.is_empty() || !visible_kids {
            out.push(Row::Independent(m.id.clone()));
            continue;
        }
        sort(&mut kids, config.sorting);
        let open = expanded.contains(&m.id);
        out.push(Row::Parent {
            id: m.id.clone(),
            children: kids.len(),
            expanded: open,
        });
        if open {
            let valid: Vec<&ModInfo> = search(config, terms, query, &kids, &|_| Vec::new())
                .into_iter()
                .filter(|c| !config.show_libraries.hide_mod(c.is_library(), c.has_config))
                .collect();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::{Badge, Source};

    fn m(id: &str, name: &str) -> ModInfo {
        ModInfo::new(id, name, "1.0", Source::Native)
    }

    fn ids(rows: &[Row]) -> Vec<String> {
        rows.iter().map(|r| r.id().to_owned()).collect()
    }

    fn list(cat: &Catalog, cfg: &ModMenuConfig, q: &str, open: &[&str]) -> Vec<Row> {
        let open: BTreeSet<String> = open.iter().map(|s| s.to_string()).collect();
        rows(cat, cfg, &SearchTerms::default(), q, &open)
    }

    #[test]
    fn sorted_a_to_z_then_z_to_a() {
        let cat = Catalog::new(vec![m("c", "Charlie"), m("a", "alpha"), m("b", "Bravo")]);
        let mut cfg = ModMenuConfig::default();
        assert_eq!(ids(&list(&cat, &cfg, "", &[])), ["a", "b", "c"]);
        cfg.sorting = Sorting::Descending;
        assert_eq!(ids(&list(&cat, &cfg, "", &[])), ["c", "b", "a"]);
    }

    #[test]
    fn has_update_puts_updated_mods_first_keeping_the_rest_in_order() {
        let mut b = m("b", "Bravo");
        b.has_update = true;
        let cat = Catalog::new(vec![m("a", "Alpha"), b, m("c", "Charlie")]);
        let cfg = ModMenuConfig {
            sorting: Sorting::HasUpdate,
            ..Default::default()
        };
        assert_eq!(ids(&list(&cat, &cfg, "", &[])), ["b", "a", "c"]);
    }

    #[test]
    fn a_parent_shows_its_children_only_when_expanded() {
        let mut kid1 = m("k1", "Kid One");
        kid1.parent = Some("p".into());
        let mut kid2 = m("k2", "Kid Two");
        kid2.parent = Some("p".into());
        let cat = Catalog::new(vec![m("p", "Parent"), kid2, kid1, m("z", "Zed")]);
        let cfg = ModMenuConfig::default();
        let closed = list(&cat, &cfg, "", &[]);
        assert_eq!(
            closed[0],
            Row::Parent {
                id: "p".into(),
                children: 2,
                expanded: false
            }
        );
        assert_eq!(ids(&closed), ["p", "z"]);
        let open = list(&cat, &cfg, "", &["p"]);
        assert_eq!(ids(&open), ["p", "k1", "k2", "z"]);
        assert_eq!(
            open[1],
            Row::Child {
                id: "k1".into(),
                last: false
            }
        );
        assert_eq!(
            open[2],
            Row::Child {
                id: "k2".into(),
                last: true
            }
        );
    }

    #[test]
    fn a_child_whose_parent_is_missing_stands_alone() {
        let mut k = m("k", "Kid");
        k.parent = Some("gone".into());
        let cat = Catalog::new(vec![k]);
        assert_eq!(ids(&list(&cat, &ModMenuConfig::default(), "", &[])), ["k"]);
    }

    #[test]
    fn search_finds_a_mod_through_its_child() {
        let mut kid = m("k", "Needle");
        kid.parent = Some("p".into());
        let cat = Catalog::new(vec![m("p", "Parent"), kid, m("o", "Other")]);
        let r = list(&cat, &ModMenuConfig::default(), "needle", &["p"]);
        assert_eq!(ids(&r), ["p", "k"]);
    }

    #[test]
    fn libraries_without_config_are_left_out_and_hidden_mods_too() {
        let mut lib = m("l", "Lib");
        lib.badges.insert(Badge::Library);
        let mut hidden = m("h", "Hidden");
        hidden.hidden = true;
        let cat = Catalog::new(vec![lib, hidden, m("a", "Alpha")]);
        let mut cfg = ModMenuConfig::default();
        assert_eq!(ids(&list(&cat, &cfg, "", &[])), ["a"]);
        cfg.show_libraries = crate::config::LibraryVisibility::True;
        assert_eq!(ids(&list(&cat, &cfg, "", &[])), ["a", "l"]);
    }

    #[test]
    fn config_mode_lists_only_configurable_mods() {
        let mut c = m("c", "Configurable");
        c.has_config = true;
        let cat = Catalog::new(vec![c, m("p", "Plain")]);
        let cfg = ModMenuConfig {
            config_mode: true,
            ..Default::default()
        };
        assert_eq!(ids(&list(&cat, &cfg, "", &[])), ["c"]);
    }

    #[test]
    fn displayed_count_follows_the_count_options() {
        let mut lib = m("l", "Lib");
        lib.badges.insert(Badge::Library);
        let mut kid = m("k", "Kid");
        kid.parent = Some("p".into());
        let mut hidden = m("h", "Hidden");
        hidden.hidden = true;
        let cat = Catalog::new(vec![lib, kid, hidden, m("p", "P")]);
        let mut cfg = ModMenuConfig::default();
        assert_eq!(cat.displayed_count(&cfg), 4);
        cfg.count_libraries = false;
        assert_eq!(cat.displayed_count(&cfg), 3);
        cfg.count_children = false;
        assert_eq!(cat.displayed_count(&cfg), 2);
        cfg.count_hidden_mods = false;
        assert_eq!(cat.displayed_count(&cfg), 1);
    }

    #[test]
    fn showing_counts_mods_and_libraries_apart() {
        let mut lib = m("l", "Lib");
        lib.badges.insert(Badge::Library);
        lib.has_config = true;
        let cat = Catalog::new(vec![lib, m("a", "A"), m("b", "B")]);
        let r = list(&cat, &ModMenuConfig::default(), "", &[]);
        assert_eq!(cat.showing(&r), (2, 1));
    }
}
