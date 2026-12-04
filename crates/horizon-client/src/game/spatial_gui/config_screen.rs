//! Jacaranda-style configuration screen for Spatial GUI (`SpatialGUIConfig.java`).
//!
//! Uses `jacaranda::core::ui` (`Ui`, `Form`, `Theme`, `paint`) and
//! `jacaranda::mc::ui::gfx::GfxImpl` for smooth sliders, toggles, segmented
//! controls, scrolling cards, and tabs.

use std::path::Path;
use std::time::Instant;

use horizon_client::hud::HudBatch;
use winit::{event::MouseButton, keyboard::KeyCode};

use super::config::{EasingType, FovOverrideMode, SpatialGuiConfig, ViewMode, WorldEffect};
use super::lang;
use super::presets::PresetManager;
use crate::game::{
    Game,
    jacaranda::{
        core::ui::{
            Form, Gfx, Ui, keys, paint,
            theme::{self, theme},
        },
        mc::ui::{
            gfx::GfxImpl,
            screen::{winit_button, winit_key, winit_mods},
        },
    },
};

const MAX_STEP: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ConfigTab {
    #[default]
    General,
    Screens,
    Appearance,
    ThirdPerson,
    FirstPerson,
    Animations,
    Fov,
    Presets,
}

impl ConfigTab {
    pub const ALL: [Self; 8] = [
        Self::General,
        Self::Screens,
        Self::Appearance,
        Self::ThirdPerson,
        Self::FirstPerson,
        Self::Animations,
        Self::Fov,
        Self::Presets,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::General => "yacl3.config.spatial-gui:config.category.general",
            Self::Screens => "yacl3.config.spatial-gui:config.category.screens",
            Self::Appearance => "yacl3.config.spatial-gui:config.category.appearance",
            Self::ThirdPerson => "yacl3.config.spatial-gui:config.category.thirdPerson",
            Self::FirstPerson => "yacl3.config.spatial-gui:config.category.firstPerson",
            Self::Animations => "yacl3.config.spatial-gui:config.category.animations",
            Self::Fov => "yacl3.config.spatial-gui:config.category.fov",
            Self::Presets => "yacl3.spatial-gui.config.preset",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigAction {
    None,
    Close,
    OpenEditor,
    OpenScreenManager,
}

pub struct SpatialGuiConfigScreen {
    pub tab: ConfigTab,
    pub in_world: bool,
    pub ui: Ui,
    pub draft: SpatialGuiConfig,
    pub saved: SpatialGuiConfig,
    pub start: Instant,
    pub last: Option<Instant>,
    pending_action: ConfigAction,
}

impl Default for SpatialGuiConfigScreen {
    fn default() -> Self {
        theme::set_dark(true);
        Self {
            tab: ConfigTab::General,
            in_world: false,
            ui: Ui::new(),
            draft: SpatialGuiConfig::default(),
            saved: SpatialGuiConfig::default(),
            start: Instant::now(),
            last: None,
            pending_action: ConfigAction::None,
        }
    }
}

impl SpatialGuiConfigScreen {
    pub fn open(&mut self, in_world: bool, current: &SpatialGuiConfig) {
        theme::set_dark(true);
        self.in_world = in_world;
        self.draft = current.clone();
        self.saved = current.clone();
        self.pending_action = ConfigAction::None;
        self.last = None;
        self.start = Instant::now();
    }

    fn step(&mut self) -> f32 {
        let now = Instant::now();
        let dt = self
            .last
            .map_or(1.0 / 60.0, |prev| now.duration_since(prev).as_secs_f32())
            .clamp(0.0, MAX_STEP);
        self.last = Some(now);
        dt
    }

    pub fn mouse_moved(&mut self, x: f64, y: f64) {
        self.ui.mouse_moved(x, y);
    }

    pub fn mouse_button(&mut self, pressed: bool, button: MouseButton, x: f64, y: f64) {
        let idx = winit_button(button);
        if idx < 0 {
            return;
        }
        if pressed {
            self.ui.mouse_down(x, y, idx);
        } else {
            self.ui.mouse_up(x, y, idx);
        }
    }

    pub fn mouse_scroll(&mut self, x: f64, y: f64, dy: f32) {
        self.ui.scroll(x, y, f64::from(dy));
    }

    pub fn key_press(&mut self, key: KeyCode, mods: winit::keyboard::ModifiersState) -> bool {
        if let Some(kc) = winit_key(key) {
            self.ui.key(kc, winit_mods(mods));
        }
        true
    }

    pub(in crate::game) fn frame(
        &mut self,
        game: &Game<'_>,
        batch: &mut HudBatch,
        presets: &PresetManager,
        game_dir: &Path,
    ) -> ConfigAction {
        let step = self.step();
        let mut gfx = GfxImpl::new(game, batch, self.start);
        self.ui.begin(&mut gfx, step, 0);
        let escape_pressed = !self.ui.take_escapes().is_empty();

        let t = theme();
        let (sw, sh) = (gfx.screen_width(), gfx.screen_height());
        gfx.fill(0, 0, sw, sh, t.backdrop);

        let w = (sw - 24).clamp(260.min(sw), 680);
        let h = (sh - 24).clamp(210.min(sh), 460);
        let x0 = (sw - w) / 2;
        let y0 = (sh - h) / 2;
        let x1 = x0 + w;
        let y1 = y0 + h;

        paint::window(&mut gfx, x0, y0, x1, y1, theme::Theme::TITLE_H);
        self.draw_title(&mut gfx, x0, y0, x1);

        let body_top = y0 + theme::Theme::TITLE_H;
        let footer_h = 30;
        let body_bottom = y1 - footer_h;

        gfx.fill(x0 + 1, body_top, x1 - 1, body_bottom, t.pane);
        self.draw_tabs(
            &mut gfx,
            x0 + 1,
            body_top,
            x1 - 1,
            body_bottom,
            presets,
            game_dir,
        );

        gfx.fill(x0 + 1, body_bottom, x1 - 1, body_bottom + 1, t.sep);
        gfx.fill(x0 + 1, body_bottom + 1, x1 - 1, y1 - 1, t.rail);
        self.draw_footer(&mut gfx, x0, body_bottom + 1, x1, game_dir);

        self.ui.end(&mut gfx, 0);
        if escape_pressed
            || self
                .ui
                .unhandled_keys()
                .iter()
                .any(|(key, _)| *key == keys::ESCAPE)
        {
            self.draft = self.saved.clone();
            self.pending_action = ConfigAction::Close;
        }
        let action = self.pending_action;
        self.pending_action = ConfigAction::None;
        action
    }

    fn draw_title(&mut self, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32) {
        let t = theme();
        let title = lang::tr("yacl3.config.spatial-gui:config.title");
        paint::heading(g, &title, x0 + 10, y0 + 9, t.ink_1);

        let close_w = 20;
        let close_x = x1 - close_w - 6;
        if self
            .ui
            .button(g, "sg/close", close_x, y0 + 5, close_w, 18, "X", false)
        {
            self.draft = self.saved.clone();
            self.pending_action = ConfigAction::Close;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tabs(
        &mut self,
        g: &mut dyn Gfx,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        presets: &PresetManager,
        game_dir: &Path,
    ) {
        let labels: Vec<String> = ConfigTab::ALL
            .iter()
            .map(|tab| lang::tr(tab.label_key()))
            .collect();
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let chosen = self.ui.strip(
            g,
            "sg/tabs",
            x0 + 8,
            y0 + 6,
            x1 - x0 - 16,
            &label_refs,
            None,
            self.tab.index() as i32,
        );
        let next = ConfigTab::ALL
            .get(chosen.clamp(0, (ConfigTab::ALL.len() - 1) as i32) as usize)
            .copied()
            .unwrap_or_default();
        self.tab = next;

        let scroll_top = y0 + 6 + self.ui.strip_height() + 6;
        let sid = format!("sg/scroll/{}", self.tab.index());
        self.ui.begin_scroll(g, &sid, x0, scroll_top, x1, y1);

        let form_id = format!("sg/form/{}", self.tab.index());
        let mut form = Form::new(&mut self.ui, g, &form_id, 8, (x1 - x0) - 10);

        match self.tab {
            ConfigTab::General => self.draw_general_tab(&mut form, g),
            ConfigTab::Screens => self.draw_screens_tab(&mut form, g),
            ConfigTab::Appearance => self.draw_appearance_tab(&mut form, g),
            ConfigTab::ThirdPerson => self.draw_third_person_tab(&mut form, g),
            ConfigTab::FirstPerson => self.draw_first_person_tab(&mut form, g),
            ConfigTab::Animations => self.draw_animations_tab(&mut form, g),
            ConfigTab::Fov => self.draw_fov_tab(&mut form, g),
            ConfigTab::Presets => self.draw_presets_tab(&mut form, g, presets, game_dir),
        }

        form.end(&mut self.ui);
        let content_h = form.height();
        self.ui
            .end_scroll(g, &sid, x0, scroll_top, x1, y1, content_h);
    }

    fn draw_footer(&mut self, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, game_dir: &Path) {
        let btn_y = y0 + 4;
        let save_label = lang::tr("gui.done");
        let save_w = (g.text_width(&save_label) + 22).max(76);
        if self.ui.button(
            g,
            "sg/done",
            x1 - save_w - 8,
            btn_y,
            save_w,
            20,
            &save_label,
            true,
        ) {
            self.draft.clamp();
            self.draft.save(game_dir);
            self.saved = self.draft.clone();
            self.pending_action = ConfigAction::Close;
        }

        let cancel_label = lang::tr("gui.cancel");
        let cancel_w = (g.text_width(&cancel_label) + 20).max(66);
        if self.ui.button(
            g,
            "sg/cancel",
            x1 - save_w - cancel_w - 14,
            btn_y,
            cancel_w,
            20,
            &cancel_label,
            false,
        ) {
            self.draft = self.saved.clone();
            self.pending_action = ConfigAction::Close;
        }

        if self.in_world {
            let ed_label = lang::tr("yacl3.spatial-gui.config.open_editor");
            let ed_w = (g.text_width(&ed_label) + 20).max(86);
            if self
                .ui
                .button(g, "sg/editor", x0 + 8, btn_y, ed_w, 20, &ed_label, false)
            {
                self.draft.clamp();
                self.draft.save(game_dir);
                self.pending_action = ConfigAction::OpenEditor;
            }
        }
    }

    fn draw_general_tab(&mut self, f: &mut Form, g: &mut dyn Gfx) {
        f.heading(
            g,
            &lang::tr("yacl3.config.spatial-gui:config.category.general"),
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enabled"),
            &mut self.draft.enabled,
        );
        let vm_labels = [
            lang::tr("spatial-gui.view_mode.third_person"),
            lang::tr("spatial-gui.view_mode.first_person"),
        ];
        let vm_refs = [vm_labels[0].as_str(), vm_labels[1].as_str()];
        let vm_idx = match self.draft.view_mode {
            ViewMode::ThirdPerson => 0,
            ViewMode::FirstPerson => 1,
        };
        let next_vm = f.segmented(
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.viewMode"),
            &vm_refs,
            vm_idx,
            None,
        );
        self.draft.view_mode = if next_vm == 1 {
            ViewMode::FirstPerson
        } else {
            ViewMode::ThirdPerson
        };
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.pauseGameInSingleplayer"),
            &mut self.draft.pause_game_in_singleplayer,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.hideHud"),
            &mut self.draft.hide_hud,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.hideHotbar"),
            &mut self.draft.hide_hotbar,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.overrideGuiScale"),
            &mut self.draft.override_gui_scale,
        );
        self.draft.custom_gui_scale = f.int_slider(
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.guiScale"),
            self.draft.custom_gui_scale,
            1,
            6,
            3,
            None,
            None,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.ignoreWorldInChat"),
            &mut self.draft.ignore_world_in_chat,
        );
    }

    fn draw_screens_tab(&mut self, f: &mut Form, g: &mut dyn Gfx) {
        f.heading(
            g,
            &lang::tr("yacl3.config.spatial-gui:config.category.screens"),
        );
        let sm_label = lang::tr("yacl3.spatial-gui.config.screen_manager");
        if f.button(
            &mut self.ui,
            g,
            &sm_label,
            &lang::tr("yacl3.spatial-gui.config.open_editor.button"),
            false,
            None,
        ) {
            self.pending_action = ConfigAction::OpenScreenManager;
        }
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.forceEnableAllScreens"),
            &mut self.draft.force_enable_all_screens,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.defaultEnableScreens"),
            &mut self.draft.default_enable_screens,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enableForPauseScreen"),
            &mut self.draft.enable_for_pause_screen,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enableForChatScreen"),
            &mut self.draft.enable_for_chat_screen,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enableForInventoryScreen"),
            &mut self.draft.enable_for_inventory_screen,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enableForCreativeScreen"),
            &mut self.draft.enable_for_creative_screen,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enableForContainerScreens"),
            &mut self.draft.enable_for_container_screens,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enableForModdedScreens"),
            &mut self.draft.enable_for_modded_screens,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enableForConfigScreens"),
            &mut self.draft.enable_for_config_screens,
        );
    }

    fn draw_appearance_tab(&mut self, f: &mut Form, g: &mut dyn Gfx) {
        f.heading(
            g,
            &lang::tr("yacl3.config.spatial-gui:config.category.appearance"),
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.screenAlpha"),
            0.05,
            1.0,
            1.0,
            0.05,
            "%.2f",
            &mut self.draft.screen_alpha,
        );
        let rs = f.int_slider(
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.renderScalePercent"),
            self.draft.render_scale_percent as i32,
            25,
            100,
            100,
            Some("%"),
            None,
        );
        self.draft.render_scale_percent = rs.clamp(25, 100) as u32;
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.useLinearFiltering"),
            &mut self.draft.use_linear_filtering,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.useAnisotropicFiltering"),
            &mut self.draft.use_anisotropic_filtering,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.disableBackgroundBlur"),
            &mut self.draft.disable_background_blur,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.blurWorldBackground"),
            &mut self.draft.blur_world_background,
        );
        self.draft.world_blur_strength = f.int_slider(
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.worldBlurStrength"),
            self.draft.world_blur_strength,
            1,
            10,
            5,
            None,
            None,
        );
        if f.button(
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.worldEffect"),
            &lang::tr(self.draft.world_effect.translation_key()),
            false,
            None,
        ) {
            self.draft.world_effect = self.draft.world_effect.cycle();
        }
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.disableScreenDimming"),
            &mut self.draft.disable_screen_dimming,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.depthTest"),
            &mut self.draft.depth_test,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.dropShadowEnabled"),
            &mut self.draft.drop_shadow_enabled,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.dropShadowOpacity"),
            0.0,
            1.0,
            0.65,
            0.05,
            "%.2f",
            &mut self.draft.drop_shadow_opacity,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.enableWorldLightingTint"),
            &mut self.draft.lighting_enabled,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.lightingTintStrength"),
            0.0,
            1.0,
            0.5,
            0.05,
            "%.2f",
            &mut self.draft.lighting_strength,
        );
    }

