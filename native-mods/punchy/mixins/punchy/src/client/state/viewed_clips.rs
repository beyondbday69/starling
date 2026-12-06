//! Port of `punchy.client.state.ViewedClips`: the set of clip names the
//! player has already seen play, which the variation logic uses to
//! avoid immediate repeats.

use std::collections::HashSet;

/// Clip names viewed at least once this session.
#[derive(Clone, Debug, Default)]
pub struct ViewedClips {
    seen: HashSet<String>,
}

impl ViewedClips {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_viewed(&mut self, clip_name: &str) {
        self.seen.insert(clip_name.to_string());
    }

    pub fn has_viewed(&self, clip_name: &str) -> bool {
        self.seen.contains(clip_name)
    }

    /// Pick the first candidate not yet viewed; when all were viewed,
    /// take the first candidate (and the caller re-marks it).
    pub fn first_unviewed<'a>(&self, candidates: &[&'a str]) -> Option<&'a str> {
        candidates
            .iter()
            .find(|name| !self.has_viewed(name))
            .copied()
            .or_else(|| candidates.first().copied())
    }

    pub fn clear(&mut self) {
        self.seen.clear();
    }
}
