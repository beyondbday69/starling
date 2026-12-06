//! Port of `punchy.client.glow.GlowTypes`: the shared types of
//! the glow package — the shading verdict for a face (lit
//! normally, fullbright, additive…) and the hand-overlay kinds
//! the package draws (the burn/freeze/mud/sweat hand overlays
//! whose textures ship in the mod's assets).

/// The shading verdict for an item/texture pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shading {
    /// Faces are directionally shaded (default true).
    pub shading: bool,
    /// Faces render at full brightness.
    pub fullbright: bool,
    /// The glow pass blends additively.
    pub additive: bool,
    /// The glow pass tests depth.
    pub depth_test: bool,
}

impl Default for Shading {
    fn default() -> Self {
        Self {
            shading: true,
            fullbright: false,
            additive: false,
            depth_test: false,
        }
    }
}

/// A hand overlay: the texture set drawn over the hand for a
/// player condition (the `textures/misc/arm_*` assets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandOverlay {
    Burn,
    Freeze,
    Mud,
    Sweat,
}

impl HandOverlay {
    /// The overlay's texture stages (the asset files, in order):
    /// freeze/mud build up over stages, sweat has four, burn is
    /// a single overlay (plus its legacy variant).
    pub fn stage_textures(self) -> &'static [&'static str] {
        match self {
            HandOverlay::Burn => &["arm_burn_hand_overlay"],
            HandOverlay::Freeze => &["arm_freeze_tip_1", "arm_freeze_tip_2", "arm_freeze_tip_3"],
            HandOverlay::Mud => &["arm_mud_tip_1", "arm_mud_tip_2", "arm_mud_tip_3"],
            HandOverlay::Sweat => &[
                "arm_sweat_tip_1",
                "arm_sweat_tip_2",
                "arm_sweat_tip_3",
                "arm_sweat_tip_4",
            ],
        }
    }

    /// The stage for an intensity (0..=1): stages fill in order,
    /// the last stage at full intensity; 0 shows nothing.
    pub fn stage_for(self, intensity: f32) -> Option<usize> {
        if intensity <= 0.0 {
            return None;
        }
        let stages = self.stage_textures().len();
        let stage = (intensity * stages as f32).ceil() as usize;
        Some(stage.clamp(1, stages) - 1)
    }
}

/// Which overlays a player's condition asks for: burning shows
/// the burn overlay, freezing the freeze tips, being in mud the
/// mud tips, and heat/exertion the sweat tips (the conditions
/// the snapshot's environment fields carry; intensities are the
/// caller's, from the same state).
pub fn overlays_for(
    on_fire: bool,
    freezing: bool,
    in_mud: bool,
    sweating: bool,
) -> Vec<HandOverlay> {
    let mut overlays = Vec::new();
    if on_fire {
        overlays.push(HandOverlay::Burn);
    }
    if freezing {
        overlays.push(HandOverlay::Freeze);
    }
    if in_mud {
        overlays.push(HandOverlay::Mud);
    }
    if sweating {
        overlays.push(HandOverlay::Sweat);
    }
    overlays
}
