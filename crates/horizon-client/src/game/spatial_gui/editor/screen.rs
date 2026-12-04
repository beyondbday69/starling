//! Full 3D visual editor screen (`EditorScreen.java`), with toolbar, sliders, profile dropdown,
//! undo/redo, grid/preview toggles, and 3D gizmo interaction.

use super::gizmo::EditorGizmo;
use super::history::EditorHistory;
use super::mode::EditorMode;
use super::profiles::EditorProfiles;
use super::widgets::{EditorHelp, EditorSlider};
use crate::game::spatial_gui::config::{SpatialGuiConfig, ViewMode};
use crate::game::spatial_gui::lang;
use crate::game::spatial_gui::profiles::ConfigManager;
use glam::Mat4;
use horizon_client::{
    hud::{HudAtlas, HudBatch, rgba},
    ui,
};
use std::path::Path;
use winit::keyboard::KeyCode;

const MARGIN: f32 = 8.0;
const BTN_H: f32 = 20.0;
const BTN_GAP: f32 = 4.0;

#[derive(Clone, Debug)]
pub struct EditorScreen {
    pub mode: EditorMode,
    pub gizmo: EditorGizmo,
    pub history: EditorHistory,
    pub profiles: EditorProfiles,
    pub help: EditorHelp,
    pub dropdown_open: bool,
    pub sliders: [EditorSlider; 8],
    pub gui_width: f32,
    pub gui_height: f32,
}

impl Default for EditorScreen {
    fn default() -> Self {
        Self {
            mode: EditorMode::default(),
            gizmo: EditorGizmo::default(),
            history: EditorHistory::default(),
            profiles: EditorProfiles::default(),
            help: EditorHelp::default(),
            dropdown_open: false,
            sliders: [
                EditorSlider::new(
                    "yacl3.config.spatial-gui:config.screenDistance",
                    0.4,
                    8.0,
                    2.0,
                ),
                EditorSlider::new("yacl3.config.spatial-gui:config.screenScale", 0.2, 4.0, 0.9),
                EditorSlider::new(
                    "yacl3.config.spatial-gui:config.screenSideOffset",
                    -5.0,
                    5.0,
                    0.0,
                ),
                EditorSlider::new(
                    "yacl3.config.spatial-gui:config.screenHeightOffset",
                    -5.0,
                    5.0,
                    0.0,
                ),
                EditorSlider::new(
                    "yacl3.config.spatial-gui:config.screenYawOffset",
                    -180.0,
                    180.0,
                    0.0,
                ),
                EditorSlider::new(
                    "yacl3.config.spatial-gui:config.screenPitchOffset",
                    -90.0,
                    90.0,
                    0.0,
                ),
                EditorSlider::new(
                    "yacl3.config.spatial-gui:config.thirdPersonCurvedScreenArcDegrees",
                    -180.0,
                    180.0,
                    50.0,
                ),
                EditorSlider::new(
                    "yacl3.config.spatial-gui:config.screenAlpha",
                    0.05,
                    1.0,
                    1.0,
                ),
            ],
            gui_width: 480.0,
            gui_height: 270.0,
        }
    }
}

impl EditorScreen {
    pub fn open(&mut self, mgr: &mut ConfigManager, cfg: &mut SpatialGuiConfig, game_dir: &Path) {
        self.mode.enter();
        self.gizmo.reset();
        self.history.reset();
        self.profiles.begin(mgr);
        self.help.begin(cfg, game_dir);
        self.dropdown_open = false;
        let active = mgr.editor_config.as_ref().unwrap_or(cfg);
        self.sync_sliders(active);
    }

    pub fn close(&mut self, mgr: &mut ConfigManager, cfg: &mut SpatialGuiConfig, game_dir: &Path) {
        self.profiles.end(mgr, cfg, game_dir);
        self.mode.exit();
        self.gizmo.reset();
        self.dropdown_open = false;
    }

