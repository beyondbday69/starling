//! 3D world-space screen pose, curved/flat mesh generation, lighting tint, and drop shadow
//! (`WorldScreenRenderer.java`).

use crate::game::spatial_gui::config::SpatialGuiConfig;
use crate::game::spatial_gui::util::{self, CylinderBasis, QuadBasis, ScreenTransformConfig};
use glam::{DVec3, Mat4, Vec3};
use horizon_client::gfx::spatial_gui::Vertex;
use horizon_client::hud::rgba;
use std::time::Instant;

pub const CURVED_SEGMENTS: usize = 32;

/// Pose and geometry state for the 3D spatial screen.
#[derive(Clone, Debug)]
pub struct WorldScreenRenderer {
    pub last_quad: Option<QuadBasis>,
    pub last_cylinder: Option<CylinderBasis>,
    pub closing_start: Option<Instant>,
    pub close_duration_ms: u64,
    pub last_transform: Option<ScreenTransformConfig>,
}

impl Default for WorldScreenRenderer {
    fn default() -> Self {
        Self {
            last_quad: None,
            last_cylinder: None,
            closing_start: None,
            close_duration_ms: 200,
            last_transform: None,
        }
    }
}

impl WorldScreenRenderer {
    pub fn begin_closing(&mut self, duration_ms: u64) {
        self.closing_start = Some(Instant::now());
        self.close_duration_ms = duration_ms;
    }

    pub fn cancel_closing(&mut self) {
        self.closing_start = None;
    }

    pub fn is_closing(&self) -> bool {
        self.closing_start.is_some()
    }

    pub fn close_finished(&self) -> bool {
        let Some(start) = self.closing_start else {
            return false;
        };
        if self.close_duration_ms == 0 {
            return true;
        }
        start.elapsed().as_secs_f32() * 1000.0 >= self.close_duration_ms as f32
    }

    pub fn get_fade_alpha(&self, cfg: &SpatialGuiConfig) -> f32 {
        let base = cfg.screen_alpha.clamp(0.05, 1.0);
        if let Some(start) = self.closing_start {
            let elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
            let s = util::scale_for_elapsed(
                elapsed_ms,
                self.close_duration_ms,
                cfg.open_animation_easing,
                true,
            );
            return (base * s).clamp(0.0, 1.0);
        }
        base
    }

    /// Computes camera-relative model matrix and half-extents for the spatial screen.
    pub fn compute_screen_pose(
        &mut self,
        cfg: &SpatialGuiConfig,
        first_person: bool,
        recipe_book_open: bool,
        player_eye_pos: DVec3,
        camera_pos: DVec3,
        anchor_yaw: f32,
        anchor_pitch: f32,
        parallax_yaw_deg: f32,
        parallax_pitch_deg: f32,
        aspect_ratio: f32,
        anim_scale: f32,
    ) -> (Mat4, f32, f32, ScreenTransformConfig) {
        let tc = util::get_screen_transform_config(cfg, first_person, recipe_book_open);
        self.last_transform = Some(tc);

        let origin = if first_person {
            camera_pos
        } else {
            player_eye_pos
        };
        let rel_origin = (origin - camera_pos).as_vec3();

        // Parallax is expressed in degrees and already smoothed/clamped by the caller. Cursor-right
        // behaves like the camera turning right (screen drifts left), matching the Java camera.
        let parallax_yaw_deg = if parallax_yaw_deg.is_finite() {
            parallax_yaw_deg.clamp(-90.0, 90.0)
        } else {
            0.0
        };
        let parallax_pitch_deg = if parallax_pitch_deg.is_finite() {
            parallax_pitch_deg.clamp(-90.0, 90.0)
        } else {
            0.0
        };
        let yaw = anchor_yaw + tc.yaw_offset - parallax_yaw_deg;
        let pitch = if first_person {
            let clamp = cfg.first_person_pitch_clamp.max(0.0);
            anchor_pitch.clamp(-clamp, clamp) + tc.pitch_offset + parallax_pitch_deg
        } else {
            anchor_pitch + tc.pitch_offset + parallax_pitch_deg
        };

        let yaw_rad = -yaw.to_radians();
        let pitch_rad = pitch.to_radians();

        let rot = Mat4::from_rotation_y(yaw_rad) * Mat4::from_rotation_x(pitch_rad);
        let forward = rot.transform_vector3(Vec3::Z);
        let right = -rot.transform_vector3(Vec3::X);
        let up = rot.transform_vector3(Vec3::Y);

        let center =
            rel_origin + forward * tc.distance + right * tc.side_offset + up * tc.height_offset;

        // Screen faces the camera (-Z in local space points toward viewer, +Z away).
        let model = Mat4::from_translation(center) * rot;
        let half_height = 0.85 * tc.scale * anim_scale.max(0.001);
        let half_width = half_height * aspect_ratio.max(0.1);

        let quad = util::compute_quad_basis(model, half_width, half_height);
        self.last_cylinder = if tc.curved {
            util::compute_cylinder_basis(&quad, tc.curved_arc_degrees)
        } else {
            None
        };
        self.last_quad = Some(quad);

        (model, half_width, half_height, tc)
    }

    /// Computes world lighting tint (RGB in `0.0..=1.0`).
    pub fn compute_lighting_tint(cfg: &SpatialGuiConfig, light_level: f32) -> [f32; 3] {
        if !cfg.lighting_enabled {
            return [1.0, 1.0, 1.0];
        }
        let strength = cfg.lighting_strength.clamp(0.0, 1.0);
        let factor = 1.0 - strength * (1.0 - light_level.clamp(0.05, 1.0));
        [factor, factor, factor]
    }

