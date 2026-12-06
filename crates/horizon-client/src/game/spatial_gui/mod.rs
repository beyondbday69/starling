//! Spatial GUI: 3D world-space GUI projection, animations, world effects, visual editor,
//! per-screen manager, profiles, and presets (`https://github.com/tastytrash/Spatial-GUI`).

pub mod api;
pub mod config;
pub mod config_preview;
pub mod config_screen;
pub mod editor;
pub mod keybinds;
pub mod lang;
pub mod presets;
pub mod profiles;
pub mod render;
pub mod screen_manager;
pub mod util;

use crate::game::{Game, Screen};
use config::{SpatialGuiConfig, ViewMode};
use config_screen::{ConfigAction, SpatialGuiConfigScreen};
use editor::{EditorScreen, ProfilePicker};
use glam::{DVec3, Mat4};
use horizon_client::{gfx::spatial_gui::Batch as GpuBatch, hud::HudBatch};
use keybinds::Keybinds;
use presets::PresetManager;
use profiles::ConfigManager;
use render::{SpatialGuiRenderer, world_effect};
use screen_manager::ScreenManagerScreen;
use std::path::PathBuf;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

pub const MOD_ID: &str = "spatial_gui";

/// Top-level Spatial GUI state owned by `Game`.
pub struct SpatialGui {
    pub game_dir: PathBuf,
    pub config: SpatialGuiConfig,
    pub manager: ConfigManager,
    pub presets: PresetManager,
    pub keybinds: Keybinds,
    pub renderer: SpatialGuiRenderer,
    pub editor: EditorScreen,
    pub profile_picker: ProfilePicker,
    pub screen_manager: ScreenManagerScreen,
    pub config_screen: SpatialGuiConfigScreen,
    pub config_parent: Screen,
    pub editor_parent: Screen,
    pub screen_manager_parent: Screen,
    pub screen_vertex_range: Option<(usize, usize)>,
}

impl SpatialGui {
    pub fn new(game_dir: PathBuf) -> Self {
        let config = SpatialGuiConfig::load(&game_dir);
        let manager = ConfigManager::load(&game_dir, &config);
        let presets = PresetManager::load(&game_dir);
        let keybinds = Keybinds::load(&game_dir);
        Self {
            game_dir,
            config,
            manager,
            presets,
            keybinds,
            renderer: SpatialGuiRenderer::default(),
            editor: EditorScreen::default(),
            profile_picker: ProfilePicker::default(),
            screen_manager: ScreenManagerScreen::default(),
            config_screen: SpatialGuiConfigScreen::default(),
            config_parent: Screen::Options,
            editor_parent: Screen::Playing,
            screen_manager_parent: Screen::SpatialGuiConfig,
            screen_vertex_range: None,
        }
    }

    pub fn active_config(&mut self, screen_id: Option<&str>) -> &SpatialGuiConfig {
        self.manager.config_for_screen(&self.config, screen_id)
    }

    pub fn should_hide_hud(&self) -> bool {
        self.renderer.is_active() && self.config.hide_hud
    }

    pub fn should_hide_hotbar(&self) -> bool {
        self.renderer.is_active() && self.config.hide_hotbar
    }

    pub fn should_hide_crosshair(&self) -> bool {
        self.renderer.is_active() && !self.renderer.is_crosshair_mode_active()
    }

    /// Determines whether `screen` should be projected into 3D world space.
    pub fn should_hook_screen(&self, screen: Screen) -> bool {
        if !self.config.enabled {
            return false;
        }
        if matches!(
            screen,
            Screen::Playing
                | Screen::SpatialGuiConfig
                | Screen::SpatialGuiEditor
                | Screen::SpatialGuiScreenManager
        ) {
            return false;
        }
        let id = screen.id();
        if self.config.disabled_screens.iter().any(|s| s == id) {
            return false;
        }
        if self.config.force_enable_all_screens {
            return true;
        }
        if self.config.enabled_screens.iter().any(|s| s == id) {
            return true;
        }
        match screen {
            Screen::Paused => self.config.enable_for_pause_screen,
            Screen::Chat => self.config.enable_for_chat_screen,
            Screen::Inventory => self.config.enable_for_inventory_screen,
            Screen::Creative => self.config.enable_for_creative_screen,
            Screen::Mod => self.config.enable_for_modded_screens,
            Screen::Options
            | Screen::ModMenu
            | Screen::ModMenuOptions
            | Screen::Jacaranda
            | Screen::HoldMyItems => self.config.enable_for_config_screens,
            _ => self.config.default_enable_screens,
        }
    }

