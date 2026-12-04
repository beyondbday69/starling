//! Quick profile picker overlay (`ProfilePicker.java`), toggled via `` ` `` while a screen is open.

use crate::game::spatial_gui::config::SpatialGuiConfig;
use crate::game::spatial_gui::lang;
use crate::game::spatial_gui::profiles::ConfigManager;
use horizon_client::hud::{HudAtlas, HudBatch, rgba};
use winit::keyboard::KeyCode;

/// Overlay for switching the active screen's assigned profile with number keys 1-9 or clicks.
#[derive(Clone, Debug, Default)]
pub struct ProfilePicker {
    pub open: bool,
}

impl ProfilePicker {
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn handle_key(
        &mut self,
        key: KeyCode,
        screen_id: &str,
        mgr: &mut ConfigManager,
        game_dir: &std::path::Path,
    ) -> bool {
        if !self.open {
            return false;
        }
        if key == KeyCode::Escape {
            self.open = false;
            return true;
        }
        let digit = match key {
            KeyCode::Digit1 => Some(0),
            KeyCode::Digit2 => Some(1),
            KeyCode::Digit3 => Some(2),
            KeyCode::Digit4 => Some(3),
            KeyCode::Digit5 => Some(4),
            KeyCode::Digit6 => Some(5),
            KeyCode::Digit7 => Some(6),
            KeyCode::Digit8 => Some(7),
            KeyCode::Digit9 => Some(8),
            _ => None,
        };
        if let Some(slot) = digit {
            let names = mgr.profiles.names();
            if let Some(name) = names.get(slot) {
                let assigned = if mgr.profiles.linked() == Some(name.as_str()) {
                    None
                } else {
                    Some(name.as_str())
                };
                mgr.profiles.set_screen_profile(screen_id, assigned);
                mgr.save_profiles(game_dir);
                self.open = false;
                return true;
            }
        }
        false
    }

    pub fn draw(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        screen_id: &str,
        mgr: &ConfigManager,
        _cfg: &SpatialGuiConfig,
    ) {
        if !self.open {
            return;
        }
        let names = mgr.profiles.names();
        let active_name = mgr.profiles.resolve_profile_name(screen_id);
        let row_h = 14.0f32;
        let pad = 8.0f32;
        let w = 220.0f32;
        let h = pad * 2.0 + 14.0 + (names.len() as f32) * row_h + 14.0;
        let x = ((batch.width - w) * 0.5).round();
        let y = ((batch.height - h) * 0.5).round();

        batch.fill(
            atlas,
            x - 2.0,
            y - 2.0,
            w + 4.0,
            h + 4.0,
            rgba(90, 180, 255, 220),
        );
        batch.fill(atlas, x, y, w, h, rgba(16, 18, 24, 235));

        let title = lang::tr("spatial-gui.profile_picker.title");
        batch.text(atlas, &title, x + pad, y + pad, 0xFFFF_FFFF, true);

        let mut ry = y + pad + 14.0;
        for (idx, name) in names.iter().enumerate() {
            let selected = active_name == Some(name.as_str());
            if selected {
                batch.fill(
                    atlas,
                    x + 4.0,
                    ry - 1.0,
                    w - 8.0,
                    row_h - 1.0,
                    rgba(60, 120, 200, 140),
                );
            }
            let prefix = if mgr.profiles.linked() == Some(name.as_str()) {
                "★ "
            } else {
                ""
            };
            let line = format!("({}) {}{}", idx + 1, prefix, name);
            let col = if selected { 0xFFFF_D860 } else { 0xFFE0_E0E0 };
            batch.text(atlas, &line, x + pad, ry + 2.0, col, true);
            ry += row_h;
        }

        let hint = lang::tr("spatial-gui.profile_picker.hint");
        batch.text(atlas, &hint, x + pad, ry + 3.0, 0xFF9A_A4B2, true);
    }
}
