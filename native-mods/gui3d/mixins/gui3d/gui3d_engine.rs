// GENERATED FILE - do not edit by hand.
//
// This is the Gui3d engine, amalgamated from the module tree under
// `mixins/gui3d/src/` (the canonical source: it mirrors the Java
// packages and is what `cargo test` runs against) into the single
// self-contained file a support module must be. Regenerate with:
//
//     python3 tools/amalgamate.py
//
// The transform and its path rewrites are documented in that script.
// 3D GUI engine: renders the inventory screen as a floating 3D panel.
//
// The tree is written as many small modules mirroring the mod's concerns:
//   config  - user settings (tilt, distance, parallax) and their defaults
//   vec3    - the small amount of 3D math the panel needs
//   panel   - panel placement in front of the camera, perspective
//             projection to screen corners, and the inverse mapping that
//             turns a screen tap back into inventory GUI coordinates
//
// The game-facing glue lives in ../runtime.rs and the generated
// single-file module ../gui3d_engine.rs (see ../../tools/amalgamate.py);
// this tree is the source of truth and what `cargo test` exercises.

pub mod aim {
// Aim-by-crosshair: the "aiming bot" cursor for the world panel.
//
// The panel floats in the world, so there is no free mouse cursor over
// it. Instead the player aims the crosshair at the panel - the slot
// under the crosshair is the active one, and a tap/click clicks that
// slot. All of it is the panel's inverse mapping evaluated at the
// centre of the screen, plus the vanilla inventory's slot layout.

use crate::game::gui3d::panel::{Panel, Viewport, GUI_H, GUI_W};
use crate::game::gui3d::vec3::{Basis, Vec3};

/// The GUI point currently under the crosshair, if the player is aiming
/// at the panel at all.
pub fn crosshair_gui(
    viewport: &Viewport,
    camera_pos: Vec3,
    camera: Basis,
    panel: &Panel,
) -> Option<(f32, f32)> {
    viewport.screen_to_gui(
        camera_pos,
        camera,
        panel,
        (viewport.width_px / 2.0, viewport.height_px / 2.0),
    )
}

/// One inventory slot, addressed the way the game addresses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotRef {
    /// Armour slots, head to boots.
    Armor(u8),
    /// The 2x2 crafting grid, row-major.
    CraftInput(u8),
    CraftResult,
    /// Main inventory: index 0..27 (row-major from the top row).
    Main(u8),
    /// Hotbar: index 0..9.
    Hotbar(u8),
    /// The offhand slot.
    Offhand,
}

/// Slot rectangles of the vanilla inventory panel, GUI units:
/// (SlotRef, x, y) of each slot's top-left corner; slots are 18px pitch,
/// 16px face. Kept as data so the creative tab can reuse the same shape.
fn slot_origins() -> [ (SlotRef, f32, f32); 46 ] {
    let mut out = [(SlotRef::Offhand, 0.0, 0.0); 46];
    let mut i = 0;
    let mut push = |s: SlotRef, x: f32, y: f32| {
        out[i] = (s, x, y);
        i += 1;
    };
    // Armour: x 8, y 8/26/44/62.
    for a in 0..4u8 {
        push(SlotRef::Armor(a), 8.0, 8.0 + 18.0 * a as f32);
    }
    // Offhand sits beside the armour column.
    push(SlotRef::Offhand, 77.0, 62.0);
    // Crafting 2x2 at x 98/116, y 18/36; result at 154, 28.
    for r in 0..2u8 {
        for c in 0..2u8 {
            push(
                SlotRef::CraftInput(r * 2 + c),
                98.0 + 18.0 * c as f32,
                18.0 + 18.0 * r as f32,
            );
        }
    }
    push(SlotRef::CraftResult, 154.0, 28.0);
    // Main inventory: 3 rows of 9 at y 84/102/120, x from 8.
    for r in 0..3u8 {
        for c in 0..9u8 {
            push(
                SlotRef::Main(r * 9 + c),
                8.0 + 18.0 * c as f32,
                84.0 + 18.0 * r as f32,
            );
        }
    }
    // Hotbar row at y 142.
    for c in 0..9u8 {
        push(SlotRef::Hotbar(c), 8.0 + 18.0 * c as f32, 142.0);
    }
    out
}

