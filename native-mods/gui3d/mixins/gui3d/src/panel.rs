// The floating inventory panel: placement, projection, and input mapping.
//
// The panel is a plane in the world, hung in front of the camera. Drawing
// needs its four corners in screen pixels; clicking needs the exact
// inverse - a screen tap back to inventory GUI coordinates. The old
// spatial GUI's inventory bug (slots unclickable) was a broken inverse,
// so both directions live here together and are roundtrip-tested.

use crate::config::Config;
use crate::vec3::{Basis, Vec3};

/// Vanilla inventory panel size, GUI units.
pub const GUI_W: f32 = 176.0;
pub const GUI_H: f32 = 166.0;

/// Fraction of the visible height the panel occupies at its distance.
const HEIGHT_FILL: f32 = 0.62;

/// A placed panel for one frame.
#[derive(Clone, Copy, Debug)]
pub struct Panel {
    pub center: Vec3,
    pub basis: Basis,
    /// World-space size of the panel plane.
    pub width: f32,
    pub height: f32,
}

/// The panel's fixed place in the world, captured the moment the
/// inventory opens. The panel floats where it was opened: it does NOT
/// follow the camera. Looking around afterwards only changes how the
/// anchored panel is projected and tapped, never where it hangs.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub center: Vec3,
    pub basis: Basis,
    pub width: f32,
    pub height: f32,
}

impl Anchor {
    /// Capture the anchor from the camera at open time: in front of the
    /// player, facing them, at the configured distance.
    pub fn capture(camera_pos: Vec3, camera: Basis, config: &Config) -> Self {
        let placed = Panel::place(camera_pos, camera, config, (0.0, 0.0));
        Self {
            center: placed.center,
            basis: placed.basis,
            width: placed.width,
            height: placed.height,
        }
    }

    /// The panel as anchored - the same plane every frame while open.
    pub fn panel(&self) -> Panel {
        Panel {
            center: self.center,
            basis: self.basis,
            width: self.width,
            height: self.height,
        }
    }
}

impl Panel {
    /// Compute a placement from a camera. Used once, at open time, to
    /// capture the world `Anchor`; the panel is never re-placed while the
    /// inventory stays open.
    ///
    /// `cursor_norm` is the pointer position in -1..=1 across the screen;
    /// it drifts the panel by `config.parallax` for the 3D feel.
    pub fn place(camera_pos: Vec3, camera: Basis, config: &Config, cursor_norm: (f32, f32)) -> Self {
        let basis = camera.tilted(config.tilt_x_deg, config.tilt_y_deg);
        let drift = camera
            .right
            .scale(-cursor_norm.0 * config.parallax * 0.08)
            .add(camera.up.scale(cursor_norm.1 * config.parallax * 0.08));
        let center = camera_pos
            .add(camera.forward.scale(config.distance))
            .add(drift);
        // World height from a unit-height panel at distance 1, scaled:
        // height grows with distance so the on-screen size stays constant.
        let height = HEIGHT_FILL * config.distance;
        let width = height * (GUI_W / GUI_H);
        Self {
            center,
            basis,
            width,
            height,
        }
    }

    /// World position of a panel-local point; local (0,0) is the centre,
    /// x right, y up, in world units.
    pub fn local_to_world(&self, local: (f32, f32)) -> Vec3 {
        self.center
            .add(self.basis.right.scale(local.0))
            .add(self.basis.up.scale(local.1))
    }

    /// GUI coordinates (0..176, 0..166, origin top-left as screens use)
    /// to world position on the panel.
    pub fn gui_to_world(&self, gui: (f32, f32)) -> Vec3 {
        let local = (
            (gui.0 / GUI_W - 0.5) * self.width,
            (0.5 - gui.1 / GUI_H) * self.height,
        );
        self.local_to_world(local)
    }
}

/// Pinhole camera used for projection both ways.
#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub width_px: f32,
    pub height_px: f32,
    pub fov_y_deg: f32,
}

impl Viewport {
    fn tan_half_fov_y(&self) -> f32 {
        (self.fov_y_deg.to_radians() * 0.5).tan()
    }