    pub fn requested_world_effects(&self) -> Vec<String> {
        if !self.renderer.is_screen_in_world() {
            return Vec::new();
        }
        world_effect::requested_world_effects(&self.config)
    }

    pub fn world_blur_radius(&self) -> Option<f32> {
        if !self.renderer.is_screen_in_world() {
            return None;
        }
        world_effect::world_blur_radius(&self.config)
    }

    pub fn tick(
        &mut self,
        current_screen: Screen,
        in_world: bool,
        player_yaw: f32,
        player_pitch: f32,
    ) {
        self.renderer.tick();
        if !in_world {
            self.renderer.on_screen_removed(&self.config);
            self.profile_picker.close();
            return;
        }
        if self.editor.mode.active {
            let active = self.manager.editor_config.as_ref().unwrap_or(&self.config);
            self.renderer
                .hook_screen("inventory", active, player_yaw, player_pitch);
            return;
        }
        if self.should_hook_screen(current_screen) {
            let id = current_screen.id();
            let cfg = self
                .manager
                .config_for_screen(&self.config, Some(id))
                .clone();
            self.renderer
                .hook_screen(id, &cfg, player_yaw, player_pitch);
        } else {
            self.profile_picker.close();
            self.renderer.on_screen_removed(&self.config);
        }
    }
}