    fn draw_third_person_tab(&mut self, f: &mut Form, g: &mut dyn Gfx) {
        f.heading(
            g,
            &lang::tr("yacl3.config.spatial-gui:config.category.thirdPerson"),
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.screenDistance"),
            0.5,
            6.0,
            2.0,
            0.05,
            "%.2f",
            &mut self.draft.screen_distance,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.screenScale"),
            0.2,
            3.0,
            0.9,
            0.05,
            "%.2f",
            &mut self.draft.screen_scale,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.screenSideOffset"),
            -3.0,
            3.0,
            0.0,
            0.05,
            "%.2f",
            &mut self.draft.screen_side_offset,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.screenHeightOffset"),
            -2.0,
            2.0,
            0.0,
            0.05,
            "%.2f",
            &mut self.draft.screen_height_offset,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.screenYawOffset"),
            -90.0,
            90.0,
            0.0,
            1.0,
            "%.0f",
            &mut self.draft.screen_yaw_offset,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.screenPitchOffset"),
            -60.0,
            60.0,
            0.0,
            1.0,
            "%.0f",
            &mut self.draft.screen_pitch_offset,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.thirdPersonCurvedScreenEnabled"),
            &mut self.draft.third_person_curved_screen_enabled,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.thirdPersonCurvedScreenArcDegrees"),
            -180.0,
            180.0,
            50.0,
            5.0,
            "%.0f",
            &mut self.draft.third_person_curved_screen_arc_degrees,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.cameraDistance"),
            0.5,
            6.0,
            1.6,
            0.05,
            "%.2f",
            &mut self.draft.camera_distance,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.cameraOrbitYaw"),
            -180.0,
            180.0,
            0.0,
            1.0,
            "%.0f",
            &mut self.draft.camera_yaw_offset,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.cameraTargetPitch"),
            -90.0,
            90.0,
            10.0,
            1.0,
            "%.0f",
            &mut self.draft.camera_pitch_offset,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.cameraSideOffset"),
            -3.0,
            3.0,
            -1.2,
            0.05,
            "%.2f",
            &mut self.draft.camera_side_offset,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.cameraHeightOffset"),
            -1.0,
            4.0,
            1.5,
            0.05,
            "%.2f",
            &mut self.draft.camera_height_offset,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.mirrorThirdPerson"),
            &mut self.draft.mirror_third_person,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.fallbackToFirstPersonOnBlockCollision"),
            &mut self.draft.camera_collision_enabled,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.renderPlayerInFront"),
            &mut self.draft.render_player_in_front,
        );
    }

