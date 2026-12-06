//! Port of `punchy.client.render.OutlinePackBypassCache`: a
//! cache of which resource packs ship the powder-snow outline
//! texture Punchy must not override — packs that provide their
//! own `textures/misc/powder_snow_outline.png` bypass Punchy's,
//! and the answer is cached per pack set so the check runs once
//! per reload, not per frame.

use std::collections::HashSet;

/// The bypass cache: pack ids whose outline texture wins.
#[derive(Clone, Debug, Default)]
pub struct OutlinePackBypassCache {
    bypassing: HashSet<String>,
    computed_for: u64,
}

impl OutlinePackBypassCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Recompute for a pack-set generation: `packs` are
    /// (pack id, provides outline texture) in load order.
    pub fn recompute(&mut self, generation: u64, packs: &[(String, bool)]) {
        self.computed_for = generation;
        self.bypassing = packs
            .iter()
            .filter(|(_, provides)| *provides)
            .map(|(id, _)| id.clone())
            .collect();
    }

    /// Whether any active pack bypasses Punchy's outline (the
    /// cache is only valid for its computed generation).
    pub fn any_bypass(&self, generation: u64) -> bool {
        generation == self.computed_for && !self.bypassing.is_empty()
    }
}