impl Game<'_> {
    pub(in crate::game) fn open_spatial_gui_config(&mut self, parent: Screen) {
        self.spatial_gui.config_parent = parent;
        let in_world = self.player.is_some();
        let cfg = self.spatial_gui.config.clone();
        self.spatial_gui.config_screen.open(in_world, &cfg);
        self.set_screen(Screen::SpatialGuiConfig);
    }

    pub(in crate::game) fn open_spatial_gui_editor(&mut self, parent: Screen) {
        if self.player.is_none() {
            return;
        }
        self.spatial_gui.editor_parent = parent;
        let sg = &mut self.spatial_gui;
        sg.editor
            .open(&mut sg.manager, &mut sg.config, &sg.game_dir);
        self.set_screen(Screen::SpatialGuiEditor);
    }

    pub(in crate::game) fn open_spatial_gui_screen_manager(&mut self, parent: Screen) {
        self.spatial_gui.screen_manager_parent = parent;
        self.spatial_gui.screen_manager.dropdown_open = false;
        self.spatial_gui.screen_manager.help_open = false;
        self.set_screen(Screen::SpatialGuiScreenManager);
    }

    pub(in crate::game) fn spatial_gui_close_config(&mut self) {
        let sg = &mut self.spatial_gui;
        sg.config.save(&sg.game_dir);
        sg.manager.invalidate_cache();
        let parent = sg.config_parent;
        self.set_screen(parent);
    }

    pub(in crate::game) fn spatial_gui_close_editor(&mut self) {
        let sg = &mut self.spatial_gui;
        sg.editor
            .close(&mut sg.manager, &mut sg.config, &sg.game_dir);
        let parent = sg.editor_parent;
        self.set_screen(parent);
    }

    pub(in crate::game) fn spatial_gui_close_screen_manager(&mut self) {
        let sg = &mut self.spatial_gui;
        sg.config.save(&sg.game_dir);
        sg.manager.invalidate_cache();
        let parent = sg.screen_manager_parent;
        self.set_screen(parent);
    }

    pub(in crate::game) fn draw_spatial_gui_config(&mut self, batch: &mut HudBatch) {
        let mut screen = std::mem::take(&mut self.spatial_gui.config_screen);
        let action = screen.frame(
            self,
            batch,
            &self.spatial_gui.presets,
            &self.spatial_gui.game_dir,
        );
        self.spatial_gui.config = screen.draft.clone();
        self.spatial_gui.manager.invalidate_cache();
        self.spatial_gui.config_screen = screen;
        match action {
            ConfigAction::None => {}
            ConfigAction::Close => self.spatial_gui_close_config(),
            ConfigAction::OpenEditor => self.open_spatial_gui_editor(Screen::SpatialGuiConfig),
            ConfigAction::OpenScreenManager => {
                self.open_spatial_gui_screen_manager(Screen::SpatialGuiConfig);
            }
        }
    }

    pub(in crate::game) fn draw_spatial_gui_editor(&mut self, batch: &mut HudBatch) {
        let (mx, my) = self.spatial_gui_gui_cursor(batch);
        let sg = &mut self.spatial_gui;
        sg.editor
            .draw(batch, &self.gui.atlas, &sg.manager, &sg.config, mx, my);
    }

    pub(in crate::game) fn draw_spatial_gui_screen_manager(&mut self, batch: &mut HudBatch) {
        let (mx, my) = self.spatial_gui_gui_cursor(batch);
        let sg = &mut self.spatial_gui;
        sg.screen_manager
            .draw(batch, &self.gui.atlas, &sg.config, &sg.manager, mx, my);
    }

    fn spatial_gui_gui_cursor(&self, _batch: &HudBatch) -> (f32, f32) {
        self.cursor
    }

    /// Cursor position in GUI coordinates for open 2D/3D screens: uses the raycasted
    /// point on the 3D spatial quad when Spatial GUI is active, or `self.cursor` otherwise.
    pub(in crate::game) fn gui_cursor(&self) -> (f32, f32) {
        if self.spatial_gui.renderer.is_active()
            && let Some((x, y)) = self.spatial_gui.renderer.mapped_cursor
        {
            return (x as f32, y as f32);
        }
        // No raycast hit (yet, or the ray missed the spatial quad): fall back to
        // the real cursor instead of (-1000, -1000). Returning an off-screen
        // point made every inventory slot unhoverable and unclickable, which
        // soft-locked the player in the inventory screen.
        self.cursor
    }

    /// True if opening `screen` will put Spatial GUI into first-person crosshair mode. The host's
    /// `capture()` runs *before* `tick()` hooks the screen, so it must ask this instead of
    /// `renderer.is_crosshair_mode_active()` or the pointer is released and look is lost.
    pub(in crate::game) fn spatial_gui_will_use_crosshair(&mut self, screen: Screen) -> bool {
        // Inventory / creative (and every container, which also opens as
        // `Screen::Inventory`) never take the camera over: the player must be
        // able to move a free cursor over the slots and pick items. Crosshair
        // mode kept the pointer grabbed, turned the camera with the mouse and
        // routed clicks through the centre-ray, so opening the inventory
        // snapped the view and made slots unclickable.
        if matches!(screen, Screen::Inventory | Screen::Creative) {
            return false;
        }
        if !self.spatial_gui.should_hook_screen(screen) {
            return false;
        }
        let touch_input = self.has_touch() || !self.keyboard_mouse;
        let sg = &mut self.spatial_gui;
        let cfg = sg
            .manager
            .config_for_screen(&sg.config, Some(screen.id()))
            .clone();
        !touch_input && cfg.view_mode == ViewMode::FirstPerson && cfg.use_crosshair_for_first_person
    }

    pub(in crate::game) fn spatial_gui_refresh_cursor(&mut self) {
        if !self.spatial_gui.renderer.is_active() {
            return;
        }
        let Some(r) = &self.renderer else {
            return;
        };
        let b = HudBatch::new(
            [r.config.width, r.config.height],
            self.settings.gui_scale_inputs(),
        );
        let (nx, ny) = self.spatial_gui_ndc(r);
        let crosshair_mode = self.spatial_gui.renderer.is_crosshair_mode_active();
        self.spatial_gui.renderer.raycast_cursor(
            nx,
            ny,
            f64::from(b.width),
            f64::from(b.height),
            crosshair_mode,
        );
    }

    pub(in crate::game) fn spatial_gui_config_mouse(&mut self, pressed: bool, button: MouseButton) {
        let (x, y) = (f64::from(self.cursor.0), f64::from(self.cursor.1));
        self.spatial_gui
            .config_screen
            .mouse_button(pressed, button, x, y);
    }

    pub(in crate::game) fn spatial_gui_config_cursor_moved(&mut self) {
        let (x, y) = (f64::from(self.cursor.0), f64::from(self.cursor.1));
        self.spatial_gui.config_screen.mouse_moved(x, y);
    }

    fn spatial_gui_ndc(&self, r: &horizon_client::gfx::Renderer) -> (f32, f32) {
        let b = HudBatch::new(
            [r.config.width, r.config.height],
            self.settings.gui_scale_inputs(),
        );
        let nx = (self.cursor.0 / b.width.max(1.0)) * 2.0 - 1.0;
        let ny = 1.0 - (self.cursor.1 / b.height.max(1.0)) * 2.0;
        (nx, ny)
    }

    pub(in crate::game) fn spatial_gui_editor_mouse(&mut self, pressed: bool, button: MouseButton) {
        if button != MouseButton::Left {
            return;
        }
        let Some(r) = &self.renderer else {
            return;
        };
        let (mx, my) = self.cursor;
        let (nx, ny) = self.spatial_gui_ndc(r);
        let sg = &mut self.spatial_gui;
        if sg.editor.mouse_click(
            pressed,
            mx,
            my,
            nx,
            ny,
            &mut sg.manager,
            &mut sg.config,
            &sg.game_dir,
        ) {
            self.spatial_gui_close_editor();
        }
    }

    pub(in crate::game) fn spatial_gui_screen_manager_mouse(
        &mut self,
        pressed: bool,
        button: MouseButton,
    ) {
        if !pressed || button != MouseButton::Left {
            return;
        }
        let (mx, my) = self.cursor;
        let sg = &mut self.spatial_gui;
        if sg
            .screen_manager
            .mouse_click(mx, my, &mut sg.config, &mut sg.manager, &sg.game_dir)
        {
            self.spatial_gui_close_screen_manager();
        }
    }

    pub(in crate::game) fn spatial_gui_cursor_moved(&mut self) {
        if self.screen != Screen::SpatialGuiEditor {
            return;
        }
        let Some(r) = &self.renderer else {
            return;
        };
        let (mx, my) = self.cursor;
        let (nx, ny) = self.spatial_gui_ndc(r);
        let sg = &mut self.spatial_gui;
        let ivp = sg.renderer.last_inv_view_proj;
        let quad = sg.renderer.world_screen.last_quad;
        sg.editor.mouse_move(
            mx,
            my,
            nx,
            ny,
            ivp,
            quad.as_ref(),
            &mut sg.manager,
            &mut sg.config,
        );
    }

    pub(in crate::game) fn spatial_gui_key_press(&mut self, key: KeyCode, pressed: bool) -> bool {
        if !pressed {
            if self.spatial_gui.keybinds.matches_toggle_mouse_free(key) {
                self.spatial_gui.keybinds.toggle_mouse_free_held = false;
            }
            return false;
        }
        if self.screen == Screen::SpatialGuiConfig {
            let mods = self.modifiers;
            self.spatial_gui.config_screen.key_press(key, mods);
            return true;
        }
        if self.screen == Screen::SpatialGuiEditor {
            let sg = &mut self.spatial_gui;
            if sg.keybinds.matches_toggle_mouse_free(key) {
                if !sg.keybinds.toggle_mouse_free_held {
                    sg.keybinds.toggle_mouse_free_held = true;
                    sg.editor.mode.toggle_mouse_free();
                }
                return true;
            }
            if sg
                .editor
                .key_press(key, false, &mut sg.manager, &mut sg.config)
            {
                self.spatial_gui_close_editor();
            }
            return true;
        }
        if self.spatial_gui.renderer.is_active()
            && self.spatial_gui.keybinds.matches_toggle_mouse_free(key)
        {
            if !self.spatial_gui.keybinds.toggle_mouse_free_held {
                self.spatial_gui.keybinds.toggle_mouse_free_held = true;
                self.spatial_gui.renderer.rotation_anchored =
                    !self.spatial_gui.renderer.rotation_anchored;
            }
            return true;
        }
        if self.screen == Screen::SpatialGuiScreenManager {
            if self.spatial_gui.screen_manager.key_press(key) {
                self.spatial_gui_close_screen_manager();
            }
            return true;
        }
        if self.spatial_gui.renderer.is_active()
            && self.spatial_gui.keybinds.matches_profile_picker(key)
        {
            self.spatial_gui.profile_picker.toggle();
            return true;
        }
        if self.spatial_gui.profile_picker.open
            && let Some(id) = self
                .spatial_gui
                .renderer
                .current_screen_id()
                .map(str::to_owned)
        {
            let sg = &mut self.spatial_gui;
            if sg
                .profile_picker
                .handle_key(key, &id, &mut sg.manager, &sg.game_dir)
            {
                return true;
            }
        }
        if self.spatial_gui.keybinds.matches_open_config(key) {
            self.open_spatial_gui_config(self.screen);
            return true;
        }
        if self.spatial_gui.keybinds.matches_open_editor(key) && self.player.is_some() {
            self.open_spatial_gui_editor(self.screen);
            return true;
        }
        if self.spatial_gui.keybinds.matches_reload_profiles(key) {
            let sg = &mut self.spatial_gui;
            let _msg = sg.manager.reload(&sg.game_dir, &sg.config);
            return true;
        }
        false
    }

    /// Populates `main_hud.spatial_gui` when a spatial screen is active or closing in world space.
    pub(in crate::game) fn spatial_gui_build_3d_batch(
        &mut self,
        main_hud: &mut HudBatch,
        camera_pos: DVec3,
        view_proj: Mat4,
        window_size: [u32; 2],
    ) {
        let Some(player) = self.player.as_ref() else {
            return;
        };
        let in_editor = self.screen == Screen::SpatialGuiEditor;
        let is_spatial = self.spatial_gui.renderer.is_screen_in_world();
        if !in_editor && !is_spatial {
            return;
        }

        let touch_input = self.has_touch() || !self.keyboard_mouse;
        let sg = &mut self.spatial_gui;
        let screen_id = sg.renderer.current_screen_id().map(str::to_owned);
        let cfg = sg
            .manager
            .config_for_screen(&sg.config, screen_id.as_deref())
            .clone();

        sg.renderer.screen_texture.prepare(window_size, &cfg);
        sg.renderer.last_inv_view_proj = Some(view_proj.inverse());

        let mut offscreen_hud = sg.renderer.screen_texture.new_offscreen_batch(main_hud);
        // Move only the open 2D GUI screen vertices (`screen_vertex_range`) into the offscreen batch,
        // keeping hotbar, touch controls, FPS overlay, and other HUD elements on `main_hud`.
        let screen_range = sg.screen_vertex_range.take();
        if !in_editor {
            if let Some((start, end)) = screen_range {
                let len = main_hud.vertices.len();
                let s = start.min(len);
                let e = end.min(len);
                if s < e {
                    offscreen_hud.vertices.extend(main_hud.vertices.drain(s..e));
                }
            }
            if offscreen_hud.vertices.is_empty() {
                return;
            }
        } else if in_editor {
            // In the visual editor, draw a sample preview panel on the 3D screen.
            let pw = offscreen_hud.width;
            let ph = offscreen_hud.height;
            offscreen_hud.fill(
                &self.gui.atlas,
                pw * 0.25,
                ph * 0.2,
                pw * 0.5,
                ph * 0.6,
                horizon_client::hud::rgba(28, 32, 42, 235),
            );
            let title = lang::tr("spatial-gui.editor.preview_label");
            let tw = HudBatch::text_width(&self.gui.atlas, &title);
            offscreen_hud.text(
                &self.gui.atlas,
                &title,
                (pw - tw) * 0.5,
                ph * 0.48,
                0xFFFF_FFFF,
                true,
            );
        }

        if sg.profile_picker.open
            && let Some(ref id) = screen_id
        {
            sg.profile_picker
                .draw(&mut offscreen_hud, &self.gui.atlas, id, &sg.manager, &cfg);
        }

        let first_person = cfg.view_mode == ViewMode::FirstPerson;
        let player_eye = DVec3::new(
            player.position.x as f64,
            player.position.y as f64 + 1.62,
            player.position.z as f64,
        );
        sg.renderer.touch_input = touch_input;
        let crosshair_mode = sg.renderer.is_crosshair_mode_active();

        // Anchor yaw/pitch. Use the live view (`self.yaw/pitch`, which
        // `native_tick` also passes to `SpatialGui::tick`/`hook_screen`, so the
        // anchor captured when the screen opened is already the live look).
        // Do NOT re-derive the anchor from the camera view-projection matrix:
        // `camera_forward_from_view_proj` + `yaw_pitch_from_direction` round-
        // tripped the direction through a reversed-Z projection with bob/spin
        // multiplied in, and a convention mismatch there anchored the screen
        // off to the side (the view "snapping to the left" on inventory open),
        // after which the centre-ray never hit the screen and no slot could
        // be clicked.
        let live_yaw = self.yaw;
        let live_pitch = self.pitch;
        if sg.renderer.anchored_dir.is_none() {
            sg.renderer.anchored_dir =
                Some(util::forward_from_yaw_pitch(live_yaw, live_pitch).as_vec3());
            sg.renderer.anchored_yaw = live_yaw;
            sg.renderer.anchored_pitch = live_pitch;
        }
        let (anchor_yaw, anchor_pitch) = if first_person {
            (
                if cfg.first_person_screen_follow_yaw && !sg.renderer.rotation_anchored {
                    live_yaw
                } else {
                    sg.renderer.anchored_yaw
                },
                if cfg.first_person_screen_follow_pitch && !sg.renderer.rotation_anchored {
                    live_pitch
                } else {
                    sg.renderer.anchored_pitch
                },
            )
        } else {
            (live_yaw, live_pitch)
        };

        // Cursor in [-1, 1]. Never trust the raw host cursor: it can sit far outside the window
        // (grab/virtual cursor), which previously produced a huge sideways shift.
        let nx = ((self.cursor.0 / main_hud.width.max(1.0)) * 2.0 - 1.0).clamp(-1.0, 1.0);
        let ny = (1.0 - (self.cursor.1 / main_hud.height.max(1.0)) * 2.0).clamp(-1.0, 1.0);
        let aspect = (window_size[0].max(1) as f32) / (window_size[1].max(1) as f32);
        let anim_scale = sg.renderer.current_open_scale(&cfg);

        let tc_sens = util::get_screen_transform_config(&cfg, first_person, false);
        let parallax_off = crosshair_mode
            || sg.renderer.mouse_free
            || (first_person && cfg.disable_first_person_parallax);
        let (par_yaw, par_pitch) = if parallax_off {
            sg.renderer.smooth_parallax(0.0, 0.0)
        } else {
            sg.renderer.smooth_parallax(
                nx * 90.0 * tc_sens.mouse_sens_yaw,
                ny * 180.0 * tc_sens.mouse_sens_pitch,
            )
        };

        sg.renderer.world_screen.compute_screen_pose(
            &cfg,
            first_person,
            false,
            player_eye,
            camera_pos,
            anchor_yaw,
            anchor_pitch,
            par_yaw,
            par_pitch,
            aspect,
            anim_scale,
        );

        if let Some((cx, cy)) = sg.renderer.raycast_cursor(
            nx,
            ny,
            f64::from(offscreen_hud.width),
            f64::from(offscreen_hud.height),
            crosshair_mode,
        ) && !in_editor
        {
            let cx = cx as f32;
            let cy = cy as f32;
            offscreen_hud.fill(
                &self.gui.atlas,
                cx - 2.0,
                cy - 2.0,
                4.0,
                4.0,
                horizon_client::hud::rgba(255, 255, 255, 220),
            );
        }

        let alpha = sg.renderer.world_screen.get_fade_alpha(&cfg);
        let packed_light = self.world.light(
            player.position.x.floor() as i32,
            (player.position.y + 1.0).floor() as i32,
            player.position.z.floor() as i32,
        );
        let sky_l = (packed_light >> 4) & 15;
        let blk_l = packed_light & 15;
        let light_level = (sky_l.max(blk_l) as f32) / 15.0;
        let tint = render::WorldScreenRenderer::compute_lighting_tint(&cfg, light_level);
        let mut screen_vertices = Vec::new();
        let mut shadow_vertices = Vec::new();
        sg.renderer.world_screen.build_screen_mesh(
            &cfg,
            alpha,
            tint,
            &mut screen_vertices,
            &mut shadow_vertices,
        );

        let mut gizmo_vertices = Vec::new();
        if in_editor
            && !sg.editor.mode.preview_mode
            && let Some(ref quad) = sg.renderer.world_screen.last_quad
        {
            sg.editor
                .gizmo
                .build_mesh(quad, sg.editor.mode.grid_enabled, &mut gizmo_vertices);
        }

        main_hud.spatial_gui = Some(Box::new(GpuBatch {
            offscreen_hud,
            render_scale_percent: cfg.render_scale_percent,
            linear_filtering: cfg.use_linear_filtering,
            anisotropic_filtering: cfg.use_anisotropic_filtering,
            depth_test: cfg.depth_test,
            screen_vertices,
            shadow_vertices,
            gizmo_vertices,
        }));
    }
}
