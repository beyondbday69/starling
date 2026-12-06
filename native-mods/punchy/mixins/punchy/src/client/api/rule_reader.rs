//! Port of `punchy.client.api.RuleReader`: reading the
//! `punchy_rules` rule files out of the packs and installing
//! them through `RuleFiles`.
//!
//! Seam: Java walks a `ResourceManager` itself — every pack's
//! `punchy_rules/*.json` resources, ordered by resource id
//! (a `TreeMap` over the id strings), each resource in pack
//! stack order — and parses each through a `Reader`. The port
//! takes that walk as abstract inputs: [`read`] receives
//! `(resource id, source pack id, file text)` triples, sorts
//! them by resource id exactly as Java's `TreeMap` does, parses
//! each (an unreadable file goes through
//! `RuleFiles::unreadable` with Java's `"<id> in <pack>"` source
//! name) and installs the result with the count of files read.

use super::rule_files::{self, Rule};

/// One rule resource: `(resource id, source pack id, text)`.
pub type RuleResource = (String, String, String);

/// Java's `RuleReader.read`, over abstract inputs.
pub fn read(resources: &[RuleResource]) {
    let mut sorted: Vec<&RuleResource> = resources.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut rules: Vec<std::rc::Rc<Rule>> = Vec::new();
    let mut files = 0;
    for (id, pack, text) in sorted {
        let source = format!("{id} in {pack}");
        match serde_json::from_str::<serde_json::Value>(text) {
            Ok(_) => {
                rule_files::parse(&source, text, &mut rules);
                files += 1;
            }
            Err(error) => rule_files::unreadable(&source, &error.to_string()),
        }
    }
    rule_files::install(rules, files);
}
