//! Math, animation, camera, 3D quad/cylinder geometry, and mouse raycast utilities
//! (`AnimationUtil.java`, `CameraUtil.java`, `RenderUtil.java`, `MouseHandlerUtil.java`).

use super::config::{EasingType, SpatialGuiConfig};
use glam::{DVec3, Mat4, Vec3};

pub const HOVER_DEADBAND_PX: f64 = 1.5;

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_button(
    batch: &mut horizon_client::hud::HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    active: bool,
    hover: bool,
) {
    horizon_client::ui::button(
        batch,
        atlas,
        x,
        y,
        w,
        h,
        &horizon_client::text::Text::literal(label),
        active,
        hover,
    );
}

/// Evaluates an easing curve at `t` in `[0.0, 1.0]`.
pub fn ease(easing: EasingType, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match easing {
        EasingType::Linear => t,
        EasingType::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
        EasingType::EaseInOutCubic => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        EasingType::EaseOutBack => {
            const C1: f32 = 1.70158;
            const C3: f32 = C1 + 1.0;
            1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
        }
        EasingType::EaseOutQuad => 1.0 - (1.0 - t) * (1.0 - t),
        EasingType::EaseOutExpo => {
            if t >= 1.0 {
                1.0
            } else {
                1.0 - 2.0f32.powf(-10.0 * t)
            }
        }
        EasingType::EaseOutBounce => {
            const N1: f32 = 7.5625;
            const D1: f32 = 2.75;
            if t < 1.0 / D1 {
                N1 * t * t
            } else if t < 2.0 / D1 {
                let t = t - 1.5 / D1;
                N1 * t * t + 0.75
            } else if t < 2.5 / D1 {
                let t = t - 2.25 / D1;
                N1 * t * t + 0.9375
            } else {
                let t = t - 2.625 / D1;
                N1 * t * t + 0.984375
            }
        }
    }
}

/// Computes open/close scale factor for `elapsed_ms` over `duration_ms`.
pub fn scale_for_elapsed(
    elapsed_ms: f32,
    duration_ms: u64,
    easing: EasingType,
    closing: bool,
) -> f32 {
    if duration_ms == 0 {
        return if closing { 0.0 } else { 1.0 };
    }
    let progress = (elapsed_ms / duration_ms as f32).clamp(0.0, 1.0);
    if closing {
        1.0 - ease(easing, progress)
    } else {
        ease(easing, progress)
    }
}

/// Orbits yaw by `yaw_offset`, respecting `mirror_third_person`.
pub fn orbit_yaw(base_yaw: f32, yaw_offset: f32, mirror_third_person: bool) -> f32 {
    let signed = if mirror_third_person {
        -yaw_offset
    } else {
        yaw_offset
    };
    base_yaw + signed
}

/// Computes auto-FOV distance multiplier so the spatial screen keeps a consistent apparent size.
pub fn calculate_auto_fov_distance(base_distance: f32, fov_deg: f32, strength: f32) -> f32 {
    let ref_tan = (70.0f32 * 0.5).to_radians().tan();
    let cur_tan = (fov_deg.clamp(30.0, 120.0) * 0.5).to_radians().tan();
    if cur_tan <= 1e-4 {
        return base_distance;
    }
    let ratio = ref_tan / cur_tan;
    base_distance * (1.0 + (ratio - 1.0) * strength)
}

/// Computes auto-FOV side offset adjustment.
pub fn calculate_auto_fov_side_offset(base_offset: f32, fov_deg: f32, strength: f32) -> f32 {
    let ref_tan = (70.0f32 * 0.5).to_radians().tan();
    let cur_tan = (fov_deg.clamp(30.0, 120.0) * 0.5).to_radians().tan();
    if cur_tan <= 1e-4 {
        return base_offset;
    }
    let ratio = ref_tan / cur_tan;
    base_offset * (1.0 + (ratio - 1.0) * strength)
}

/// Effective transform parameters for the current view mode & mirror settings.
#[derive(Clone, Copy, Debug)]
pub struct ScreenTransformConfig {
    pub distance: f32,
    pub scale: f32,
    pub side_offset: f32,
    pub height_offset: f32,
    pub yaw_offset: f32,
    pub pitch_offset: f32,
    pub curved: bool,
    pub curved_arc_degrees: f32,
    pub mouse_sens_yaw: f32,
    pub mouse_sens_pitch: f32,
}

