//! Port of `punchy.config.MixPackClip`: one clip slot of a mix pack —
//! the clip a pack contributes for a type, with its source pack id.

//! A mix-pack clip assignment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MixPackClip {
    /// The animation type this clip fills (`attack`, `inspect`, …).
    pub clip_type: String,
    /// The clip name the pack assigns to it.
    pub clip_name: String,
    /// The pack option id it came from (`punchy_default`, a pack id…).
    pub option_id: String,
}

impl MixPackClip {
    pub fn new(clip_type: &str, clip_name: &str, option_id: &str) -> Self {
        Self {
            clip_type: clip_type.to_string(),
            clip_name: clip_name.to_string(),
            option_id: option_id.to_string(),
        }
    }

    /// Whether this clip is the built-in default option's.
    pub fn is_default(&self) -> bool {
        self.option_id == super::punchy_tuning_config::MIX_DEFAULT_OPTION_ID
    }
}
