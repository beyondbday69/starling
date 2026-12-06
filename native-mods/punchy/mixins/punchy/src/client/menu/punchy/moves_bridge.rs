//! Port of `punchy.client.menu.punchy.MovesBridge`: the bridge
//! between the menu's moves rows and the keyframe locomotion
//! machine's families.

//! Whether a clip name belongs to a moves family.
pub fn is_moves_clip(clip: &str) -> bool {
    super::moves_api::MOVE_FAMILIES
        .iter()
        .any(|family| clip.starts_with(family))
}