pub fn get_screen_transform_config(
    cfg: &SpatialGuiConfig,
    first_person: bool,
    recipe_book_open: bool,
) -> ScreenTransformConfig {
    let mut scale = if first_person {
        cfg.first_person_screen_scale
    } else {
        cfg.screen_scale * cfg.recipe_viewer_scale_multiplier
    };
    if recipe_book_open {
        scale *= 1.0 - cfg.recipe_book_shrink_factor;
    }
    if first_person {
        ScreenTransformConfig {
            distance: cfg.first_person_screen_distance,
            scale,
            side_offset: cfg.first_person_screen_side_offset,
            height_offset: cfg.first_person_screen_height_offset,
            yaw_offset: cfg.first_person_screen_yaw_offset,
            pitch_offset: cfg.first_person_screen_pitch_offset,
            curved: cfg.first_person_curved_screen_enabled,
            curved_arc_degrees: cfg.first_person_curved_screen_arc_degrees,
            mouse_sens_yaw: cfg.first_person_mouse_sensitivity_yaw,
            mouse_sens_pitch: cfg.first_person_mouse_sensitivity_pitch,
        }
    } else {
        let sign = if cfg.mirror_third_person { -1.0 } else { 1.0 };
        ScreenTransformConfig {
            distance: cfg.screen_distance,
            scale,
            side_offset: cfg.screen_side_offset * sign,
            height_offset: cfg.screen_height_offset,
            yaw_offset: cfg.screen_yaw_offset * sign,
            pitch_offset: cfg.screen_pitch_offset,
            curved: cfg.third_person_curved_screen_enabled,
            curved_arc_degrees: cfg.third_person_curved_screen_arc_degrees,
            mouse_sens_yaw: cfg.third_person_mouse_sensitivity_yaw,
            mouse_sens_pitch: cfg.third_person_mouse_sensitivity_pitch,
        }
    }
}

/// Camera-relative basis for a flat 3D screen quad.
#[derive(Clone, Copy, Debug)]
pub struct QuadBasis {
    pub center: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub normal: Vec3,
    pub half_width: f32,
    pub half_height: f32,
}

/// Camera-relative basis for a curved cylindrical 3D screen.
#[derive(Clone, Copy, Debug)]
pub struct CylinderBasis {
    pub axis_origin: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
    pub radius: f32,
    pub arc_radians: f32,
    pub half_height: f32,
}

/// Computes a `QuadBasis` from the screen's model matrix (camera-relative) and half-extents.
pub fn compute_quad_basis(model: Mat4, half_width: f32, half_height: f32) -> QuadBasis {
    let center = model.transform_point3(Vec3::ZERO);
    let right = -model.transform_vector3(Vec3::X).normalize_or_zero();
    let up = model.transform_vector3(Vec3::Y).normalize_or_zero();
    let normal = model.transform_vector3(Vec3::Z).normalize_or_zero();
    QuadBasis {
        center,
        right,
        up,
        normal,
        half_width,
        half_height,
    }
}

/// Computes a `CylinderBasis` wrapping around an arc of `arc_degrees`.
pub fn compute_cylinder_basis(quad: &QuadBasis, arc_degrees: f32) -> Option<CylinderBasis> {
    let arc_rad = arc_degrees.to_radians();
    if arc_rad.abs() < 0.01 || quad.half_width <= 1e-4 {
        return None;
    }
    let radius = (quad.half_width * 2.0) / arc_rad.abs();
    // Positive arc curves toward the viewer (+normal); negative curves away (-normal).
    let sign = arc_rad.signum();
    let forward = quad.normal * sign;
    let axis_origin = quad.center - forward * radius;
    Some(CylinderBasis {
        axis_origin,
        right: quad.right,
        up: quad.up,
        forward,
        radius,
        arc_radians: arc_rad,
        half_height: quad.half_height,
    })
}

/// Builds a camera-relative world ray direction from normalized screen coordinates `nx, ny` in `[-1, 1]`.
pub fn build_camera_ray_direction(inv_view_proj: Mat4, nx: f32, ny: f32) -> Vec3 {
    let near = inv_view_proj.project_point3(Vec3::new(nx, ny, 1.0));
    let far = inv_view_proj.project_point3(Vec3::new(nx, ny, 0.01));
    (far - near).normalize_or_zero()
}

