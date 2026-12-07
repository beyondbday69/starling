// 3D GUI glue: the Game methods the hook helpers call.
//
// How it works, in one paragraph: when the survival inventory screen
// opens, the glue captures a world Anchor for the panel (in front of
// the player, facing them). The screen then draws itself flat into the
// HUD batch as usual; at the foreground phase the glue warps every
// vertex the screen drew for its panel through the anchor's
// projection, so the finished panel hangs in the world,
// perspective-correct. Mouse presses are claimed at the pre phase
// (the vanilla flat click is cancelled), inverse-mapped through the
// same projection, and submitted as real menu clicks on the next
// tick. All projection math lives in the engine (crate::game::gui3d);
// this file is only the host wiring.

use crate::game::gui3d::aim::{menu_slot_index, slot_at};
use crate::game::gui3d::config::Config;
use crate::game::gui3d::panel::{Anchor, Viewport, GUI_H, GUI_W};
use crate::game::gui3d::vec3::{Basis, Vec3};

pub const ID: &str = "gui3d";
pub const VERSION: &str = "1.0.0";
pub const DESCRIPTION: &str =
    "The inventory screen as a floating 3D panel in the world. Aim with the crosshair, tap to click.";

/// Distances the settings page cycles through, blocks.
const DISTANCES: [f32; 5] = [1.6, 1.9, 2.2, 2.6, 3.2];
/// Tilts the settings page cycles through, degrees.
const TILTS: [f32; 5] = [0.0, 3.0, 6.0, 10.0, 15.0];

/// The mod's settings page state, persisted through the game's
/// per-mod settings store (the sibling mods' pattern).
pub struct Gui3dSettings {
    pub enabled: bool,
    pub distance: f32,
    pub tilt: f32,
}

pub fn settings(get: impl Fn(&str) -> Option<String>) -> Gui3dSettings {
    let enabled = get("enabled").map(|v| v != "false").unwrap_or(true);
    let distance = get("distance")
        .and_then(|v| v.parse().ok())
        .unwrap_or(Config::default().distance);
    let tilt = get("tilt")
        .and_then(|v| v.parse().ok())
        .unwrap_or(Config::default().tilt_x_deg);
    Gui3dSettings {
        enabled,
        distance,
        tilt,
    }
}

impl Gui3dSettings {
    pub fn labels(&self) -> Vec<String> {
        vec![
            format!("3D GUI: {}", if self.enabled { "On" } else { "Off" }),
            format!("Panel distance: {:.1}", self.distance),
            format!("Panel tilt: {:.0} deg", self.tilt),
        ]
    }

    pub fn click(&mut self, button: usize) {
        match button {
            0 => self.enabled = !self.enabled,
            1 => {
                self.distance = cycle(DISTANCES, self.distance);
            }
            2 => {
                self.tilt = cycle(TILTS, self.tilt);
            }
            _ => {}
        }
    }

    pub fn stored(&self) -> Vec<(&'static str, String)> {
        vec![
            ("enabled", self.enabled.to_string()),
            ("distance", self.distance.to_string()),
            ("tilt", self.tilt.to_string()),
        ]
    }

    pub fn config(&self) -> Config {
        Config {
            enabled: self.enabled,
            distance: self.distance,
            tilt_x_deg: self.tilt,
            ..Config::default()
        }
        .clamped()
    }
}

fn cycle(values: [f32; 5], current: f32) -> f32 {
    let mut best = 0usize;
    let mut best_diff = f32::MAX;
    for (i, v) in values.iter().enumerate() {
        let d = (v - current).abs();
        if d < best_diff {
            best_diff = d;
            best = i;
        }
    }
    values[(best + 1) % values.len()]
}

/// One queued click: menu-order slot, right button, shift (quick-move).
type PendingClick = (usize, bool, bool);

/// Glue state shared between the render/input hooks (&self) and the
/// tick (&mut self) that submits the clicks.
pub struct Gui3dState {
    pub anchor: Option<Anchor>,
    pub warp_start: usize,
    pub active: bool,
    pub pending: Vec<PendingClick>,
    /// The panel's real origin in batch coords (from ScreenView.rect)
    /// and the batch size, for the warp and the tap mapping.
    pub origin: [f32; 2],
    pub view_size: [f32; 2],
}

pub static STATE: std::sync::Mutex<Gui3dState> = std::sync::Mutex::new(Gui3dState {
    anchor: None,
    warp_start: 0,
    active: false,
    pending: Vec::new(),
    origin: [0.0, 0.0],
    view_size: [0.0, 0.0],
});

impl<'a> crate::game::Game<'a> {
    /// The camera the last frame drew from (position, basis, fov):
    /// the game's own record, with the live eye/yaw/pitch as fallback.
    fn gui3d_camera(&self) -> Option<(Vec3, Basis, f32)> {
        if let Some((pos, yaw, pitch, fov)) = self.locator_camera {
            return Some((
                Vec3::new(pos[0] as f32, pos[1] as f32, pos[2] as f32),
                Basis::from_yaw_pitch(yaw, pitch),
                fov,
            ));
        }
        let eye = self.eye_position()?;
        Some((
            Vec3::new(eye[0] as f32, eye[1] as f32, eye[2] as f32),
            Basis::from_yaw_pitch(self.yaw, self.pitch),
            70.0,
        ))
    }

    fn gui3d_config(&self) -> Config {
        settings(|key| self.native_setting(ID, key)).config()
    }

