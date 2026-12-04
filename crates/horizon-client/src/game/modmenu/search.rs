//! Search and filter matching, ported from `ModSearch.java`.

use super::config::ModMenuConfig;
use super::model::{Badge, ModInfo};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchTerms {
    pub library: String,
    pub patchwork: String,
    pub modpack: String,
    pub deprecated: String,
    pub clientside: String,
    pub configurable: String,
    pub has_update: String,
}

impl Default for SearchTerms {
    fn default() -> Self {
        Self {
            library: "api library".into(),
            patchwork: "patchwork forge fml".into(),
            modpack: "modpack pack".into(),
            deprecated: "deprecated outdated old".into(),
            clientside: "clientside gameside".into(),
            configurable: "configurations configs configures configurable options settings".into(),
            has_update: "updates version".into(),
        }
    }
}

pub fn valid_query(query: &str) -> bool {
    !query.trim().is_empty()
}

/// Scores `m` for `query` (already lower-cased): 0 excludes, 2 is a >= 3-char name/id match, 1 is
/// description, summary, author (`@author` or plain), badge keyword, configurable, or update.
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
    if let Some(author_q) = query.strip_prefix('@') {
        if !author_q.is_empty()
            && m.authors
                .iter()
                .any(|a| a.to_lowercase().contains(author_q))
        {
            return 2;
        }
        for c in children {
            let s = score(config, terms, c, &[], query);
            if s > 0 {
                return s;
            }
        }
        return 0;
    }

    if has(&m.name) || has(&m.translated_name) || has(&m.id) {
        return if query.chars().count() >= 3 { 2 } else { 1 };
    }
    let badge_hit = |term: &str, badge: Badge| term.contains(query) && m.badges.contains(&badge);
    let can_config = m.has_config && !config.hidden_configs.contains(&m.id);
    if has(&m.description)
        || has(&m.summary)
        || m.authors.iter().any(|a| has(a))
        || badge_hit(&terms.library, Badge::Library)
        || badge_hit(&terms.patchwork, Badge::Patchwork)
        || badge_hit(&terms.modpack, Badge::Modpack)
        || badge_hit(&terms.deprecated, Badge::Deprecated)
        || badge_hit(&terms.clientside, Badge::Client)
        || (terms.configurable.contains(query) && can_config)
        || (terms.has_update.contains(query) && m.has_update(config))
    {
        return 1;
    }
    for c in children {
        let s = score(config, terms, c, &[], query);
        if s > 0 {
            return s;
        }
    }
    0
}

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
    let q = query.trim().to_lowercase();
    let mut scored: Vec<(u8, &ModInfo)> = candidates
        .iter()
        .map(|m| (score(config, terms, m, &children_of(&m.id), &q), *m))
        .filter(|(s, _)| *s > 0)
        .collect();
    scored.sort_by_key(|s| std::cmp::Reverse(s.0));
    scored.into_iter().map(|(_, m)| m).collect()
}