    pub fn sync_sliders(&mut self, cfg: &SpatialGuiConfig) {
        let fp = cfg.view_mode == ViewMode::FirstPerson;
        if fp {
            self.sliders[0].sync(cfg.first_person_screen_distance);
            self.sliders[1].sync(cfg.first_person_screen_scale);
            self.sliders[2].sync(cfg.first_person_screen_side_offset);
            self.sliders[3].sync(cfg.first_person_screen_height_offset);
            self.sliders[4].sync(cfg.first_person_screen_yaw_offset);
            self.sliders[5].sync(cfg.first_person_screen_pitch_offset);
            self.sliders[6].sync(cfg.first_person_curved_screen_arc_degrees);
        } else {
            self.sliders[0].sync(cfg.screen_distance);
            self.sliders[1].sync(cfg.screen_scale);
            self.sliders[2].sync(cfg.screen_side_offset);
            self.sliders[3].sync(cfg.screen_height_offset);
            self.sliders[4].sync(cfg.screen_yaw_offset);
            self.sliders[5].sync(cfg.screen_pitch_offset);
            self.sliders[6].sync(cfg.third_person_curved_screen_arc_degrees);
        }
        self.sliders[7].sync(cfg.screen_alpha);
    }

    fn apply_slider(idx: usize, val: f32, cfg: &mut SpatialGuiConfig) {
        let fp = cfg.view_mode == ViewMode::FirstPerson;
        match (idx, fp) {
            (0, true) => cfg.first_person_screen_distance = val,
            (0, false) => cfg.screen_distance = val,
            (1, true) => cfg.first_person_screen_scale = val,
            (1, false) => cfg.screen_scale = val,
            (2, true) => cfg.first_person_screen_side_offset = val,
            (2, false) => cfg.screen_side_offset = val,
            (3, true) => cfg.first_person_screen_height_offset = val,
            (3, false) => cfg.screen_height_offset = val,
            (4, true) => cfg.first_person_screen_yaw_offset = val,
            (4, false) => cfg.screen_yaw_offset = val,
            (5, true) => cfg.first_person_screen_pitch_offset = val,
            (5, false) => cfg.screen_pitch_offset = val,
            (6, true) => cfg.first_person_curved_screen_arc_degrees = val,
            (6, false) => cfg.third_person_curved_screen_arc_degrees = val,
            (7, _) => cfg.screen_alpha = val,
            _ => {}
        }
        cfg.clamp();
    }

    fn layout_sliders(&mut self, gui_w: f32, gui_h: f32) {
        self.gui_width = gui_w;
        self.gui_height = gui_h;
        let x = MARGIN;
        let mut y = MARGIN + BTN_H + 6.0;
        for s in &mut self.sliders {
            s.x = x;
            s.y = y;
            s.w = 148.0;
            s.h = 18.0;
            y += 20.0;
        }
    }

    pub fn draw(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        mgr: &ConfigManager,
        base: &SpatialGuiConfig,
        mx: f32,
        my: f32,
    ) {
        let gw = batch.width;
        let gh = batch.height;
        self.layout_sliders(gw, gh);
        let cfg = mgr.editor_config.as_ref().unwrap_or(base);
        self.sync_sliders(cfg);

        // Top-left toolbar: Done, ViewMode, Grid, Preview, Undo, Redo, Reset, ?
        let mut bx = MARGIN;
        let done_w = 54.0;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx,
            MARGIN,
            done_w,
            BTN_H,
            &lang::tr("spatial-gui.editor.done"),
            true,
            in_rect(mx, my, bx, MARGIN, done_w, BTN_H),
        );
        bx += done_w + BTN_GAP;

