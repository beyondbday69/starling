//! Port of `punchy.client.fixes.CompatScan`: scanning the
//! loaded mod set for known conflicts — Java checks for mods
//! that also replace the hand render (First Person Model,
//! NotEnoughAnimations…) and downgrades its own hand pass
//! accordingly. In the port the scan runs over the host's mod
//! id list, which the glue supplies.

/// A known-conflicting mod id and what Punchy gives up for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompatConflict {
    /// Another first-person model mod: Punchy yields the arm
    /// pass (items still pose).
    FirstPersonModel,
    /// A hand-animation mod: Punchy yields hand-in/out clips.
    HandAnimations,
}

/// Scan mod ids for conflicts, in the order Java reports them.
pub fn scan(mod_ids: &[String]) -> Vec<(String, CompatConflict)> {
    let mut conflicts = Vec::new();
    for id in mod_ids {
        let conflict = match id.as_str() {
            "firstperson" | "firstpersonmodel" => Some(CompatConflict::FirstPersonModel),
            "notenoughanimations" => Some(CompatConflict::HandAnimations),
            _ => None,
        };
        if let Some(conflict) = conflict {
            conflicts.push((id.clone(), conflict));
        }
    }
    conflicts
}
