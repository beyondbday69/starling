// User settings for the 3D inventory panel.
//
// Scope rule of this mod: the panel applies to the player inventory
// screen only (and the creative inventory, which is the same screen with
// tabs). No other screen is ever transformed.

/// Settings, with the values a fresh install starts from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Master switch for the mod.
    pub enabled: bool,
    /// Panel distance from the camera, in blocks.
    pub distance: f32,
    /// Extra pitch tilt of the panel, degrees (positive tips the top away).
    pub tilt_x_deg: f32,
    /// Extra yaw tilt of the panel, degrees (positive turns the right edge away).
    pub tilt_y_deg: f32,
    /// How strongly the panel parallaxes against the mouse/touch position,
    /// 0.0 (locked to the crosshair) to 1.0 (full drift).
    pub parallax: f32,
    /// Open/close animation length, milliseconds.
    pub open_anim_ms: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            distance: 2.2,
            tilt_x_deg: 6.0,
            tilt_y_deg: 0.0,
            parallax: 0.35,
            open_anim_ms: 140,
        }
    }
}

impl Config {
    /// Clamp every field into the range the renderer can honour, so a
    /// hand-edited config file can never push the panel off-screen or
    /// behind the camera.
    pub fn clamped(mut self) -> Self {
        self.distance = self.distance.clamp(1.2, 4.0);
        self.tilt_x_deg = self.tilt_x_deg.clamp(-30.0, 30.0);
        self.tilt_y_deg = self.tilt_y_deg.clamp(-30.0, 30.0);
        self.parallax = self.parallax.clamp(0.0, 1.0);
        self.open_anim_ms = self.open_anim_ms.min(600);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_shipped_look() {
        let c = Config::default();
        assert!(c.enabled);
        assert_eq!(c.distance, 2.2);
        assert_eq!(c.open_anim_ms, 140);
    }

    #[test]
    fn clamping_keeps_the_panel_reachable() {
        let c = Config {
            distance: 99.0,
            tilt_x_deg: -90.0,
            parallax: 4.0,
            open_anim_ms: 5000,
            ..Config::default()
        }
        .clamped();
        assert_eq!(c.distance, 4.0);
        assert_eq!(c.tilt_x_deg, -30.0);
        assert_eq!(c.parallax, 1.0);
        assert_eq!(c.open_anim_ms, 600);
    }
}
