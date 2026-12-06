//! Port of `punchy.client.menu.mc.HeldPreview`: the held-item
//! preview in the hand editor — which model is previewed.

//! The preview selection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldPreview {
    pub item_id: String,
    pub left: bool,
}