    fn tan_half_fov_x(&self) -> f32 {
        self.tan_half_fov_y() * (self.width_px / self.height_px)
    }

    /// Project a world point to screen pixels; `None` when behind the camera.
    pub fn project(&self, camera_pos: Vec3, camera: Basis, world: Vec3) -> Option<(f32, f32)> {
        let rel = world.sub(camera_pos);
        let cz = rel.dot(camera.forward);
        if cz <= 0.05 {
            return None;
        }
        let cx = rel.dot(camera.right);
        let cy = rel.dot(camera.up);
        let ndc_x = (cx / cz) / self.tan_half_fov_x();
        let ndc_y = (cy / cz) / self.tan_half_fov_y();
        Some((
            (ndc_x * 0.5 + 0.5) * self.width_px,
            (0.5 - ndc_y * 0.5) * self.height_px,
        ))
    }

    /// The panel's four corners in screen pixels, GUI order:
    /// top-left, top-right, bottom-right, bottom-left. `None` if any
    /// corner is behind the camera (panel not drawable this frame).
    pub fn panel_corners(
        &self,
        camera_pos: Vec3,
        camera: Basis,
        panel: &Panel,
    ) -> Option<[(f32, f32); 4]> {
        let gui_corners = [(0.0, 0.0), (GUI_W, 0.0), (GUI_W, GUI_H), (0.0, GUI_H)];
        let mut out = [(0.0, 0.0); 4];
        for (i, g) in gui_corners.iter().enumerate() {
            out[i] = self.project(camera_pos, camera, panel.gui_to_world(*g))?;
        }
        Some(out)
    }

    /// Inverse of the whole chain: a screen pixel back to inventory GUI
    /// coordinates, or `None` when the tap misses the panel. This is the
    /// mapping clicks and touches must use while the panel is shown.
    pub fn screen_to_gui(
        &self,
        camera_pos: Vec3,
        camera: Basis,
        panel: &Panel,
        screen_px: (f32, f32),
    ) -> Option<(f32, f32)> {
        let ndc_x = (screen_px.0 / self.width_px) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_px.1 / self.height_px) * 2.0;
        let dir = camera
            .forward
            .add(camera.right.scale(ndc_x * self.tan_half_fov_x()))
            .add(camera.up.scale(ndc_y * self.tan_half_fov_y()));
        // Intersect the ray with the panel plane.
        let normal = panel.basis.forward;
        let denom = dir.dot(normal);
        if denom.abs() <= f32::EPSILON {
            return None;
        }
        let t = panel.center.sub(camera_pos).dot(normal) / denom;
        if t <= 0.0 {
            return None;
        }
        let hit = camera_pos.add(dir.scale(t));
        let rel = hit.sub(panel.center);
        let lx = rel.dot(panel.basis.right);
        let ly = rel.dot(panel.basis.up);
        let gui = (
            (lx / panel.width + 0.5) * GUI_W,
            (0.5 - ly / panel.height) * GUI_H,
        );
        // Edge tolerance: a tap exactly on the panel border must still
        // land in the edge slot, so accept a hair outside and clamp in.
        const EDGE: f32 = 0.05;
        if gui.0 >= -EDGE && gui.0 <= GUI_W + EDGE && gui.1 >= -EDGE && gui.1 <= GUI_H + EDGE {
            Some((gui.0.clamp(0.0, GUI_W), gui.1.clamp(0.0, GUI_H)))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Vec3, Basis, Viewport, Panel) {
        let cam_pos = Vec3::new(0.0, 1.62, 0.0);
        let cam = Basis::from_yaw_pitch(0.0, 0.0);
        let view = Viewport {
            width_px: 1920.0,
            height_px: 1080.0,
            fov_y_deg: 70.0,
        };
        let panel = Panel::place(cam_pos, cam, &Config::default(), (0.0, 0.0));
        (cam_pos, cam, view, panel)
    }

    #[test]
    fn centre_of_panel_projects_to_centre_of_screen() {
        let (pos, cam, view, panel) = setup();
        let c = view
            .project(pos, cam, panel.gui_to_world((GUI_W / 2.0, GUI_H / 2.0)))
            .expect("centre visible");
        assert!((c.0 - 960.0).abs() < 0.5);
        assert!((c.1 - 540.0).abs() < 0.5);
    }

