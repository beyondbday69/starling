//! Spatial GUI runtime coordinator (`SpatialGUIRenderer.java`).

use super::screen_texture::ScreenTextureState;
use super::world_screen::WorldScreenRenderer;
use crate::game::spatial_gui::config::{SpatialGuiConfig, ViewMode};
use crate::game::spatial_gui::util::{self, ScreenTransformConfig};
use glam::{DVec3, Mat4, Vec3};
use std::time::Instant;

/// Tracks active spatial screen lifecycle, camera transition, rotation anchoring, and mouse raycast.
#[derive(Clone, Debug, Default)]
pub struct SpatialGuiRenderer {
    pub active_screen_id: Option<String>,
    pub active_view_mode: ViewMode,
    pub open_start: Option<Instant>,
    pub transition_start: Option<Instant>,
    pub rotation_anchored: bool,
    /// Set by the host each frame: input is touch. Drag must move the cursor, not turn the camera,
    /// so crosshair mode (camera = pointer) is disabled.
    pub touch_input: bool,
    pub crosshair_mode_enabled: bool,
    pub mouse_free: bool,
    pub anchored_yaw: f32,
    pub anchored_pitch: f32,
    /// Camera look direction captured (from the real view matrix) the first frame a screen is open.
    pub anchored_dir: Option<Vec3>,
    pub parallax_yaw_deg: f32,
    pub parallax_pitch_deg: f32,
    pub last_parallax: Option<Instant>,
    pub camera_override_pos: Option<[f64; 3]>,
    pub camera_override_yaw: f32,
    pub camera_override_pitch: f32,
    pub mouse_over_screen: bool,
    pub mapped_cursor: Option<(f64, f64)>,
    pub hand_poke_start: Option<Instant>,
    pub world_screen: WorldScreenRenderer,
    pub screen_texture: ScreenTextureState,
    pub last_inv_view_proj: Option<Mat4>,
    pub last_transform: Option<ScreenTransformConfig>,
}

impl SpatialGuiRenderer {
    pub fn is_active(&self) -> bool {
        self.active_screen_id.is_some()
    }

    pub fn current_screen_id(&self) -> Option<&str> {
        self.active_screen_id.as_deref()
    }

    pub fn active_view_mode(&self) -> ViewMode {
        self.active_view_mode
    }

    pub fn is_opening_screen(&self) -> bool {
        self.open_start.is_some() && !self.world_screen.is_closing()
    }

    pub fn is_closing_screen(&self) -> bool {
        self.world_screen.is_closing()
    }

    pub fn is_screen_in_world(&self) -> bool {
        self.is_active() || self.world_screen.is_closing()
    }

    pub fn is_mouse_over_screen(&self) -> bool {
        self.mouse_over_screen
    }

    pub fn camera_override_pos(&self) -> Option<[f64; 3]> {
        self.camera_override_pos
    }

    pub fn is_crosshair_mode_active(&self) -> bool {
        // Never for inventory / creative: those screens (and containers, which
        // open as "inventory") need a free cursor over their slots, not a
        // grabbed pointer turning the camera. See `spatial_gui_will_use_crosshair`.
        !matches!(
            self.active_screen_id.as_deref(),
            Some("inventory" | "creative")
        ) && self.is_active()
            && self.active_view_mode == ViewMode::FirstPerson
            && self.crosshair_mode_enabled
            && !self.touch_input
            && !self.rotation_anchored
            && !self.mouse_free
    }