/// The slot under a GUI point, or `None` in the gaps between slots -
/// aiming at a gap selects nothing, exactly like hovering a gap with a
/// mouse.
pub fn slot_at(gui: (f32, f32)) -> Option<SlotRef> {
    if gui.0 < 0.0 || gui.0 > GUI_W || gui.1 < 0.0 || gui.1 > GUI_H {
        return None;
    }
    for (slot, x, y) in slot_origins() {
        if gui.0 >= x && gui.0 < x + 16.0 && gui.1 >= y && gui.1 < y + 16.0 {
            return Some(slot);
        }
    }
    None
}

/// The slot the crosshair is aiming at right now - the composition the
/// glue calls once per frame while the inventory is open.
pub fn aimed_slot(
    viewport: &Viewport,
    camera_pos: Vec3,
    camera: Basis,
    panel: &Panel,
) -> Option<SlotRef> {
    slot_at(crosshair_gui(viewport, camera_pos, camera, panel)?)
}

/// The menu-order index of a slot, as the game's container clicks
/// address them: 0 craft result, 1..5 crafting grid, 5..9 armour,
/// 9..36 main inventory, 36..45 hotbar, 45 offhand.
pub fn menu_slot_index(slot: SlotRef) -> usize {
    match slot {
        SlotRef::CraftResult => 0,
        SlotRef::CraftInput(i) => 1 + i as usize,
        SlotRef::Armor(i) => 5 + i as usize,
        SlotRef::Main(i) => 9 + i as usize,
        SlotRef::Hotbar(i) => 36 + i as usize,
        SlotRef::Offhand => 45,
    }
}

#[cfg(test)]
mod tests {{
    use super::*;
    use crate::game::gui3d::config::Config;
    use crate::game::gui3d::panel::Anchor;

    #[test]
    fn slot_centres_hit_their_slots() {
        // Centres are origin + 8 (half the 16px face).
        assert_eq!(slot_at((16.0, 16.0)), Some(SlotRef::Armor(0)));
        assert_eq!(slot_at((85.0, 70.0)), Some(SlotRef::Offhand));
        assert_eq!(slot_at((106.0, 26.0)), Some(SlotRef::CraftInput(0)));
        assert_eq!(slot_at((162.0, 36.0)), Some(SlotRef::CraftResult));
        assert_eq!(slot_at((16.0, 92.0)), Some(SlotRef::Main(0)));
        assert_eq!(slot_at((160.0, 128.0)), Some(SlotRef::Main(26)));
        assert_eq!(slot_at((16.0, 150.0)), Some(SlotRef::Hotbar(0)));
        assert_eq!(slot_at((160.0, 150.0)), Some(SlotRef::Hotbar(8)));
    }

    #[test]
    fn gaps_and_outside_select_nothing() {
        assert_eq!(slot_at((25.0, 92.0)), None); // 2px gap between slots
        assert_eq!(slot_at((88.0, 83.0)), None); // panel centre, no slot
        assert_eq!(slot_at((200.0, 90.0)), None); // off the panel
    }

    #[test]
    fn menu_indices_match_the_vanilla_menu_order() {
        assert_eq!(menu_slot_index(SlotRef::CraftResult), 0);
        assert_eq!(menu_slot_index(SlotRef::CraftInput(3)), 4);
        assert_eq!(menu_slot_index(SlotRef::Armor(0)), 5);
        assert_eq!(menu_slot_index(SlotRef::Armor(3)), 8);
        assert_eq!(menu_slot_index(SlotRef::Main(0)), 9);
        assert_eq!(menu_slot_index(SlotRef::Main(26)), 35);
        assert_eq!(menu_slot_index(SlotRef::Hotbar(0)), 36);
        assert_eq!(menu_slot_index(SlotRef::Hotbar(8)), 44);
        assert_eq!(menu_slot_index(SlotRef::Offhand), 45);
    }

