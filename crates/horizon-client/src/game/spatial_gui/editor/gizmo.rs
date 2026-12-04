//! 3D gizmo handles (corner scale cubes + X/Y translation arrows) and raycast dragging
//! (`EditorGizmo.java` + `GizmoGeometry.java`).

use crate::game::spatial_gui::config::SpatialGuiConfig;
use crate::game::spatial_gui::util::{self, QuadBasis};
use glam::{Mat4, Vec3};
use horizon_client::gfx::spatial_gui::Vertex;
use horizon_client::hud::rgba;

const HANDLE_CUBE_HALF: f32 = 0.045;
const ARROW_LEN: f32 = 0.25;
const ARROW_THICKNESS: f32 = 0.02;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GizmoHandle {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    MoveX,
    MoveY,
}

impl GizmoHandle {
    pub const ALL: [Self; 6] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::MoveX,
        Self::MoveY,
    ];

    pub fn is_scale(self) -> bool {
        matches!(
            self,
            Self::TopLeft | Self::TopRight | Self::BottomLeft | Self::BottomRight
        )
    }
}

/// Interactive 3D gizmo state for the visual editor.
#[derive(Clone, Debug, Default)]
pub struct EditorGizmo {
    pub hovered: Option<GizmoHandle>,
    pub dragging: Option<GizmoHandle>,
    drag_start_nx: f32,
    drag_start_ny: f32,
    drag_start_scale: f32,
    drag_start_side: f32,
    drag_start_height: f32,
}

impl EditorGizmo {
    pub fn reset(&mut self) {
        self.hovered = None;
        self.dragging = None;
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    pub fn update_hover(&mut self, inv_view_proj: Mat4, quad: &QuadBasis, nx: f32, ny: f32) {
        if self.dragging.is_some() {
            return;
        }
        let ray_dir = util::build_camera_ray_direction(inv_view_proj, nx, ny);
        let mut best: Option<(GizmoHandle, f32)> = None;
        for handle in GizmoHandle::ALL {
            let center = handle_center(quad, handle);
            if let Some(t) = ray_sphere_intersect(Vec3::ZERO, ray_dir, center, 0.09)
                && best.is_none_or(|(_, bt)| t < bt)
            {
                best = Some((handle, t));
            }
        }
        self.hovered = best.map(|(h, _)| h);
    }

    pub fn begin_drag(
        &mut self,
        cfg: &SpatialGuiConfig,
        first_person: bool,
        nx: f32,
        ny: f32,
    ) -> bool {
        let Some(handle) = self.hovered else {
            return false;
        };
        self.dragging = Some(handle);
        self.drag_start_nx = nx;
        self.drag_start_ny = ny;
        if first_person {
            self.drag_start_scale = cfg.first_person_screen_scale;
            self.drag_start_side = cfg.first_person_screen_side_offset;
            self.drag_start_height = cfg.first_person_screen_height_offset;
        } else {
            self.drag_start_scale = cfg.screen_scale;
            self.drag_start_side = cfg.screen_side_offset;
            self.drag_start_height = cfg.screen_height_offset;
        }
        true
    }

    pub fn drag(&mut self, cfg: &mut SpatialGuiConfig, first_person: bool, nx: f32, ny: f32) {
        let Some(handle) = self.dragging else {
            return;
        };
        let dx = nx - self.drag_start_nx;
        let dy = ny - self.drag_start_ny;
        match handle {
            GizmoHandle::TopLeft
            | GizmoHandle::TopRight
            | GizmoHandle::BottomLeft
            | GizmoHandle::BottomRight => {
                let sign_x = if matches!(handle, GizmoHandle::TopRight | GizmoHandle::BottomRight) {
                    1.0
                } else {
                    -1.0
                };
                let sign_y = if matches!(handle, GizmoHandle::TopLeft | GizmoHandle::TopRight) {
                    1.0
                } else {
                    -1.0
                };
                let delta = (dx * sign_x + dy * sign_y) * 0.8;
                let next_scale = (self.drag_start_scale + delta).clamp(0.2, 4.0);
                if first_person {
                    cfg.first_person_screen_scale = next_scale;
                } else {
                    cfg.screen_scale = next_scale;
                }
            }
            GizmoHandle::MoveX => {
                let mirror = if !first_person && cfg.mirror_third_person {
                    -1.0
                } else {
                    1.0
                };
                let next_side = (self.drag_start_side + dx * 2.5 * mirror).clamp(-5.0, 5.0);
                if first_person {
                    cfg.first_person_screen_side_offset = next_side;
                } else {
                    cfg.screen_side_offset = next_side;
                }
            }
            GizmoHandle::MoveY => {
                let next_height = (self.drag_start_height + dy * 2.0).clamp(-5.0, 5.0);
                if first_person {
                    cfg.first_person_screen_height_offset = next_height;
                } else {
                    cfg.screen_height_offset = next_height;
                }
            }
        }
    }

    pub fn end_drag(&mut self) {
        self.dragging = None;
    }

    /// Appends 3D gizmo corner cubes, axis arrows, and optional grid lines into `out`.
    pub fn build_mesh(&self, quad: &QuadBasis, grid_enabled: bool, out: &mut Vec<Vertex>) {
        // 4 corner scale cubes
        for handle in [
            GizmoHandle::TopLeft,
            GizmoHandle::TopRight,
            GizmoHandle::BottomLeft,
            GizmoHandle::BottomRight,
        ] {
            let active = self.dragging == Some(handle) || self.hovered == Some(handle);
            let color = if active {
                rgba(255, 230, 80, 240)
            } else {
                rgba(90, 200, 255, 220)
            };
            let c = handle_center(quad, handle);
            push_box(
                c,
                quad.right,
                quad.up,
                quad.normal,
                HANDLE_CUBE_HALF,
                color,
                out,
            );
        }

        // X translation bar (red)
        let x_active =
            self.dragging == Some(GizmoHandle::MoveX) || self.hovered == Some(GizmoHandle::MoveX);
        let x_col = if x_active {
            rgba(255, 160, 160, 240)
        } else {
            rgba(235, 70, 70, 220)
        };
        push_bar(
            quad.center,
            quad.center + quad.right * ARROW_LEN,
            quad.up,
            quad.normal,
            ARROW_THICKNESS,
            x_col,
            out,
        );

        // Y translation bar (green)
        let y_active =
            self.dragging == Some(GizmoHandle::MoveY) || self.hovered == Some(GizmoHandle::MoveY);
        let y_col = if y_active {
            rgba(160, 255, 160, 240)
        } else {
            rgba(70, 225, 90, 220)
        };
        push_bar(
            quad.center,
            quad.center + quad.up * ARROW_LEN,
            quad.right,
            quad.normal,
            ARROW_THICKNESS,
            y_col,
            out,
        );

        // Optional 3x3 alignment grid on the quad plane
        if grid_enabled {
            let grid_col = rgba(255, 255, 255, 90);
            for i in 1..3 {
                let frac = (i as f32 / 3.0) * 2.0 - 1.0;
                let vx = quad.center + quad.right * (quad.half_width * frac);
                push_bar(
                    vx - quad.up * quad.half_height,
                    vx + quad.up * quad.half_height,
                    quad.right,
                    quad.normal,
                    0.004,
                    grid_col,
                    out,
                );
                let hy = quad.center + quad.up * (quad.half_height * frac);
                push_bar(
                    hy - quad.right * quad.half_width,
                    hy + quad.right * quad.half_width,
                    quad.up,
                    quad.normal,
                    0.004,
                    grid_col,
                    out,
                );
            }
        }
    }
}

fn handle_center(quad: &QuadBasis, handle: GizmoHandle) -> Vec3 {
    match handle {
        GizmoHandle::TopLeft => {
            quad.center - quad.right * quad.half_width + quad.up * quad.half_height
        }
        GizmoHandle::TopRight => {
            quad.center + quad.right * quad.half_width + quad.up * quad.half_height
        }
        GizmoHandle::BottomLeft => {
            quad.center - quad.right * quad.half_width - quad.up * quad.half_height
        }
        GizmoHandle::BottomRight => {
            quad.center + quad.right * quad.half_width - quad.up * quad.half_height
        }
        GizmoHandle::MoveX => quad.center + quad.right * ARROW_LEN,
        GizmoHandle::MoveY => quad.center + quad.up * ARROW_LEN,
    }
}

fn ray_sphere_intersect(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let oc = origin - center;
    let b = oc.dot(dir);
    let c = oc.dot(oc) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    (t > 0.0).then_some(t)
}

fn push_quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: u32, out: &mut Vec<Vertex>) {
    let va = Vertex {
        pos: a.to_array(),
        uv: [0.0, 0.0],
        color,
    };
    let vb = Vertex {
        pos: b.to_array(),
        uv: [0.0, 0.0],
        color,
    };
    let vc = Vertex {
        pos: c.to_array(),
        uv: [0.0, 0.0],
        color,
    };
    let vd = Vertex {
        pos: d.to_array(),
        uv: [0.0, 0.0],
        color,
    };
    out.extend_from_slice(&[va, vb, vc, va, vc, vd]);
}