    fn draw_first_person_tab(&mut self, f: &mut Form, g: &mut dyn Gfx) {
        f.heading(
            g,
            &lang::tr("yacl3.config.spatial-gui:config.category.firstPerson"),
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenDistance"),
            0.5,
            6.0,
            2.0,
            0.05,
            "%.2f",
            &mut self.draft.first_person_screen_distance,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenScale"),
            0.2,
            3.0,
            1.0,
            0.05,
            "%.2f",
            &mut self.draft.first_person_screen_scale,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenSideOffset"),
            -3.0,
            3.0,
            0.0,
            0.05,
            "%.2f",
            &mut self.draft.first_person_screen_side_offset,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenHeightOffset"),
            -2.0,
            2.0,
            0.0,
            0.05,
            "%.2f",
            &mut self.draft.first_person_screen_height_offset,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.curvedScreenEnabled"),
            &mut self.draft.first_person_curved_screen_enabled,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.curvedScreenArcDegrees"),
            -180.0,
            180.0,
            30.0,
            5.0,
            "%.0f",
            &mut self.draft.first_person_curved_screen_arc_degrees,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.useCrosshairForFirstPerson"),
            &mut self.draft.use_crosshair_for_first_person,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.anchorRotationInFirstPerson"),
            &mut self.draft.anchor_rotation_in_first_person,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.handPokeAnimation"),
            &mut self.draft.hand_poke_animation,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenFollowPitch"),
            &mut self.draft.first_person_screen_follow_pitch,
        );
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenFollowYaw"),
            &mut self.draft.first_person_screen_follow_yaw,
        );
    }

    fn draw_animations_tab(&mut self, f: &mut Form, g: &mut dyn Gfx) {
        f.heading(
            g,
            &lang::tr("yacl3.config.spatial-gui:config.category.animations"),
        );
        self.draft.open_animation_duration_ms = f
            .int_slider(
                &mut self.ui,
                g,
                &lang::tr("yacl3.config.spatial-gui:config.openAnimationDurationMs"),
                self.draft.open_animation_duration_ms as i32,
                0,
                2000,
                250,
                Some(" ms"),
                None,
            )
            .max(0) as u64;
        if f.button(
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.openAnimationEasing"),
            &lang::tr(self.draft.open_animation_easing.translation_key()),
            false,
            None,
        ) {
            self.draft.open_animation_easing = self.draft.open_animation_easing.cycle();
        }
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.animateClose"),
            &mut self.draft.animate_close,
        );
        self.draft.close_animation_duration_ms = f
            .int_slider(
                &mut self.ui,
                g,
                &lang::tr("yacl3.config.spatial-gui:config.closeAnimationDurationMs"),
                self.draft.close_animation_duration_ms as i32,
                0,
                2000,
                200,
                Some(" ms"),
                None,
            )
            .max(0) as u64;
        self.draft.transition_duration_ms = f
            .int_slider(
                &mut self.ui,
                g,
                &lang::tr("yacl3.config.spatial-gui:config.transitionDurationMs"),
                self.draft.transition_duration_ms as i32,
                0,
                2000,
                400,
                Some(" ms"),
                None,
            )
            .max(0) as u64;
        if f.button(
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.transitionEasing"),
            &lang::tr(self.draft.transition_easing.translation_key()),
            false,
            None,
        ) {
            self.draft.transition_easing = self.draft.transition_easing.cycle();
        }
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.animateBodyRotation"),
            &mut self.draft.animate_body_rotation,
        );
    }

    fn draw_fov_tab(&mut self, f: &mut Form, g: &mut dyn Gfx) {
        f.heading(g, &lang::tr("yacl3.config.spatial-gui:config.category.fov"));
        toggle(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.overrideFov"),
            &mut self.draft.override_fov,
        );
        let fov_labels = [
            lang::tr("spatial-gui.fov_override_mode.fixed"),
            lang::tr("spatial-gui.fov_override_mode.percentage"),
        ];
        let fov_refs = [fov_labels[0].as_str(), fov_labels[1].as_str()];
        let idx = match self.draft.fov_override_mode {
            FovOverrideMode::Fixed => 0,
            FovOverrideMode::Percentage => 1,
        };
        let next = f.segmented(
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.fovOverrideMode"),
            &fov_refs,
            idx,
            None,
        );
        self.draft.fov_override_mode = if next == 0 {
            FovOverrideMode::Fixed
        } else {
            FovOverrideMode::Percentage
        };
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.targetFov"),
            30.0,
            120.0,
            70.0,
            1.0,
            "%.0f",
            &mut self.draft.target_fov,
        );
        slider(
            f,
            &mut self.ui,
            g,
            &lang::tr("yacl3.config.spatial-gui:config.targetFovPercent"),
            30.0,
            200.0,
            100.0,
            5.0,
            "%.0f",
            &mut self.draft.target_fov_percent,
        );
        self.draft.fov_transition_duration_ms = f
            .int_slider(
                &mut self.ui,
                g,
                &lang::tr("yacl3.config.spatial-gui:config.fovTransitionDurationMs"),
                self.draft.fov_transition_duration_ms as i32,
                0,
                2000,
                400,
                Some(" ms"),
                None,
            )
            .max(0) as u64;
    }

    fn draw_presets_tab(
        &mut self,
        f: &mut Form,
        g: &mut dyn Gfx,
        presets: &PresetManager,
        _game_dir: &Path,
    ) {
        f.heading(g, &lang::tr("yacl3.spatial-gui.config.preset"));
        for id in presets.all_ids() {
            let active = self.draft.active_preset.as_deref() == Some(id.as_str());
            let name = PresetManager::display_name(&id);
            let btn = if active { "★ Active" } else { "Apply" };
            if f.button(&mut self.ui, g, &name, btn, active, None) {
                presets.apply(&id, &mut self.draft);
            }
        }
    }
}

fn toggle(f: &mut Form, ui: &mut Ui, g: &mut dyn Gfx, label: &str, value: &mut bool) {
    *value = f.toggle(ui, g, label, *value, None);
}

#[allow(clippy::too_many_arguments)]
fn slider(
    f: &mut Form,
    ui: &mut Ui,
    g: &mut dyn Gfx,
    label: &str,
    min: f32,
    max: f32,
    default: f32,
    step: f32,
    fmt: &str,
    value: &mut f32,
) {
    *value = f.slider(ui, g, label, *value, min, max, default, step, fmt, None);
}
