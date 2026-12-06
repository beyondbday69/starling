//! Port of `punchy.client.render.ArmCapture`: capturing the
//! arm's vanilla pose at the moment the hand pass begins, so a
//! pose can blend back to it and the equip/swing the host is
//! already applying is not double-applied. The capture is the
//! vanilla pose parameters of one hand for one frame.

/// One hand's vanilla pose parameters at capture time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmCapture {
    /// The host's swing progress for this hand (0 when it is not
    /// the swinging hand).
    pub swing: f32,
    /// The equip (inverse arm height) displacement.
    pub equip: f32,
    /// Partial ticks of the frame.
    pub partial: f32,
}

impl ArmCapture {
    pub fn new(swing: f32, equip: f32, partial: f32) -> Self {
        Self {
            swing,
            equip,
            partial,
        }
    }

    /// Whether vanilla is mid-swing on this hand (Punchy's clips
    /// own the swing while a clip plays; the capture tells the
    /// pose pass when the host swing must be suppressed — see
    /// `UseAnimationSuppressor`).
    pub fn swinging(&self) -> bool {
        self.swing > 0.0 && self.swing < 1.0
    }
}
