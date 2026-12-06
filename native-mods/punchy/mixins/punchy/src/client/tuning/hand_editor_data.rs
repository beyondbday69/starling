//! Port of `punchy.client.tuning.HandEditorData`: the hand editor's
//! working data — the per-arm/per-item pose shifts being edited, and
//! which target is selected.

use super::pose_shift::PoseShift;
use std::collections::BTreeMap;

/// Which thing the editor is adjusting (Java's editor targets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorTarget {
    #[default]
    ArmRight,
    ArmLeft,
    ItemRight,
    ItemLeft,
}

/// The editor's session data.
#[derive(Clone, Debug, Default)]
pub struct HandEditorData {
    pub target: EditorTarget,
    /// Shifts keyed by target name (`arm_right`, `item_left`, …) and
    /// then by item/group key (`global` for the base pose).
    pub shifts: BTreeMap<String, BTreeMap<String, PoseShift>>,
    /// True while the editor adjusts rotation instead of position.
    pub rotation_mode: bool,
    /// The selected axis (0=x, 1=y, 2=z).
    pub axis: usize,
}

impl HandEditorData {
    pub fn target_key(target: EditorTarget) -> &'static str {
        match target {
            EditorTarget::ArmRight => "arm_right",
            EditorTarget::ArmLeft => "arm_left",
            EditorTarget::ItemRight => "item_right",
            EditorTarget::ItemLeft => "item_left",
        }
    }

    pub fn shift_mut(&mut self, item_key: &str) -> &mut PoseShift {
        self.shifts
            .entry(Self::target_key(self.target).to_string())
            .or_default()
            .entry(item_key.to_string())
            .or_default()
    }

    pub fn reset(&mut self, item_key: &str) {
        if let Some(by_item) = self.shifts.get_mut(Self::target_key(self.target)) {
            by_item.remove(item_key);
        }
    }
}