/// Intersects a ray from camera-relative origin `(0, 0, 0)` along `ray_dir` with a `QuadBasis`.
pub fn intersect_quad(quad: &QuadBasis, ray_origin: Vec3, ray_dir: Vec3) -> Option<(f32, f32)> {
    let denom = quad.normal.dot(ray_dir);
    if denom.abs() < 1e-6 {
        return None;
    }
    let t = (quad.center - ray_origin).dot(quad.normal) / denom;
    if t <= 0.0 {
        return None;
    }
    let hit = ray_origin + ray_dir * t;
    let rel = hit - quad.center;
    let u = rel.dot(quad.right) / (2.0 * quad.half_width) + 0.5;
    let v = 0.5 - rel.dot(quad.up) / (2.0 * quad.half_height);
    if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
        Some((u, v))
    } else {
        None
    }
}

/// Intersects a ray from `ray_origin` along `ray_dir` with a `CylinderBasis`.
pub fn intersect_cylinder(
    cyl: &CylinderBasis,
    ray_origin: Vec3,
    ray_dir: Vec3,
) -> Option<(f32, f32)> {
    let rel_o = ray_origin - cyl.axis_origin;
    let ox = rel_o.dot(cyl.right);
    let oz = rel_o.dot(cyl.forward);
    let dx = ray_dir.dot(cyl.right);
    let dz = ray_dir.dot(cyl.forward);

    let a = dx * dx + dz * dz;
    if a < 1e-8 {
        return None;
    }
    let b = 2.0 * (ox * dx + oz * dz);
    let c = ox * ox + oz * oz - cyl.radius * cyl.radius;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t1 = (-b - sqrt_d) / (2.0 * a);
    let t2 = (-b + sqrt_d) / (2.0 * a);
    let half_arc = cyl.arc_radians.abs() * 0.5;

    for t in [t1, t2] {
        if t <= 0.0 {
            continue;
        }
        let hit = ray_origin + ray_dir * t;
        let rel = hit - cyl.axis_origin;
        let hy = rel.dot(cyl.up);
        if hy.abs() > cyl.half_height {
            continue;
        }
        let hx = rel.dot(cyl.right);
        let hz = rel.dot(cyl.forward);
        let angle = hx.atan2(hz);
        if angle.abs() <= half_arc {
            let u = if cyl.arc_radians > 0.0 {
                0.5 + angle / cyl.arc_radians.abs()
            } else {
                0.5 - angle / cyl.arc_radians.abs()
            };
            let v = 0.5 - hy / (2.0 * cyl.half_height);
            if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                return Some((u, v));
            }
        }
    }
    None
}

/// Converts normalized `(u, v)` in `[0, 1]` to GUI pixel coordinates `(x, y)` with hover deadband.
pub fn uv_to_gui_coords(
    uv: (f32, f32),
    gui_width: f64,
    gui_height: f64,
    prev: Option<(f64, f64)>,
) -> (f64, f64) {
    let x = (uv.0 as f64 * gui_width).clamp(0.0, gui_width);
    let y = (uv.1 as f64 * gui_height).clamp(0.0, gui_height);
    if let Some((px, py)) = prev
        && (x - px).hypot(y - py) < HOVER_DEADBAND_PX
    {
        return (px, py);
    }
    (x, y)
}

/// Helper to build yaw/pitch camera forward vector in Minecraft/Starling coordinates.
pub fn forward_from_yaw_pitch(yaw_deg: f32, pitch_deg: f32) -> DVec3 {
    let yaw = (yaw_deg as f64).to_radians();
    let pitch = (pitch_deg as f64).to_radians();
    let cp = pitch.cos();
    DVec3::new(-yaw.sin() * cp, -pitch.sin(), yaw.cos() * cp).normalize()
}

/// World-space (camera-relative) direction the camera is looking, read straight from the
/// view-projection matrix so it can never disagree with what is actually rendered
/// (independent of the player's yaw/pitch conventions). The sign is verified via clip-space `w`.
pub fn camera_forward_from_view_proj(view_proj: Mat4) -> Option<Vec3> {
    let inv = view_proj.inverse();
    if !inv.is_finite() {
        return None;
    }
    let mut dir = build_camera_ray_direction(inv, 0.0, 0.0);
    if dir == Vec3::ZERO || !dir.is_finite() {
        return None;
    }
    // Points in front of a camera-relative view have positive clip w.
    if (view_proj * dir.extend(1.0)).w < 0.0 {
        dir = -dir;
    }
    Some(dir)
}

/// Converts a direction into Minecraft-style `(yaw, pitch)` degrees (yaw 0 = +Z, pitch + = down).
pub fn yaw_pitch_from_direction(dir: Vec3) -> (f32, f32) {
    let d = dir.normalize_or_zero();
    let yaw = (-d.x).atan2(d.z).to_degrees();
    let pitch = (-d.y).clamp(-1.0, 1.0).asin().to_degrees();
    (yaw, pitch)
}
