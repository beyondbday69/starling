//! Port of `punchy.client.api.McClipFiles`, together with the
//! clip-file discovery/merge it feeds (the loader's
//! `discoverAnimationResourceIds` / `collectAnimationResourceEntries`
//! / `loadAllWithPackVariants` in
//! `punchy.client.animation.io.PunchyAnimationLoader`): which
//! animation files exist, in which order they are read, and how
//! their clips merge into the per-clip variant maps the mix packs
//! choose from.
//!
//! ## Discovery (which files)
//!
//! Clip files are found by folder listing, never by expecting a
//! particular file: a pack that ships any
//! `assets/<ns>/animations/**.json` (the `punchy` namespace) or
//! `assets/minecraft/punchy/animations/**.json` contributes those
//! files — including packs that lack `player.animation.json`
//! entirely. [`add_other_namespaces`] is Java's `McClipFiles`
//! addition: every namespace's `punchy/animations/**.json` files
//! join the found set too. Identifiers are `(namespace, path)`
//! pairs; the found set keeps first-discovery order.
//!
//! ## Order and merge
//!
//! Inputs are abstract, one [`ClipFile`] per (file, pack) pair —
//! the integrator enumerates the pack stack into them:
//!
//! - `pack_id`: the contributing pack's id;
//! - `namespace` / `path`: the resource identifier;
//! - `text`: the file's text;
//! - `pack_priority`: the pack's priority (higher = stronger;
//!   Java derives it from the selected-pack order, built-in pack
//!   first);
//! - `stack_order`: the file's position within its pack's stack
//!   for this identifier (Java iterates the resource stack
//!   top-first).
//!
//! [`collect_entries`] sorts entries as Java does — priority
//! descending, then discovery order, then stack order, then
//! identifier. [`merge_files`] then reads each file's clips (the
//! ported loader's `read_clips`) and builds, per clip name:
//!
//! - `variants`: an ordered map option id → clip, first entry in
//!   sorted order winning per option (Java's `putIfAbsent`), where
//!   a file under the `punchy` namespace's `animations/` folder
//!   belongs to the built-in option `pack:punchy:punchy` and every
//!   other file to `option_id_from_pack_id(pack_id)`;
//! - the merged clip: the first entry in sorted order overall
//!   (highest priority wins outright — variants are alternatives
//!   for mix packs, not layers);
//! - the final per-clip map the manager holds: `punchy_default` →
//!   the merged clip first, then the variants in discovery order.
//!
//! `has_first_person` follows Java's `firstPersonAnimations`: any
//! non-empty file except the third-person set
//! (`punchy:animations/player_3_p.animation.json`) sets it.

use std::collections::{BTreeMap, HashMap};

use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::io::punchy_animation_loader::{self, DEFAULT_PACK_OPTION_ID};

/// The built-in pack's option id (files under the `punchy`
/// namespace's `animations/` folder).
pub const BUILTIN_PACK_OPTION_ID: &str = "pack:punchy:punchy";

/// One discovered clip file in one pack (see the module docs).
#[derive(Clone, Debug)]
pub struct ClipFile {
    pub pack_id: String,
    pub namespace: String,
    pub path: String,
    pub text: String,
    pub pack_priority: i32,
    pub stack_order: i32,
}

impl ClipFile {
    /// The identifier text (`namespace:path`), Java's
    /// `Identifier.toString` for these ids.
    pub fn identifier(&self) -> String {
        format!("{}:{}", self.namespace, self.path)
    }

    /// Whether this identifier is a clip file of the two primary
    /// listings (the `punchy` namespace's `animations/` folder, or
    /// `minecraft`'s `punchy/animations/` folder).
    pub fn is_primary_listing(&self) -> bool {
        (self.namespace == "punchy" && self.path.starts_with("animations/"))
            || (self.namespace == "minecraft" && self.path.starts_with("punchy/animations/"))
    }

    /// Whether this identifier belongs to the other-namespaces
    /// listing ([`add_other_namespaces`]): any namespace's
    /// `punchy/animations/` folder.
    pub fn is_other_namespace_listing(&self) -> bool {
        self.path.starts_with("punchy/animations/")
    }

    fn is_clip_json(&self) -> bool {
        self.path.ends_with(".json")
    }
}

/// Java's `McClipFiles.addOtherNamespaces`: add every identifier
/// of the other-namespaces listing (`<any ns>:punchy/animations/
/// **.json`) that is not already found. `found` is the discovery
/// map (identifier → true) in discovery order; `candidates` is the
/// resource listing of all namespaces. Failures of the listing
/// itself are the caller's to log, as in Java.
pub fn add_other_namespaces(candidates: &[(String, String)], found: &mut Vec<(String, String)>) {
    for (namespace, path) in candidates {
        if path.starts_with("punchy/animations/") && path.ends_with(".json") {
            let id = (namespace.clone(), path.clone());
            if !found.contains(&id) {
                found.push(id);
            }
        }
    }
}

