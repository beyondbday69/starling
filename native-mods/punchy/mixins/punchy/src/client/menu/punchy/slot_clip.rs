//! Port of `punchy.client.menu.punchy.SlotClip`: the clip a slot
//! currently resolves to.

//! A slot's resolved clip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotClip {
    pub slot_id: String,
    pub clip_name: Option<String>,
}