        let mode_label = lang::tr(cfg.view_mode.translation_key());
        let mode_w = 88.0;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx,
            MARGIN,
            mode_w,
            BTN_H,
            &mode_label,
            true,
            in_rect(mx, my, bx, MARGIN, mode_w, BTN_H),
        );
        bx += mode_w + BTN_GAP;

        let grid_w = 52.0;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx,
            MARGIN,
            grid_w,
            BTN_H,
            &lang::tr(if self.mode.grid_enabled {
                "spatial-gui.editor.grid_on"
            } else {
                "spatial-gui.editor.grid_off"
            }),
            true,
            in_rect(mx, my, bx, MARGIN, grid_w, BTN_H),
        );
        bx += grid_w + BTN_GAP;

        let undo_w = 46.0;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx,
            MARGIN,
            undo_w,
            BTN_H,
            &lang::tr("spatial-gui.editor.undo"),
            self.history.can_undo(),
            in_rect(mx, my, bx, MARGIN, undo_w, BTN_H),
        );
        bx += undo_w + BTN_GAP;

        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx,
            MARGIN,
            undo_w,
            BTN_H,
            &lang::tr("spatial-gui.editor.redo"),
            self.history.can_redo(),
            in_rect(mx, my, bx, MARGIN, undo_w, BTN_H),
        );
        bx += undo_w + BTN_GAP;

        let help_w = 20.0;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx,
            MARGIN,
            help_w,
            BTN_H,
            "?",
            true,
            in_rect(mx, my, bx, MARGIN, help_w, BTN_H),
        );

        // Top-right profile dropdown
        let dd_w = 140.0;
        let dd_x = gw - MARGIN - dd_w;
        let header_lbl = format!(
            "({}) {} {}",
            self.profiles.selected + 1,
            EditorProfiles::label(mgr, self.profiles.selected),
            if self.dropdown_open { "▲" } else { "▼" }
        );
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            dd_x,
            MARGIN,
            dd_w,
            BTN_H,
            &header_lbl,
            true,
            in_rect(mx, my, dd_x, MARGIN, dd_w, BTN_H),
        );
        if self.dropdown_open {
            let count = EditorProfiles::count(mgr);
            for i in 0..count {
                let ry = MARGIN + (i + 1) as f32 * BTN_H;
                let lbl = format!("({}) {}", i + 1, EditorProfiles::label(mgr, i));
                crate::game::spatial_gui::util::draw_button(
                    batch,
                    atlas,
                    dd_x,
                    ry,
                    dd_w,
                    BTN_H,
                    &lbl,
                    i != self.profiles.selected,
                    in_rect(mx, my, dd_x, ry, dd_w, BTN_H),
                );
            }
            if EditorProfiles::can_add(mgr) {
                let ry = MARGIN + (count + 1) as f32 * BTN_H;
                crate::game::spatial_gui::util::draw_button(
                    batch,
                    atlas,
                    dd_x,
                    ry,
                    dd_w,
                    BTN_H,
                    &lang::tr("spatial-gui.editor.dropdown.add_profile"),
                    true,
                    in_rect(mx, my, dd_x, ry, dd_w, BTN_H),
                );
            }
        }

        // Sliders panel on left
        if !self.mode.preview_mode {
            for s in &self.sliders {
                s.draw(batch, atlas, mx, my, self.mode.cursor_free);
            }
        }

        // Bottom hint bar
        let hint = lang::tr("spatial-gui.editor.hint.controls");
        batch.fill(atlas, 0.0, gh - 14.0, gw, 14.0, rgba(0, 0, 0, 140));
        batch.text(atlas, &hint, MARGIN, gh - 11.0, 0xFFD0_D8E4, true);

        self.help.draw(batch, atlas, mx, my);
    }

    pub fn mouse_move(
        &mut self,
        mx: f32,
        my: f32,
        nx: f32,
        ny: f32,
        inv_view_proj: Option<Mat4>,
        quad: Option<&crate::game::spatial_gui::util::QuadBasis>,
        mgr: &mut ConfigManager,
        base: &mut SpatialGuiConfig,
    ) {
        let cfg = mgr.editor_config.as_mut().unwrap_or(base);
        let fp = cfg.view_mode == ViewMode::FirstPerson;
        for (idx, s) in self.sliders.iter_mut().enumerate() {
            if s.dragging {
                let v = s.set_from_cursor(mx);
                Self::apply_slider(idx, v, cfg);
                return;
            }
        }
        if self.gizmo.is_dragging() {
            self.gizmo.drag(cfg, fp, nx, ny);
            return;
        }
        if let (Some(ivp), Some(q)) = (inv_view_proj, quad) {
            self.gizmo.update_hover(ivp, q, nx, ny);
        }
    }

    /// Handles a mouse click; returns `Some(true)` if the editor should close.
    pub fn mouse_click(
        &mut self,
        pressed: bool,
        mx: f32,
        my: f32,
        nx: f32,
        ny: f32,
        mgr: &mut ConfigManager,
        base: &mut SpatialGuiConfig,
        game_dir: &Path,
    ) -> bool {
        if !pressed {
            for s in &mut self.sliders {
                s.dragging = false;
            }
            self.gizmo.end_drag();
            return false;
        }
        if self.help.open {
            self.help.click(self.gui_width, self.gui_height, mx, my);
            return false;
        }

        // Toolbar buttons
        let mut bx = MARGIN;
        let done_w = 54.0;
        if in_rect(mx, my, bx, MARGIN, done_w, BTN_H) {
            return true;
        }
        bx += done_w + BTN_GAP;

        let mode_w = 88.0;
        if in_rect(mx, my, bx, MARGIN, mode_w, BTN_H) {
            let cfg = mgr.editor_config.as_mut().unwrap_or(base);
            self.history.checkpoint(cfg);
            cfg.view_mode = cfg.view_mode.cycle();
            return false;
        }
        bx += mode_w + BTN_GAP;

        let grid_w = 52.0;
        if in_rect(mx, my, bx, MARGIN, grid_w, BTN_H) {
            self.mode.toggle_grid();
            return false;
        }
        bx += grid_w + BTN_GAP;

        let undo_w = 46.0;
        if in_rect(mx, my, bx, MARGIN, undo_w, BTN_H) {
            let cfg = mgr.editor_config.as_mut().unwrap_or(base);
            self.history.undo(cfg);
            return false;
        }
        bx += undo_w + BTN_GAP;

        if in_rect(mx, my, bx, MARGIN, undo_w, BTN_H) {
            let cfg = mgr.editor_config.as_mut().unwrap_or(base);
            self.history.redo(cfg);
            return false;
        }
        bx += undo_w + BTN_GAP;

        if in_rect(mx, my, bx, MARGIN, 20.0, BTN_H) {
            self.help.open = true;
            return false;
        }

        // Dropdown
        let dd_w = 140.0;
        let dd_x = self.gui_width - MARGIN - dd_w;
        if in_rect(mx, my, dd_x, MARGIN, dd_w, BTN_H) {
            self.dropdown_open = !self.dropdown_open;
            return false;
        }
        if self.dropdown_open {
            let count = EditorProfiles::count(mgr);
            for i in 0..count {
                let ry = MARGIN + (i + 1) as f32 * BTN_H;
                if in_rect(mx, my, dd_x, ry, dd_w, BTN_H) {
                    self.profiles
                        .select(i, mgr, base, &mut self.history, game_dir);
                    self.dropdown_open = false;
                    return false;
                }
            }
            if EditorProfiles::can_add(mgr) {
                let ry = MARGIN + (count + 1) as f32 * BTN_H;
                if in_rect(mx, my, dd_x, ry, dd_w, BTN_H)
                    && let Some(slot) = self.profiles.add(mgr, base, game_dir)
                {
                    self.profiles
                        .select(slot, mgr, base, &mut self.history, game_dir);
                }
                self.dropdown_open = false;
                return false;
            }
            self.dropdown_open = false;
        }

        // Sliders
        for (idx, s) in self.sliders.iter_mut().enumerate() {
            if s.contains(mx, my) {
                let cfg = mgr.editor_config.as_mut().unwrap_or(base);
                self.history.checkpoint(cfg);
                s.dragging = true;
                let v = s.set_from_cursor(mx);
                Self::apply_slider(idx, v, cfg);
                return false;
            }
        }

        // 3D Gizmo
        let cfg = mgr.editor_config.as_mut().unwrap_or(base);
        let fp = cfg.view_mode == ViewMode::FirstPerson;
        if self.gizmo.hovered.is_some() {
            self.history.checkpoint(cfg);
            self.gizmo.begin_drag(cfg, fp, nx, ny);
        }
        false
    }

    pub fn key_press(
        &mut self,
        key: KeyCode,
        ctrl: bool,
        mgr: &mut ConfigManager,
        base: &mut SpatialGuiConfig,
    ) -> bool {
        if key == KeyCode::Escape {
            if self.help.open {
                self.help.open = false;
                return false;
            }
            return true;
        }
        if key == KeyCode::KeyG {
            self.mode.toggle_grid();
        } else if key == KeyCode::KeyH {
            self.mode.toggle_preview();
        } else if ctrl && key == KeyCode::KeyZ {
            let cfg = mgr.editor_config.as_mut().unwrap_or(base);
            self.history.undo(cfg);
        } else if ctrl && key == KeyCode::KeyY {
            let cfg = mgr.editor_config.as_mut().unwrap_or(base);
            self.history.redo(cfg);
        }
        false
    }
}

fn in_rect(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}
