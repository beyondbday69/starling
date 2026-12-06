//! Port of `punchy.client.menu.core.showcase.ItemPlacement`: an
//! item's placement in the preview (offset/rotation/scale).

//! An item placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemPlacement {
    pub offset: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub scale: f32,
}

impl Default for ItemPlacement {
    fn default() -> Self {
        Self {
            offset: [0.0; 3],
            rotation_degrees: [0.0; 3],
            scale: 1.0,
        }
    }
}
