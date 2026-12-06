//! Port of `punchy.client.glow.GlowFaceSplit`: splitting a
//! model's faces into the normal pass and the glow pass — the
//! item renderer submits faces twice (once lit, once glowing)
//! only for the glowing subset, so the split runs per face with
//! `GlowFaces`' verdict and keeps face order inside each pass.

use super::glow_faces::face_glows;
use super::glow_rules::GlowRules;

/// A face list split into (normal, glow) index lists.
#[derive(Clone, Debug, Default)]
pub struct FaceSplit {
    pub normal: Vec<usize>,
    pub glow: Vec<usize>,
}

/// Split `face_count` faces whose textures are `face_textures`.
pub fn split_faces(rules: &GlowRules, item_id: &str, face_textures: &[String]) -> FaceSplit {
    let mut split = FaceSplit::default();
    for (index, texture) in face_textures.iter().enumerate() {
        if face_glows(rules, item_id, texture) {
            split.glow.push(index);
        } else {
            split.normal.push(index);
        }
    }
    split
}