    #[test]
    fn screen_to_gui_roundtrips_everywhere_on_the_panel() {
        let (pos, cam, view, panel) = setup();
        for gx in [0.0, 8.0, 44.0, 88.0, 131.0, 176.0] {
            for gy in [0.0, 17.0, 83.0, 120.0, 166.0] {
                let px = view
                    .project(pos, cam, panel.gui_to_world((gx, gy)))
                    .expect("panel point visible");
                let back = view
                    .screen_to_gui(pos, cam, &panel, px)
                    .expect("tap lands on panel");
                assert!((back.0 - gx).abs() < 0.05, "x: {gx} -> {back:?}");
                assert!((back.1 - gy).abs() < 0.05, "y: {gy} -> {back:?}");
            }
        }
    }

    #[test]
    fn roundtrip_holds_with_tilt_parallax_and_turned_camera() {
        let pos = Vec3::new(3.0, 1.62, -7.0);
        let cam = Basis::from_yaw_pitch(137.0, -12.0);
        let view = Viewport {
            width_px: 2400.0,
            height_px: 1080.0,
            fov_y_deg: 75.0,
        };
        let panel = Panel::place(pos, cam, &Config::default(), (0.6, -0.4));
        for (gx, gy) in [(0.0, 0.0), (176.0, 166.0), (90.0, 40.0), (20.0, 150.0)] {
            let px = view
                .project(pos, cam, panel.gui_to_world((gx, gy)))
                .expect("panel point visible");
            let back = view
                .screen_to_gui(pos, cam, &panel, px)
                .expect("tap lands on panel");
            assert!((back.0 - gx).abs() < 0.05, "x: {gx} -> {back:?}");
            assert!((back.1 - gy).abs() < 0.05, "y: {gy} -> {back:?}");
        }
    }

    #[test]
    fn anchored_panel_stays_in_the_world_when_the_camera_moves() {
        // Open the inventory facing south at spawn...
        let open_pos = Vec3::new(0.0, 1.62, 0.0);
        let open_cam = Basis::from_yaw_pitch(0.0, 0.0);
        let anchor = Anchor::capture(open_pos, open_cam, &Config::default());
        // ...then the player turns 40 degrees and steps sideways.
        let view_pos = Vec3::new(0.8, 1.62, -0.5);
        let view_cam = Basis::from_yaw_pitch(40.0, 5.0);
        let view = Viewport {
            width_px: 1920.0,
            height_px: 1080.0,
            fov_y_deg: 70.0,
        };
        let panel = anchor.panel();
        // The panel did not move with the camera.
        assert_eq!(panel.center, anchor.center);
        // And from the new viewpoint, taps still land on the right slots.
        for (gx, gy) in [(8.0, 8.0), (88.0, 83.0), (168.0, 150.0)] {
            let px = view
                .project(view_pos, view_cam, panel.gui_to_world((gx, gy)))
                .expect("anchored panel still visible");
            let back = view
                .screen_to_gui(view_pos, view_cam, &panel, px)
                .expect("tap lands on panel");
            assert!((back.0 - gx).abs() < 0.05, "x: {gx} -> {back:?}");
            assert!((back.1 - gy).abs() < 0.05, "y: {gy} -> {back:?}");
        }
    }

    #[test]
    fn taps_off_the_panel_miss() {
        let (pos, cam, view, panel) = setup();
        // Top-left corner of the screen is well off the panel.
        assert!(view.screen_to_gui(pos, cam, &panel, (4.0, 4.0)).is_none());
    }

    #[test]
    fn corners_come_out_in_gui_order() {
        let (pos, cam, view, panel) = setup();
        let c = view.panel_corners(pos, cam, &panel).expect("corners visible");
        assert!(c[0].0 < c[1].0 && c[0].1 < c[3].1, "tl < tr, tl above bl");
        assert!(c[2].0 > c[3].0 && c[2].1 > c[1].1, "br right of bl, below tr");
    }
}

