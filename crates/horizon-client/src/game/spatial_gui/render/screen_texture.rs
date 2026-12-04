//! Offscreen texture sizing & capture state (`ScreenTexture.java` / `ScreenExtractor.java`).

use crate::game::spatial_gui::config::SpatialGuiConfig;
use horizon_client::hud::HudBatch;

/// Tracks offscreen GUI capture parameters for the current frame.
#[derive(Clone, Debug, Default)]
pub struct ScreenTextureState {
    pub width: u32,
    pub height: u32,
    pub render_scale_percent: u32,
}

impl ScreenTextureState {
    pub fn prepare(&mut self, window_size: [u32; 2], cfg: &SpatialGuiConfig) {
        let scale = (cfg.render_scale_percent.clamp(25, 100) as f32) / 100.0;
        self.render_scale_percent = cfg.render_scale_percent.clamp(25, 100);
        self.width = ((window_size[0] as f32 * scale).round() as u32).max(1);
        self.height = ((window_size[1] as f32 * scale).round() as u32).max(1);
    }

    /// Creates an offscreen `HudBatch` sized to match the logical GUI dimensions of `main_hud`.
    pub fn new_offscreen_batch(&self, main_hud: &HudBatch) -> HudBatch {
        let mut batch = HudBatch::scratch([
            (main_hud.width * main_hud.scale).round().max(1.0) as u32,
            (main_hud.height * main_hud.scale).round().max(1.0) as u32,
        ]);
        batch.scale = main_hud.scale;
        batch.width = main_hud.width;
        batch.height = main_hud.height;
        batch.glint_alpha = main_hud.glint_alpha;
        batch.glint_colour = main_hud.glint_colour;
        batch.game_time = main_hud.game_time;
        batch
    }
}