fn push_box(c: Vec3, rx: Vec3, ry: Vec3, rz: Vec3, h: f32, color: u32, out: &mut Vec<Vertex>) {
    let x = rx * h;
    let y = ry * h;
    let z = rz * h;
    push_quad(
        c - x + y + z,
        c - x - y + z,
        c + x - y + z,
        c + x + y + z,
        color,
        out,
    );
    push_quad(
        c + x + y - z,
        c + x - y - z,
        c - x - y - z,
        c - x + y - z,
        color,
        out,
    );
    push_quad(
        c - x + y - z,
        c - x - y - z,
        c - x - y + z,
        c - x + y + z,
        color,
        out,
    );
    push_quad(
        c + x + y + z,
        c + x - y + z,
        c + x - y - z,
        c + x + y - z,
        color,
        out,
    );
    push_quad(
        c - x + y - z,
        c - x + y + z,
        c + x + y + z,
        c + x + y - z,
        color,
        out,
    );
    push_quad(
        c - x - y + z,
        c - x - y - z,
        c + x - y - z,
        c + x - y + z,
        color,
        out,
    );
}

fn push_bar(
    start: Vec3,
    end: Vec3,
    perp: Vec3,
    normal: Vec3,
    half_w: f32,
    color: u32,
    out: &mut Vec<Vertex>,
) {
    let p = perp * half_w;
    let n = normal * 0.006;
    push_quad(
        start - p - n,
        start + p - n,
        end + p - n,
        end - p - n,
        color,
        out,
    );
}