    /// Hooks a newly opened GUI screen into Spatial GUI.
    pub fn hook_screen(
        &mut self,
        screen_id: &str,
        cfg: &SpatialGuiConfig,
        player_yaw: f32,
        player_pitch: f32,
    ) {
        let same_screen = self.active_screen_id.as_deref() == Some(screen_id);
        self.active_screen_id = Some(screen_id.to_owned());
        self.active_view_mode = cfg.view_mode;
        self.crosshair_mode_enabled =
            cfg.use_crosshair_for_first_person && !matches!(screen_id, "inventory" | "creative");
        self.world_screen.cancel_closing();
        if !same_screen {
            self.open_start = Some(Instant::now());
            self.transition_start = Some(Instant::now());
            self.anchored_yaw = player_yaw;
            self.anchored_pitch = player_pitch;
            self.anchored_dir = None;
            self.parallax_yaw_deg = 0.0;
            self.parallax_pitch_deg = 0.0;
            self.last_parallax = None;
            self.mouse_free = false;
            self.rotation_anchored = cfg.view_mode == ViewMode::FirstPerson
                && cfg.anchor_rotation_in_first_person
                && !cfg.use_crosshair_for_first_person;
        }
    }

    /// Called when the current screen closes.
    pub fn on_screen_removed(&mut self, cfg: &SpatialGuiConfig) {
        if self.active_screen_id.is_none() {
            return;
        }
        self.active_screen_id = None;
        self.mouse_over_screen = false;
        self.mapped_cursor = None;
        self.camera_override_pos = None;
        if cfg.animate_close && cfg.close_animation_duration_ms > 0 {
            self.world_screen
                .begin_closing(cfg.close_animation_duration_ms);
        } else {
            self.world_screen.cancel_closing();
        }
    }

    pub fn tick(&mut self) {
        if self.world_screen.close_finished() {
            self.world_screen.cancel_closing();
        }
    }

    /// Returns the current open/close scale factor in `[0.0, 1.2]`.
    pub fn current_open_scale(&self, cfg: &SpatialGuiConfig) -> f32 {
        if let Some(start) = self.world_screen.closing_start {
            let elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
            return util::scale_for_elapsed(
                elapsed_ms,
                self.world_screen.close_duration_ms,
                cfg.open_animation_easing,
                true,
            );
        }
        let Some(start) = self.open_start else {
            return 1.0;
        };
        let elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
        util::scale_for_elapsed(
            elapsed_ms,
            cfg.open_animation_duration_ms,
            cfg.open_animation_easing,
            false,
        )
    }

    /// Returns the camera transition progress in `[0.0, 1.0]`.
    pub fn transition_progress(&self, cfg: &SpatialGuiConfig) -> f32 {
        if cfg.transition_duration_ms == 0 {
            return 1.0;
        }
        let Some(start) = self.transition_start else {
            return 1.0;
        };
        let skip = (cfg.transition_skip_percentage.min(90) as f32) / 100.0;
        let raw = (start.elapsed().as_secs_f32() * 1000.0) / cfg.transition_duration_ms as f32;
        let adjusted = (skip + raw * (1.0 - skip)).clamp(0.0, 1.0);
        util::ease(cfg.transition_easing, adjusted)
    }

    /// Smooths cursor parallax toward `(target_yaw, target_pitch)` degrees (tau = 50 ms, like Java).
    pub fn smooth_parallax(&mut self, target_yaw: f32, target_pitch: f32) -> (f32, f32) {
        let now = Instant::now();
        let dt = self
            .last_parallax
            .map_or(0.016, |t| (now - t).as_secs_f32().min(0.1));
        self.last_parallax = Some(now);
        if !target_yaw.is_finite() || !target_pitch.is_finite() {
            return (self.parallax_yaw_deg, self.parallax_pitch_deg);
        }
        let alpha = 1.0 - (-dt / 0.05).exp();
        self.parallax_yaw_deg += (target_yaw - self.parallax_yaw_deg) * alpha;
        self.parallax_pitch_deg += (target_pitch - self.parallax_pitch_deg) * alpha;
        (self.parallax_yaw_deg, self.parallax_pitch_deg)
    }

    pub fn start_hand_poke(&mut self) {
        self.hand_poke_start = Some(Instant::now());
    }