/// Java's `discoverAnimationResourceIds` over abstract listings:
/// the primary listings in order (`punchy` namespace first, then
/// `minecraft`'s `punchy/animations`), each in listing order,
/// first occurrence winning. Other namespaces are the caller's
/// [`add_other_namespaces`] step, as in Java (the API class adds
/// them to the same map the loader built).
pub fn discover(candidates: &[ClipFile]) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for file in candidates {
        if file.is_primary_listing() && file.is_clip_json() {
            let id = (file.namespace.clone(), file.path.clone());
            if !found.contains(&id) {
                found.push(id);
            }
        }
    }
    found
}

/// Java's `collectAnimationResourceEntries` ordering: pack
/// priority descending, discovery order ascending, stack order
/// ascending, identifier ascending. Discovery order is the
/// identifier's position in `found` (files whose identifier was
/// never discovered sort last, in input order — Java only builds
/// entries for discovered identifiers; the integrator filters
/// first, this keeps the sort total).
pub fn collect_entries(files: &[ClipFile], found: &[(String, String)]) -> Vec<ClipFile> {
    let discovery_order = |file: &ClipFile| -> usize {
        found
            .iter()
            .position(|(ns, path)| ns == &file.namespace && path == &file.path)
            .unwrap_or(usize::MAX)
    };
    let mut entries: Vec<ClipFile> = files.to_vec();
    entries.sort_by(|a, b| {
        b.pack_priority
            .cmp(&a.pack_priority)
            .then_with(|| discovery_order(a).cmp(&discovery_order(b)))
            .then_with(|| a.stack_order.cmp(&b.stack_order))
            .then_with(|| a.identifier().cmp(&b.identifier()))
    });
    entries
}

/// Java's `optionIdForAnimationEntry`: a file under the `punchy`
/// namespace's `animations/` folder belongs to the built-in
/// option; every other file to its pack's option.
pub fn option_id_for(file: &ClipFile) -> String {
    if file.namespace == "punchy" && file.path.starts_with("animations/") {
        BUILTIN_PACK_OPTION_ID.to_string()
    } else {
        punchy_animation_loader::option_id_from_pack_id(Some(&file.pack_id))
    }
}

/// The merge result (Java's `loadAllWithPackVariants` output).
#[derive(Clone, Debug, Default)]
pub struct MergedClips {
    /// Per clip name: the option map the manager holds —
    /// `punchy_default` (the merged winner) first, then each
    /// contributing pack option in first-contribution order.
    pub by_clip: HashMap<String, Vec<(String, AnimationClip)>>,
    /// Java's `firstPersonAnimations` (see the module docs).
    pub has_first_person: bool,
}

/// Java's `loadAllWithPackVariants` over abstract files (already
/// in [`collect_entries`] order): read each file's clips and merge
/// them per clip name, as described in the module docs. A file
/// whose text does not parse contributes nothing (the loader logs
/// and continues, inside `read_clips`).
pub fn merge_files(entries: &[ClipFile]) -> MergedClips {
    let mut variants: HashMap<String, Vec<(String, AnimationClip)>> = HashMap::new();
    let mut merged: Vec<(String, AnimationClip)> = Vec::new();
    let mut has_first_person = false;
    for file in entries {
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&file.text) else {
            continue;
        };
        let clips = punchy_animation_loader::read_clips(&json, &file.pack_id);
        if clips.is_empty() {
            continue;
        }
        if !(file.namespace == "punchy" && file.path == "animations/player_3_p.animation.json") {
            has_first_person = true;
        }
        let option = option_id_for(file);
        // Deterministic per-file order (Java iterates a HashMap;
        // the merge is per clip name, so order within a file does
        // not affect the result).
        let mut names: Vec<&String> = clips.keys().collect();
        names.sort();
        for name in names {
            let clip = &clips[name];
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let options = variants.entry(name.to_string()).or_default();
            if !options.iter().any(|(existing, _)| existing == &option) {
                options.push((option.clone(), AnimationClip::copy_of(clip)));
            }
            if !merged.iter().any(|(existing, _)| existing == name) {
                merged.push((name.to_string(), AnimationClip::copy_of(clip)));
            }
        }
    }
    let mut by_clip: HashMap<String, Vec<(String, AnimationClip)>> = HashMap::new();
    for (name, winner) in merged {
        let mut options: Vec<(String, AnimationClip)> =
            vec![(DEFAULT_PACK_OPTION_ID.to_string(), winner)];
        if let Some(contributed) = variants.get(&name) {
            for (option, clip) in contributed {
                if !options.iter().any(|(existing, _)| existing == option) {
                    options.push((option.clone(), AnimationClip::copy_of(clip)));
                }
            }
        }
        by_clip.insert(name, options);
    }
    MergedClips {
        by_clip,
        has_first_person,
    }
}

/// The merged winner of one clip (its `punchy_default` entry), for
/// callers that only need the flat clip map.
pub fn flat_clips(merged: &MergedClips) -> BTreeMap<String, AnimationClip> {
    merged
        .by_clip
        .iter()
        .filter_map(|(name, options)| {
            options
                .first()
                .map(|(_, clip)| (name.clone(), AnimationClip::copy_of(clip)))
        })
        .collect()
}