    /// Render.Pre: the inventory screen is about to draw. Capture the
    /// world anchor on the first frame and remember where in the batch
    /// the screen's drawing starts.
    pub fn gui3d_render_pre(
        &self,
        draw: &mut crate::hud::HudBatch,
        screen: &crate::game::native_hooks::ScreenView<'_>,
        _canceled: &mut bool,
    ) {
        let mut state = STATE.lock().unwrap();
        if screen.id != "inventory" || screen.menu.is_some() || !self.native_on(ID) {
            state.active = false;
            state.anchor = None;
            return;
        }
        let config = self.gui3d_config();
        if !config.enabled {
            state.active = false;
            state.anchor = None;
            return;
        }
        if state.anchor.is_none() {
            let Some((eye, basis, _fov)) = self.gui3d_camera() else {
                return;
            };
            state.anchor = Some(Anchor::capture(eye, basis, &config));
        }
        state.active = true;
        state.warp_start = draw.vertices.len();
        state.origin = [screen.rect[0], screen.rect[1]];
        state.view_size = [draw.width, draw.height];
    }

    /// Render.Post: warp everything the inventory drew for its panel
    /// through the anchor projection, then mark the crosshair. (Post,
    /// not Foreground: the inventory never reports a Foreground phase.)
    pub fn gui3d_render_post(
        &self,
        draw: &mut crate::hud::HudBatch,
        screen: &crate::game::native_hooks::ScreenView<'_>,
    ) {
        if screen.id != "inventory" || screen.menu.is_some() {
            return;
        }
        let (anchor, start, origin) = {
            let state = STATE.lock().unwrap();
            if !state.active {
                return;
            }
            (state.anchor, state.warp_start, state.origin)
        };
        let Some(anchor) = anchor else { return };
        let Some((eye, basis, fov)) = self.gui3d_camera() else {
            return;
        };
        let view = Viewport {
            width_px: draw.width,
            height_px: draw.height,
            fov_y_deg: fov,
        };
        let panel = anchor.panel();
        if view.panel_corners(eye, basis, &panel).is_none() {
            return; // panel behind the camera this frame: leave it flat
        }
        // GUI coords are batch coords minus the panel's real origin,
        // which the host reports in ScreenView.rect.
        let (ox, oy) = (origin[0], origin[1]);
        const MARGIN: f32 = 24.0;
        let start = start.min(draw.vertices.len());
        for v in &mut draw.vertices[start..] {
            let gx = v.pos[0] - ox;
            let gy = v.pos[1] - oy;
            if gx < -MARGIN || gx > GUI_W + MARGIN || gy < -MARGIN || gy > GUI_H + MARGIN {
                continue;
            }
            let world = panel.gui_to_world((gx, gy));
            if let Some(px) = view.project(eye, basis, world) {
                v.pos = [px.0, px.1];
            }
        }
        // The crosshair is the cursor: a small dot at screen centre.
        let atlas = &self.gui.atlas;
        draw.fill(
            atlas,
            draw.width / 2.0 - 2.0,
            draw.height / 2.0 - 2.0,
            4.0,
            4.0,
            0xFFFF_FFFF,
        );
    }

    /// MouseButtonPressed.Pre: while the panel is up the mod owns
    /// clicks. Cancel the vanilla flat click, inverse-map the tap
    /// through the panel (the crosshair-aimed slot when the tap lands
    /// off-panel), and queue a real menu click for the tick.
    pub fn gui3d_mouse_pre(
        &self,
        screen: &crate::game::native_hooks::ScreenView<'_>,
        button: i32,
        modifiers: u32,
        canceled: &mut bool,
    ) {
        if screen.id != "inventory" {
            return;
        }
        let anchor = {
            let state = STATE.lock().unwrap();
            if !state.active {
                return;
            }
            state.anchor
        };
        let Some(anchor) = anchor else { return };
        *canceled = true;
        let Some((eye, basis, fov)) = self.gui3d_camera() else {
            return;
        };
        let view_size = STATE.lock().unwrap().view_size;
        let view = Viewport {
            width_px: view_size[0],
            height_px: view_size[1],
            fov_y_deg: fov,
        };
        let panel = anchor.panel();
        let gui = view
            .screen_to_gui(eye, basis, &panel, (screen.mouse[0], screen.mouse[1]))
            .or_else(|| {
                view.screen_to_gui(
                    eye,
                    basis,
                    &panel,
                    (view.width_px / 2.0, view.height_px / 2.0),
                )
            });
        let Some(gui) = gui else { return };
        let Some(slot) = slot_at(gui) else { return };
        let shift = modifiers & 0x1 != 0;
        let mut state = STATE.lock().unwrap();
        state
            .pending
            .push((menu_slot_index(slot), button == 1, shift));
    }

    /// The inventory screen closed: drop the anchor and any clicks.
    pub fn gui3d_closing(&self, screen: &crate::game::native_hooks::ScreenView<'_>) {
        if screen.id != "inventory" {
            return;
        }
        let mut state = STATE.lock().unwrap();
        state.active = false;
        state.anchor = None;
        state.pending.clear();
    }

    /// Per tick: submit queued clicks to the player's live menu
    /// through the game's own prediction path.
    pub fn gui3d_tick(&mut self) {
        let pending: Vec<PendingClick> = {
            let mut state = STATE.lock().unwrap();
            std::mem::take(&mut state.pending)
        };
        if pending.is_empty() {
            return;
        }
        let Some(player) = self.local_player() else {
            return;
        };
        let Some(menu) = self.player_container_menu(player) else {
            return;
        };
        for (slot, right, shift) in pending {
            let click = if shift {
                crate::mod_api::MenuClick::QuickMove { slot }
            } else {
                crate::mod_api::MenuClick::Pickup {
                    slot: Some(slot),
                    button: if right {
                        crate::mod_api::MouseButton::Right
                    } else {
                        crate::mod_api::MouseButton::Left
                    },
                }
            };
            self.menu_click(menu, &[click]);
        }
    }
}
