//! Port of `punchy.client.render.AvatarRenderStateTracker`: the
//! render-side record of what the avatar's hands held last
//! frame — the render pass's own equip edge detection (the
//! tick-side `StackDiff` sees tick changes; the renderer's
//! tracker sees the rendered stacks, which is what hand-in /
//! hand-out at render time keys on).

use crate::client::state::Hand;

/// The rendered stacks of the previous frame, by hand.
#[derive(Clone, Debug, Default)]
pub struct AvatarRenderStateTracker {
    rendered: [String; 2],
    /// Ticks (render frames) each hand's stack has been rendered.
    frames: [u32; 2],
}

impl AvatarRenderStateTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record this frame's rendered stack for a hand; returns
    /// true when it changed since last frame.
    pub fn observe(&mut self, hand: Hand, item_id: &str) -> bool {
        let index = match hand {
            Hand::Main => 0,
            Hand::Off => 1,
        };
        if self.rendered[index] == item_id {
            self.frames[index] = self.frames[index].saturating_add(1);
            false
        } else {
            self.rendered[index] = item_id.to_string();
            self.frames[index] = 0;
            true
        }
    }

    pub fn rendered(&self, hand: Hand) -> &str {
        &self.rendered[match hand {
            Hand::Main => 0,
            Hand::Off => 1,
        }]
    }
}
