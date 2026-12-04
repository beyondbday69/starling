//! World shader effect & background blur resolution (`WorldEffectRenderer.java` + `WorldBlurRenderer.java`).

use crate::game::spatial_gui::config::{SpatialGuiConfig, WorldEffect};

/// Resolves which Starling post-effect chains should run behind the spatial screen.
pub fn requested_world_effects(cfg: &SpatialGuiConfig) -> Vec<String> {
    match cfg.world_effect {
        WorldEffect::None => Vec::new(),
        other => other
            .chain_id()
            .map(|id| vec![id.to_owned()])
            .unwrap_or_default(),
    }
}

/// Resolves the world blur radius (`menu_blur`) when `blur_world_background` is enabled.
pub fn world_blur_radius(cfg: &SpatialGuiConfig) -> Option<f32> {
    cfg.blur_world_background
        .then(|| cfg.world_blur_strength.clamp(1, 10) as f32)
}
