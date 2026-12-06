//! Port of `punchy.client.renderer.layer.ArmToolTuning`: per-kind
//! grip adjustments the arm layer applies — how far along the
//! grip bone each kind sits and its rest pitch. These are the
//! layer-level constants; the data-driven per-item overrides are
//! the tuning system of Stage 5.

use super::vanilla_first_person_item_layer::ToolKind;

/// Grip adjustment for one kind (Bedrock units, degrees).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GripTuning {
    pub grip_offset: f32,
    pub rest_pitch_degrees: f32,
}

impl GripTuning {
    pub const DEFAULT: Self = Self {
        grip_offset: 0.0,
        rest_pitch_degrees: 0.0,
    };
}

/// The layer's built-in grip tuning for a kind.
pub fn grip_tuning(kind: ToolKind) -> GripTuning {
    match kind {
        // Long tools sit further down the grip so the head clears
        // the fingers.
        ToolKind::Spear | ToolKind::Trident => GripTuning {
            grip_offset: -2.0,
            rest_pitch_degrees: 0.0,
        },
        ToolKind::FishingRod => GripTuning {
            grip_offset: -1.0,
            rest_pitch_degrees: 0.0,
        },
        _ => GripTuning::DEFAULT,
    }
}