    pub fn hand_poke_offset(&self) -> f32 {
        let Some(start) = self.hand_poke_start else {
            return 0.0;
        };
        let t = (start.elapsed().as_secs_f32() / 0.16).clamp(0.0, 1.0);
        if t >= 1.0 {
            return 0.0;
        }
        (t * std::f32::consts::PI).sin()
    }

    /// Maps normalized window cursor `nx, ny` in `[-1, 1]` (or `[0, 0]` for crosshair mode)
    /// onto the 3D screen surface, returning GUI coordinates `(x, y)` if hit.
    pub fn raycast_cursor(
        &mut self,
        nx: f32,
        ny: f32,
        gui_width: f64,
        gui_height: f64,
        crosshair_mode: bool,
    ) -> Option<(f64, f64)> {
        let inv_vp = self.last_inv_view_proj?;
        let ray_dir = if crosshair_mode {
            util::build_camera_ray_direction(inv_vp, 0.0, 0.0)
        } else {
            util::build_camera_ray_direction(inv_vp, nx, ny)
        };
        let hit_uv = if let Some(cyl) = &self.world_screen.last_cylinder {
            util::intersect_cylinder(cyl, Vec3::ZERO, ray_dir)
        } else if let Some(quad) = &self.world_screen.last_quad {
            util::intersect_quad(quad, Vec3::ZERO, ray_dir)
        } else {
            None
        };
        if let Some(uv) = hit_uv {
            self.mouse_over_screen = true;
            let mapped = util::uv_to_gui_coords(uv, gui_width, gui_height, self.mapped_cursor);
            self.mapped_cursor = Some(mapped);
            Some(mapped)
        } else {
            self.mouse_over_screen = false;
            // Clear the stale hit: keeping it made `gui_cursor` report a
            // previous frame's/screen's position, so clicks landed on a slot
            // the cursor was no longer over.
            self.mapped_cursor = None;
            None
        }
    }

    /// Computes third-person camera target position & rotation for Spatial GUI.
    pub fn third_person_camera(
        &mut self,
        cfg: &SpatialGuiConfig,
        player_eye: DVec3,
        player_yaw: f32,
        player_pitch: f32,
        fov_deg: f32,
    ) -> (DVec3, f32, f32) {
        let target_yaw =
            util::orbit_yaw(player_yaw, cfg.camera_yaw_offset, cfg.mirror_third_person);
        let target_pitch = (player_pitch + cfg.camera_pitch_offset).clamp(-89.0, 89.0);

        let dist = if cfg.auto_fov_distance {
            util::calculate_auto_fov_distance(
                cfg.camera_distance,
                fov_deg,
                cfg.auto_fov_distance_strength,
            )
        } else {
            cfg.camera_distance
        };
        let side = if cfg.auto_fov_side_offset {
            util::calculate_auto_fov_side_offset(
                cfg.camera_side_offset,
                fov_deg,
                cfg.auto_fov_side_offset_strength,
            )
        } else {
            cfg.camera_side_offset
        };
        let signed_side = if cfg.mirror_third_person { -side } else { side };

        let fwd = util::forward_from_yaw_pitch(target_yaw, target_pitch);
        let right = DVec3::new(fwd.z, 0.0, -fwd.x).normalize_or_zero();
        let target_pos = player_eye - fwd * (dist as f64)
            + right * (signed_side as f64)
            + DVec3::new(0.0, cfg.camera_height_offset as f64, 0.0);

        let t = self.transition_progress(cfg) as f64;
        let pos = player_eye.lerp(target_pos, t);
        let yaw = lerp_angle(player_yaw, target_yaw, t as f32);
        let pitch = player_pitch + (target_pitch - player_pitch) * (t as f32);

        self.camera_override_pos = Some([pos.x, pos.y, pos.z]);
        self.camera_override_yaw = yaw;
        self.camera_override_pitch = pitch;
        (pos, yaw, pitch)
    }
}

fn lerp_angle(from: f32, to: f32, t: f32) -> f32 {
    let mut delta = (to - from) % 360.0;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    from + delta * t
}
