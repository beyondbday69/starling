//! `ModSearch.java`.

use crate::config::ModMenuConfig;
use crate::info::{Badge, ModInfo};

/// The words the search also matches a badge or state by (`modmenu.searchTerms.*`), in the
/// player's language.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchTerms {
    pub library: String,
    pub modpack: String,
    pub deprecated: String,
    pub clientside: String,
    pub configurable: String,
    pub has_update: String,
}

impl Default for SearchTerms {
    fn default() -> Self {
        SearchTerms {
            library: "api library".into(),
            modpack: "modpack pack".into(),
            deprecated: "deprecated outdated old".into(),
            clientside: "clientside gameside".into(),
            configurable: "configurations configs configures configurable options settings".into(),
            has_update: "updates version".into(),
        }
    }
}

pub fn valid_query(query: &str) -> bool {
    !query.is_empty()
}

/// The score of `m` for `query` (already lower case): 0 leaves it out, 2 is a name or id
/// match of three letters or more, 1 anything else. `children` are the mod's children: a
/// parent passes when one of them does.
pub fn score(
    config: &ModMenuConfig,
    terms: &SearchTerms,
    m: &ModInfo,
    children: &[&ModInfo],
    query: &str,
) -> u8 {
    if config.hides(m) {
        return 0;
    }
    let has = |s: &str| s.to_lowercase().contains(query);
    if has(&m.name) || has(&m.translated_name) || has(&m.id) {
        return if query.chars().count() >= 3 { 2 } else { 1 };
    }
    let lib = |terms: &str, badge: Badge| terms.contains(query) && m.badges.contains(&badge);
    if has(&m.description)
        || has(&m.summary)
        || m.authors.iter().any(|a| has(a))
        || lib(&terms.library, Badge::Library)
        || lib(&terms.modpack, Badge::Modpack)
        || lib(&terms.deprecated, Badge::Deprecated)
        || lib(&terms.clientside, Badge::Client)
        || (terms.configurable.contains(query) && m.has_config)
        || (terms.has_update.contains(query) && m.has_update)
    {
        return 1;
    }
    // A parent passes when a child does.
    for c in children {
        let s = score(config, terms, c, &[], query);
        if s > 0 {
            return s;
        }
    }
    0
}

/// `ModSearch.search`: the candidates that pass, best match first (equal scores keep their
/// order). An empty query keeps everything.
pub fn search<'a>(
    config: &ModMenuConfig,
    terms: &SearchTerms,
    query: &str,
    candidates: &[&'a ModInfo],
    children_of: &dyn Fn(&str) -> Vec<&'a ModInfo>,
) -> Vec<&'a ModInfo> {
    if !valid_query(query) {
        return candidates.to_vec();
    }
    let q = query.to_lowercase();
    let mut scored: Vec<(u8, &ModInfo)> = candidates
        .iter()
        .map(|m| (score(config, terms, m, &children_of(&m.id), &q), *m))
        .filter(|(s, _)| *s > 0)
        .collect();
    scored.sort_by_key(|s| std::cmp::Reverse(s.0)); // stable
    scored.into_iter().map(|(_, m)| m).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::Source;

    fn m(id: &str, name: &str) -> ModInfo {
        ModInfo::new(id, name, "1.0", Source::Native)
    }

    #[test]
    fn name_matches_outrank_description_matches() {
        let cfg = ModMenuConfig::default();
        let t = SearchTerms::default();
        let mut by_desc = m("a", "Alpha");
        by_desc.description = "makes zoom nicer".into();
        let by_name = m("b", "Zoomer");
        let all = [&by_desc, &by_name];
        let r = search(&cfg, &t, "zoom", &all, &|_: &str| Vec::new());
        assert_eq!(
            r.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
    }

    #[test]
    fn short_queries_score_one() {
        let cfg = ModMenuConfig::default();
        let t = SearchTerms::default();
        assert_eq!(score(&cfg, &t, &m("a", "Alpha"), &[], "al"), 1);
        assert_eq!(score(&cfg, &t, &m("a", "Alpha"), &[], "alp"), 2);
        assert_eq!(score(&cfg, &t, &m("a", "Alpha"), &[], "zzz"), 0);
    }

    #[test]
    fn badges_match_their_search_words() {
        let cfg = ModMenuConfig::default();
        let t = SearchTerms::default();
        let mut lib = m("a", "Alpha");
        lib.badges.insert(Badge::Library);
        lib.has_config = true; // shown with config
        assert_eq!(score(&cfg, &t, &lib, &[], "api"), 1);
        let mut up = m("b", "Beta");
        up.has_update = true;
        assert_eq!(score(&cfg, &t, &up, &[], "updates"), 1);
        assert_eq!(score(&cfg, &t, &m("c", "Gamma"), &[], "updates"), 0);
    }

    #[test]
    fn authors_are_searched_case_insensitively() {
        let cfg = ModMenuConfig::default();
        let t = SearchTerms::default();
        let mut a = m("a", "Alpha");
        a.authors.push("Weyne1".into());
        assert_eq!(score(&cfg, &t, &a, &[], "weyne"), 1);
    }

    #[test]
    fn a_parent_passes_when_a_child_does() {
        let cfg = ModMenuConfig::default();
        let t = SearchTerms::default();
        let parent = m("p", "Parent");
        let child = m("c", "Needle");
        assert_eq!(score(&cfg, &t, &parent, &[&child], "needle"), 2);
        assert_eq!(score(&cfg, &t, &parent, &[], "needle"), 0);
    }

    #[test]
    fn hidden_libraries_never_match() {
        let cfg = ModMenuConfig::default(); // libraries only with a config
        let t = SearchTerms::default();
        let mut lib = m("a", "Alpha");
        lib.badges.insert(Badge::Library);
        assert_eq!(score(&cfg, &t, &lib, &[], "alpha"), 0);
    }

    #[test]
    fn an_empty_query_keeps_everything_in_order() {
        let cfg = ModMenuConfig::default();
        let t = SearchTerms::default();
        let (a, b) = (m("a", "A"), m("b", "B"));
        let r = search(&cfg, &t, "", &[&b, &a], &|_: &str| Vec::new());
        assert_eq!(r[0].id, "b");
    }
}
