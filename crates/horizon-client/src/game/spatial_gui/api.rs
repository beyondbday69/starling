//! Public read-only query API (`SpatialGUIAPI.java`) for other native modules.

use super::SpatialGui;
use super::config::ViewMode;

/// Snapshot of Spatial GUI runtime state exposed to other Starling modules.
pub struct SpatialGuiApi;

impl SpatialGuiApi {
    pub fn is_active(sg: &SpatialGui) -> bool {
        sg.renderer.is_active()
    }

    pub fn current_screen(sg: &SpatialGui) -> Option<&str> {
        sg.renderer.current_screen_id()
    }

    pub fn is_first_person_mode(sg: &SpatialGui) -> bool {
        sg.renderer.is_active() && sg.renderer.active_view_mode() == ViewMode::FirstPerson
    }

    pub fn is_third_person_mode(sg: &SpatialGui) -> bool {
        sg.renderer.is_active() && sg.renderer.active_view_mode() == ViewMode::ThirdPerson
    }

    pub fn should_hide_hud(sg: &SpatialGui) -> bool {
        sg.should_hide_hud()
    }

    pub fn should_hide_hotbar(sg: &SpatialGui) -> bool {
        sg.should_hide_hotbar()
    }

    pub fn is_mouse_over_screen(sg: &SpatialGui) -> bool {
        sg.renderer.is_mouse_over_screen()
    }

    pub fn is_opening_screen(sg: &SpatialGui) -> bool {
        sg.renderer.is_opening_screen()
    }

    pub fn is_screen_in_world(sg: &SpatialGui) -> bool {
        sg.renderer.is_screen_in_world()
    }

    pub fn is_closing_screen(sg: &SpatialGui) -> bool {
        sg.renderer.is_closing_screen()
    }

    pub fn camera_position(sg: &SpatialGui) -> Option<[f64; 3]> {
        sg.renderer.camera_override_pos()
    }

    pub fn is_crosshair_mode_active(sg: &SpatialGui) -> bool {
        sg.renderer.is_crosshair_mode_active()
    }
}
