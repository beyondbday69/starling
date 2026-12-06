//! Port of `punchy.client.fixes.ScreenSlot`: the selected-slot
//! tracking the hand pass uses to spot a hotbar switch even
//! when the held item id doesn't change (two stacks of the same
//! item in different slots still re-play hand-in in Java when
//! the `switch stops` fix is off — see `switch_stops`).

/// The last seen selected slot, and whether it changed.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenSlot {
    slot: Option<u8>,
}

impl ScreenSlot {
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe the selected slot; true when it changed.
    pub fn observe(&mut self, slot: u8) -> bool {
        let changed = self.slot != Some(slot);
        self.slot = Some(slot);
        changed
    }
}
