//! Port of `punchy.client.renderer.layer.ArmMeshTuning`: the arm
//! mesh adjustments the layer applies over the geo arm — the
//! slim/wide arm width and the arm's rest offset in the hand
//! pass. Values are the geo model's own (the arm bones' cubes are
//! 4 units wide, 3 for slim skins), surfaced here because the
//! tuning table is where Java reads them from.

/// Arm mesh tuning for one skin type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmMeshTuning {
    /// Arm cube width in Bedrock units (4 wide, 3 slim).
    pub arm_width: f32,
    /// Whether the skin is the slim model.
    pub slim: bool,
}

impl ArmMeshTuning {
    pub fn for_skin(slim: bool) -> Self {
        Self {
            arm_width: if slim { 3.0 } else { 4.0 },
            slim,
        }
    }

    /// The arm's inset from the bone's centre line, in units: the
    /// slim arm sits half a unit in from the wide arm's face.
    pub fn inset(&self) -> f32 {
        (4.0 - self.arm_width) / 2.0
    }
}

impl Default for ArmMeshTuning {
    fn default() -> Self {
        Self::for_skin(false)
    }
}