    /// Appends 3D triangles for the spatial screen (flat or 32-segment curved) and optional drop shadow.
    pub fn build_screen_mesh(
        &self,
        cfg: &SpatialGuiConfig,
        alpha: f32,
        tint: [f32; 3],
        screen_out: &mut Vec<Vertex>,
        shadow_out: &mut Vec<Vertex>,
    ) {
        let Some(quad) = self.last_quad else {
            return;
        };
        let r = (tint[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (tint[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (tint[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let color = rgba(r, g, b, a);

        if let Some(cyl) = self.last_cylinder {
            if cfg.drop_shadow_enabled && cfg.drop_shadow_opacity > 0.0 {
                let layers = if cfg.drop_shadow_blur > 0.01 { 3 } else { 1 };
                for layer in 0..layers {
                    let frac = (layer + 1) as f32 / layers as f32;
                    let layer_alpha =
                        (cfg.drop_shadow_opacity * alpha / layers as f32).clamp(0.0, 1.0);
                    let scol = rgba(0, 0, 0, (layer_alpha * 255.0).round() as u8);
                    let offset = cyl.right * cfg.drop_shadow_x_offset
                        + cyl.up * cfg.drop_shadow_y_offset
                        + cyl.forward * (0.015 + layer as f32 * 0.002);
                    let mut shadow_cyl = cyl;
                    shadow_cyl.axis_origin += offset;
                    shadow_cyl.half_height += cfg.drop_shadow_blur * 0.1 * frac;
                    push_cylinder_triangles(&shadow_cyl, scol, shadow_out);
                }
            }
            push_cylinder_triangles(&cyl, color, screen_out);
        } else {
            if cfg.drop_shadow_enabled && cfg.drop_shadow_opacity > 0.0 {
                let layers = if cfg.drop_shadow_blur > 0.01 { 3 } else { 1 };
                for layer in 0..layers {
                    let frac = (layer + 1) as f32 / layers as f32;
                    let layer_alpha =
                        (cfg.drop_shadow_opacity * alpha / layers as f32).clamp(0.0, 1.0);
                    let scol = rgba(0, 0, 0, (layer_alpha * 255.0).round() as u8);
                    let mut shadow_quad = quad;
                    shadow_quad.center += quad.right * cfg.drop_shadow_x_offset
                        + quad.up * cfg.drop_shadow_y_offset
                        + quad.normal * (0.015 + layer as f32 * 0.002);
                    shadow_quad.half_width += cfg.drop_shadow_blur * 0.1 * frac;
                    shadow_quad.half_height += cfg.drop_shadow_blur * 0.1 * frac;
                    push_quad_triangles(&shadow_quad, scol, shadow_out);
                }
            }
            push_quad_triangles(&quad, color, screen_out);
        }
    }
}

fn push_quad_triangles(quad: &QuadBasis, color: u32, out: &mut Vec<Vertex>) {
    let tl = (quad.center - quad.right * quad.half_width + quad.up * quad.half_height).to_array();
    let tr = (quad.center + quad.right * quad.half_width + quad.up * quad.half_height).to_array();
    let br = (quad.center + quad.right * quad.half_width - quad.up * quad.half_height).to_array();
    let bl = (quad.center - quad.right * quad.half_width - quad.up * quad.half_height).to_array();

    let v_tl = Vertex {
        pos: tl,
        uv: [0.0, 0.0],
        color,
    };
    let v_tr = Vertex {
        pos: tr,
        uv: [1.0, 0.0],
        color,
    };
    let v_br = Vertex {
        pos: br,
        uv: [1.0, 1.0],
        color,
    };
    let v_bl = Vertex {
        pos: bl,
        uv: [0.0, 1.0],
        color,
    };

    out.extend_from_slice(&[v_tl, v_bl, v_br, v_tl, v_br, v_tr]);
}

fn push_cylinder_triangles(cyl: &CylinderBasis, color: u32, out: &mut Vec<Vertex>) {
    let half_arc = cyl.arc_radians * 0.5;
    for i in 0..CURVED_SEGMENTS {
        let u0 = i as f32 / CURVED_SEGMENTS as f32;
        let u1 = (i + 1) as f32 / CURVED_SEGMENTS as f32;
        let a0 = -half_arc + cyl.arc_radians * u0;
        let a1 = -half_arc + cyl.arc_radians * u1;

        let dir0 = cyl.right * a0.sin() + cyl.forward * a0.cos();
        let dir1 = cyl.right * a1.sin() + cyl.forward * a1.cos();

        let p0_top = (cyl.axis_origin + dir0 * cyl.radius + cyl.up * cyl.half_height).to_array();
        let p0_bot = (cyl.axis_origin + dir0 * cyl.radius - cyl.up * cyl.half_height).to_array();
        let p1_top = (cyl.axis_origin + dir1 * cyl.radius + cyl.up * cyl.half_height).to_array();
        let p1_bot = (cyl.axis_origin + dir1 * cyl.radius - cyl.up * cyl.half_height).to_array();

        let v0t = Vertex {
            pos: p0_top,
            uv: [u0, 0.0],
            color,
        };
        let v0b = Vertex {
            pos: p0_bot,
            uv: [u0, 1.0],
            color,
        };
        let v1b = Vertex {
            pos: p1_bot,
            uv: [u1, 1.0],
            color,
        };
        let v1t = Vertex {
            pos: p1_top,
            uv: [u1, 0.0],
            color,
        };

        out.extend_from_slice(&[v0t, v0b, v1b, v0t, v1b, v1t]);
    }
}