    #[test]
    fn crosshair_aims_at_the_slot_in_front_of_the_player() {
        let pos = Vec3::new(0.0, 1.62, 0.0);
        let cam = Basis::from_yaw_pitch(0.0, 0.0);
        let view = Viewport {
            width_px: 1920.0,
            height_px: 1080.0,
            fov_y_deg: 70.0,
        };
        let panel = Anchor::capture(pos, cam, &Config::default()).panel();
        // Crosshair is the screen centre = panel centre = GUI (88, 83),
        // which is a gap - aiming there selects nothing...
        assert_eq!(aimed_slot(&view, pos, cam, &panel), None);
        // ...and the centre mapping itself is exact.
        let gui = crosshair_gui(&view, pos, cam, &panel).expect("panel ahead");
        assert!((gui.0 - 88.0).abs() < 0.05 && (gui.1 - 83.0).abs() < 0.05);
    }
}
}
pub mod config {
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
mod tests {{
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
}
pub mod panel {
// The floating inventory panel: placement, projection, and input mapping.
//
// The panel is a plane in the world, hung in front of the camera. Drawing
// needs its four corners in screen pixels; clicking needs the exact
// inverse - a screen tap back to inventory GUI coordinates. The old
// spatial GUI's inventory bug (slots unclickable) was a broken inverse,
// so both directions live here together and are roundtrip-tested.

use crate::game::gui3d::config::Config;
use crate::game::gui3d::vec3::{Basis, Vec3};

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
mod tests {{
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
}
pub mod vec3 {
// Minimal 3D vector math for panel placement and projection.
// Kept dependency-free so the engine tree tests anywhere.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len <= f32::EPSILON {
            Self::ZERO
        } else {
            self.scale(1.0 / len)
        }
    }
}

/// Camera orientation basis derived from yaw/pitch, Minecraft convention:
/// yaw 0 faces +Z (south), pitch 0 is level, positive pitch looks down.
#[derive(Clone, Copy, Debug)]
pub struct Basis {
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

impl Basis {
    pub fn from_yaw_pitch(yaw_deg: f32, pitch_deg: f32) -> Self {
        let yaw = yaw_deg.to_radians();
        let pitch = pitch_deg.to_radians();
        let forward = Vec3::new(
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        )
        .normalized();
        let right = Vec3::new(-yaw.cos(), 0.0, -yaw.sin()).normalized();
        let up = right.cross(forward).normalized();
        Self {
            forward,
            right,
            up,
        }
    }

    /// Rotate this basis by extra tilt angles (degrees): pitch about the
    /// right axis, yaw about the up axis. This is how the panel gets its
    /// styled lean on top of the camera direction.
    pub fn tilted(self, tilt_x_deg: f32, tilt_y_deg: f32) -> Self {
        let rotate = |v: Vec3, axis: Vec3, deg: f32| {
            let a = deg.to_radians();
            let (s, c) = (a.sin(), a.cos());
            // Rodrigues' rotation formula.
            v.scale(c)
                .add(axis.cross(v).scale(s))
                .add(axis.scale(axis.dot(v) * (1.0 - c)))
        };
        let after_yaw = Self {
            forward: rotate(self.forward, self.up, tilt_y_deg),
            right: rotate(self.right, self.up, tilt_y_deg),
            up: self.up,
        };
        Self {
            forward: rotate(after_yaw.forward, after_yaw.right, tilt_x_deg),
            right: after_yaw.right,
            up: rotate(after_yaw.up, after_yaw.right, tilt_x_deg),
        }
    }
}

#[cfg(test)]
mod tests {{
    use super::*;

    fn approx(a: Vec3, b: Vec3) -> bool {
        (a.x - b.x).abs() < 1e-5 && (a.y - b.y).abs() < 1e-5 && (a.z - b.z).abs() < 1e-5
    }

    #[test]
    fn level_camera_faces_south() {
        let b = Basis::from_yaw_pitch(0.0, 0.0);
        assert!(approx(b.forward, Vec3::new(0.0, 0.0, 1.0)));
        assert!(approx(b.up, Vec3::new(0.0, 1.0, 0.0)));
    }

    #[test]
    fn basis_stays_orthonormal_under_tilt() {
        let b = Basis::from_yaw_pitch(137.0, -22.0).tilted(6.0, -11.0);
        assert!((b.forward.length() - 1.0).abs() < 1e-4);
        assert!((b.right.length() - 1.0).abs() < 1e-4);
        assert!((b.up.length() - 1.0).abs() < 1e-4);
        assert!(b.forward.dot(b.right).abs() < 1e-4);
        assert!(b.forward.dot(b.up).abs() < 1e-4);
    }
}
}
