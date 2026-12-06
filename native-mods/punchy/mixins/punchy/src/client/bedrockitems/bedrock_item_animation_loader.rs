//! Port of `punchy.client.bedrockitems.BedrockItemAnimationLoader`:
//! loads the animation files Bedrock item definitions reference.
//! Item animation files are the same Bedrock format the Stage 1
//! loaders read, so this loader is the first-person loader applied
//! per file, keeping each file's clips together under its resource
//! id (Java keeps item clips apart from the player clip registry —
//! names like `punchy_cake_item_idle` only exist per item).

use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::io::punchy_animation_loader;
use std::collections::HashMap;

/// Clips by resource id, then by clip name.
#[derive(Clone, Debug, Default)]
pub struct BedrockItemAnimationLoader {
    clips: HashMap<String, HashMap<String, AnimationClip>>,
}

impl BedrockItemAnimationLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load one animation file; returns how many clips it carried.
    pub fn load(&mut self, resource: &str, text: &str) -> usize {
        let clips = punchy_animation_loader::load_all_from_str(text);
        let count = clips.len();
        self.clips.insert(resource.to_string(), clips);
        count
    }

    /// One clip of one loaded file.
    pub fn clip(&self, resource: &str, name: &str) -> Option<&AnimationClip> {
        self.clips.get(resource)?.get(name)
    }

    /// Any loaded file's clip by name (the definition's
    /// `modelPartsAnimation` names are unique across its files).
    pub fn clip_anywhere(&self, name: &str) -> Option<&AnimationClip> {
        self.clips.values().find_map(|clips| clips.get(name))
    }

    pub fn clear(&mut self) {
        self.clips.clear();
    }
}
