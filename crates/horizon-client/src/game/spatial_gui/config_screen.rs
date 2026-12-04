//! Full Spatial GUI configuration screen (`SpatialGUIConfig.java` YACL categories),
//! accessible via ModMenu "Configure" or the `open_config` keybind.

use super::config::SpatialGuiConfig;
use super::config_preview;
use super::lang;
use super::presets::PresetManager;
use horizon_client::{
    hud::{HudAtlas, HudBatch, rgba},
    ui,
};
use std::path::Path;
use winit::keyboard::KeyCode;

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

pub enum ConfigAction {
    None,
    Close,
    OpenEditor,
    OpenScreenManager,
}

#[derive(Clone, Debug, Default)]
pub struct SpatialGuiConfigScreen {
    pub tab: ConfigTab,
    pub scroll: f32,
    pub in_world: bool,
    pub gui_width: f32,
    pub gui_height: f32,
    pub last_preset_changes: Vec<String>,
}

const MARGIN: f32 = 8.0;
const BTN_H: f32 = 20.0;
const ROW_H: f32 = 22.0;

impl SpatialGuiConfigScreen {
    pub fn open(&mut self, in_world: bool) {
        self.in_world = in_world;
        self.scroll = 0.0;
        self.last_preset_changes.clear();
    }

    pub fn draw(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cfg: &SpatialGuiConfig,
        presets: &PresetManager,
        mx: f32,
        my: f32,
    ) {
        self.gui_width = batch.width;
        self.gui_height = batch.height;
        let gw = batch.width;
        let gh = batch.height;

        batch.fill(atlas, 0.0, 0.0, gw, gh, rgba(14, 16, 22, 224));

        // Title
        let title = lang::tr("yacl3.config.spatial-gui:config.title");
        let tw = HudBatch::text_width(atlas, &title);
        batch.text(
            atlas,
            &title,
            (gw - tw) * 0.5,
            MARGIN + 4.0,
            0xFFFF_FFFF,
            true,
        );

        // Category tabs
        let tab_y = MARGIN + 18.0;
        let tab_w = ((gw - MARGIN * 2.0) / ConfigTab::ALL.len() as f32).max(40.0);
        for (i, tab) in ConfigTab::ALL.iter().enumerate() {
            let tx = MARGIN + i as f32 * tab_w;
            let active = *tab == self.tab;
            crate::game::spatial_gui::util::draw_button(
                batch,
                atlas,
                tx + 1.0,
                tab_y,
                tab_w - 2.0,
                18.0,
                &lang::tr(tab.label_key()),
                !active,
                in_rect(mx, my, tx + 1.0, tab_y, tab_w - 2.0, 18.0),
            );
        }

        // Content rows + optional live preview pane
        let list_top = tab_y + 24.0;
        let list_bot = gh - MARGIN - BTN_H - 6.0;
        let show_preview = matches!(
            self.tab,
            ConfigTab::Appearance
                | ConfigTab::ThirdPerson
                | ConfigTab::FirstPerson
                | ConfigTab::Animations
        ) && gw >= 440.0;
        let preview_w = if show_preview { 148.0 } else { 0.0 };
        let row_w = if show_preview {
            (gw - preview_w - MARGIN * 3.0).min(380.0)
        } else {
            (gw - MARGIN * 2.0).min(460.0)
        };
        let row_x = if show_preview {
            (gw - (row_w + preview_w + MARGIN)) * 0.5
        } else {
            (gw - row_w) * 0.5
        };
        let rows = self.rows_for_tab(cfg, presets);

        let mut ry = list_top - self.scroll;
        for (idx, (label, value, enabled)) in rows.iter().enumerate() {
            if ry + ROW_H > list_top && ry < list_bot {
                let hovered = *enabled && in_rect(mx, my, row_x, ry, row_w, ROW_H - 2.0);
                let bg = if idx % 2 == 0 {
                    rgba(24, 28, 36, 195)
                } else {
                    rgba(20, 23, 30, 195)
                };
                batch.fill(atlas, row_x, ry, row_w, ROW_H - 2.0, bg);
                let text_col = if *enabled { 0xFFE8_ECF2 } else { 0xFF70_7884 };
                batch.text(atlas, label, row_x + 8.0, ry + 6.0, text_col, true);

                let val_w = 116.0;
                let vx = row_x + row_w - val_w - 4.0;
                crate::game::spatial_gui::util::draw_button(
                    batch,
                    atlas,
                    vx,
                    ry + 1.0,
                    val_w,
                    ROW_H - 4.0,
                    value,
                    *enabled,
                    hovered && mx >= vx,
                );
            }
            ry += ROW_H;
        }

        if show_preview {
            let px = row_x + row_w + MARGIN;
            let mut py = list_top;
            batch.fill(
                atlas,
                px - 4.0,
                list_top - 2.0,
                preview_w + 8.0,
                (list_bot - list_top).max(40.0),
                rgba(18, 21, 28, 190),
            );
            match self.tab {
                ConfigTab::Appearance => {
                    py += config_preview::render_screen_alpha_preview(
                        batch, atlas, cfg, px, py, preview_w,
                    ) + 8.0;
                    py += config_preview::render_drop_shadow_preview(
                        batch, atlas, cfg, px, py, preview_w,
                    ) + 8.0;
                    let _ = config_preview::render_world_effect_preview(
                        batch, atlas, cfg, px, py, preview_w,
                    );
                }
                ConfigTab::ThirdPerson => {
                    let _ = config_preview::render_curve_preview(
                        batch, atlas, cfg, true, px, py, preview_w,
                    );
                }
                ConfigTab::FirstPerson => {
                    let _ = config_preview::render_curve_preview(
                        batch, atlas, cfg, false, px, py, preview_w,
                    );
                }
                ConfigTab::Animations => {
                    let _ = config_preview::render_animation_preview(
                        batch, atlas, cfg, px, py, preview_w,
                    );
                }
                _ => {}
            }
        }

        // Bottom Done button
        let bot_y = gh - MARGIN - BTN_H;
        let done_x = (gw - 120.0) * 0.5;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            done_x,
            bot_y,
            120.0,
            BTN_H,
            &lang::tr("gui.done"),
            true,
            in_rect(mx, my, done_x, bot_y, 120.0, BTN_H),
        );
    }

    fn rows_for_tab(
        &self,
        cfg: &SpatialGuiConfig,
        presets: &PresetManager,
    ) -> Vec<(String, String, bool)> {
        let on_off = |b: bool| {
            if b {
                lang::tr("options.on")
            } else {
                lang::tr("options.off")
            }
        };
        match self.tab {
            ConfigTab::General => vec![
                (
                    lang::tr("yacl3.config.spatial-gui:config.enabled"),
                    on_off(cfg.enabled),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.viewMode"),
                    lang::tr(cfg.view_mode.translation_key()),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.pauseGameInSingleplayer"),
                    on_off(cfg.pause_game_in_singleplayer),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.hideHud"),
                    on_off(cfg.hide_hud),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.hideHotbar"),
                    on_off(cfg.hide_hotbar),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.overrideGuiScale"),
                    on_off(cfg.override_gui_scale),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.guiScale"),
                    cfg.custom_gui_scale.to_string(),
                    cfg.override_gui_scale,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.ignoreWorldInChat"),
                    on_off(cfg.ignore_world_in_chat),
                    true,
                ),
                (
                    lang::tr("yacl3.spatial-gui.config.open_editor"),
                    lang::tr("yacl3.spatial-gui.config.open_editor.button"),
                    self.in_world,
                ),
            ],
            ConfigTab::Screens => vec![
                (
                    lang::tr("spatial-gui.screen_manager.title"),
                    lang::tr("yacl3.spatial-gui.config.screen_manager.button"),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.defaultEnableScreens"),
                    on_off(cfg.default_enable_screens),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.enableForPauseScreen"),
                    on_off(cfg.enable_for_pause_screen),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.enableForChatScreen"),
                    on_off(cfg.enable_for_chat_screen),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.enableForInventoryScreen"),
                    on_off(cfg.enable_for_inventory_screen),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.enableForCreativeScreen"),
                    on_off(cfg.enable_for_creative_screen),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.enableForContainerScreens"),
                    on_off(cfg.enable_for_container_screens),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.enableForModdedScreens"),
                    on_off(cfg.enable_for_modded_screens),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.enableForConfigScreens"),
                    on_off(cfg.enable_for_config_screens),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.forceEnableAllScreens"),
                    on_off(cfg.force_enable_all_screens),
                    true,
                ),
            ],
            ConfigTab::Appearance => vec![
                (
                    lang::tr("yacl3.config.spatial-gui:config.screenAlpha"),
                    format!("{:.2}", cfg.screen_alpha),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.renderScalePercent"),
                    format!("{}%", cfg.render_scale_percent),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.useLinearFiltering"),
                    on_off(cfg.use_linear_filtering),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.useAnisotropicFiltering"),
                    on_off(cfg.use_anisotropic_filtering),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.disableBackgroundBlur"),
                    on_off(cfg.disable_background_blur),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.blurWorldBackground"),
                    on_off(cfg.blur_world_background),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.worldBlurStrength"),
                    cfg.world_blur_strength.to_string(),
                    cfg.blur_world_background,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.worldEffect"),
                    lang::tr(cfg.world_effect.translation_key()),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.disableScreenDimming"),
                    on_off(cfg.disable_screen_dimming),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.depthTest"),
                    on_off(cfg.depth_test),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.dropShadowEnabled"),
                    on_off(cfg.drop_shadow_enabled),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.enableWorldLightingTint"),
                    on_off(cfg.lighting_enabled),
                    true,
                ),
            ],
            ConfigTab::ThirdPerson => vec![
                (
                    lang::tr("yacl3.config.spatial-gui:config.screenDistance"),
                    format!("{:.2}", cfg.screen_distance),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.screenScale"),
                    format!("{:.2}", cfg.screen_scale),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.screenSideOffset"),
                    format!("{:.2}", cfg.screen_side_offset),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.screenHeightOffset"),
                    format!("{:.2}", cfg.screen_height_offset),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.screenYawOffset"),
                    format!("{:.1}°", cfg.screen_yaw_offset),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.screenPitchOffset"),
                    format!("{:.1}°", cfg.screen_pitch_offset),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.thirdPersonCurvedScreenEnabled"),
                    on_off(cfg.third_person_curved_screen_enabled),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.thirdPersonCurvedScreenArcDegrees"),
                    format!("{:.0}°", cfg.third_person_curved_screen_arc_degrees),
                    cfg.third_person_curved_screen_enabled,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.mirrorThirdPerson"),
                    on_off(cfg.mirror_third_person),
                    true,
                ),
                (
                    lang::tr(
                        "yacl3.config.spatial-gui:config.fallbackToFirstPersonOnBlockCollision",
                    ),
                    on_off(cfg.camera_collision_enabled),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.renderPlayerInFront"),
                    on_off(cfg.render_player_in_front),
                    true,
                ),
            ],
            ConfigTab::FirstPerson => vec![
                (
                    lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenDistance"),
                    format!("{:.2}", cfg.first_person_screen_distance),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenScale"),
                    format!("{:.2}", cfg.first_person_screen_scale),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.curvedScreenEnabled"),
                    on_off(cfg.first_person_curved_screen_enabled),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.anchorRotationInFirstPerson"),
                    on_off(cfg.anchor_rotation_in_first_person),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.handPokeAnimation"),
                    on_off(cfg.hand_poke_animation),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.useCrosshairForFirstPerson"),
                    on_off(cfg.use_crosshair_for_first_person),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenFollowPitch"),
                    on_off(cfg.first_person_screen_follow_pitch),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.firstPersonScreenFollowYaw"),
                    on_off(cfg.first_person_screen_follow_yaw),
                    true,
                ),
            ],
            ConfigTab::Animations => vec![
                (
                    lang::tr("yacl3.config.spatial-gui:config.openAnimationDurationMs"),
                    format!("{} ms", cfg.open_animation_duration_ms),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.openAnimationEasing"),
                    lang::tr(cfg.open_animation_easing.translation_key()),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.animateClose"),
                    on_off(cfg.animate_close),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.closeAnimationDurationMs"),
                    format!("{} ms", cfg.close_animation_duration_ms),
                    cfg.animate_close,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.transitionDurationMs"),
                    format!("{} ms", cfg.transition_duration_ms),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.transitionEasing"),
                    lang::tr(cfg.transition_easing.translation_key()),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.transitionSkipPercentage"),
                    format!("{}%", cfg.transition_skip_percentage),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.animateBodyRotation"),
                    on_off(cfg.animate_body_rotation),
                    true,
                ),
            ],
            ConfigTab::Fov => vec![
                (
                    lang::tr("yacl3.config.spatial-gui:config.overrideFov"),
                    on_off(cfg.override_fov),
                    true,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.fovOverrideMode"),
                    lang::tr(cfg.fov_override_mode.translation_key()),
                    cfg.override_fov,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.targetFov"),
                    format!("{:.0}°", cfg.target_fov),
                    cfg.override_fov,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.targetFovPercent"),
                    format!("{:.0}%", cfg.target_fov_percent),
                    cfg.override_fov,
                ),
                (
                    lang::tr("yacl3.config.spatial-gui:config.fovTransitionDurationMs"),
                    format!("{} ms", cfg.fov_transition_duration_ms),
                    cfg.override_fov,
                ),
            ],
            ConfigTab::Presets => presets
                .all_ids()
                .into_iter()
                .map(|id| {
                    let active = cfg.active_preset.as_deref() == Some(id.as_str());
                    let name = PresetManager::display_name(&id);
                    let btn = if active {
                        format!("★ {}", lang::tr("yacl3.spatial-gui.config.preset"))
                    } else {
                        lang::tr("yacl3.spatial-gui.config.open_editor.button")
                    };
                    (name, btn, true)
                })
                .collect(),
        }
    }

    pub fn mouse_scroll(&mut self, dy: f32) {
        self.scroll = (self.scroll - dy * 16.0).max(0.0);
    }

    pub fn mouse_click(
        &mut self,
        mx: f32,
        my: f32,
        cfg: &mut SpatialGuiConfig,
        presets: &PresetManager,
        game_dir: &Path,
    ) -> ConfigAction {
        let gw = self.gui_width;
        let gh = self.gui_height;

        // Done button
        let bot_y = gh - MARGIN - BTN_H;
        let done_x = (gw - 120.0) * 0.5;
        if in_rect(mx, my, done_x, bot_y, 120.0, BTN_H) {
            cfg.save(game_dir);
            return ConfigAction::Close;
        }

        // Tabs
        let tab_y = MARGIN + 18.0;
        let tab_w = ((gw - MARGIN * 2.0) / ConfigTab::ALL.len() as f32).max(40.0);
        if my >= tab_y && my < tab_y + 18.0 {
            for (i, tab) in ConfigTab::ALL.iter().enumerate() {
                let tx = MARGIN + i as f32 * tab_w;
                if mx >= tx && mx < tx + tab_w {
                    self.tab = *tab;
                    self.scroll = 0.0;
                    return ConfigAction::None;
                }
            }
        }

        // Rows
        let list_top = tab_y + 24.0;
        let list_bot = gh - MARGIN - BTN_H - 6.0;
        let show_preview = matches!(
            self.tab,
            ConfigTab::Appearance
                | ConfigTab::ThirdPerson
                | ConfigTab::FirstPerson
                | ConfigTab::Animations
        ) && gw >= 440.0;
        let preview_w = if show_preview { 148.0 } else { 0.0 };
        let row_w = if show_preview {
            (gw - preview_w - MARGIN * 3.0).min(380.0)
        } else {
            (gw - MARGIN * 2.0).min(460.0)
        };
        let row_x = if show_preview {
            (gw - (row_w + preview_w + MARGIN)) * 0.5
        } else {
            (gw - row_w) * 0.5
        };
        if my < list_top || my >= list_bot || mx < row_x || mx >= row_x + row_w {
            return ConfigAction::None;
        }
        let idx = ((my - list_top + self.scroll) / ROW_H).floor() as isize;
        if idx < 0 {
            return ConfigAction::None;
        }
        let idx = idx as usize;

        match self.tab {
            ConfigTab::General => match idx {
                0 => cfg.enabled = !cfg.enabled,
                1 => cfg.view_mode = cfg.view_mode.cycle(),
                2 => cfg.pause_game_in_singleplayer = !cfg.pause_game_in_singleplayer,
                3 => cfg.hide_hud = !cfg.hide_hud,
                4 => cfg.hide_hotbar = !cfg.hide_hotbar,
                5 => cfg.override_gui_scale = !cfg.override_gui_scale,
                6 => cfg.custom_gui_scale = (cfg.custom_gui_scale % 6) + 1,
                7 => cfg.ignore_world_in_chat = !cfg.ignore_world_in_chat,
                8 if self.in_world => return ConfigAction::OpenEditor,
                _ => {}
            },
            ConfigTab::Screens => match idx {
                0 => return ConfigAction::OpenScreenManager,
                1 => cfg.default_enable_screens = !cfg.default_enable_screens,
                2 => cfg.enable_for_pause_screen = !cfg.enable_for_pause_screen,
                3 => cfg.enable_for_chat_screen = !cfg.enable_for_chat_screen,
                4 => cfg.enable_for_inventory_screen = !cfg.enable_for_inventory_screen,
                5 => cfg.enable_for_creative_screen = !cfg.enable_for_creative_screen,
                6 => cfg.enable_for_container_screens = !cfg.enable_for_container_screens,
                7 => cfg.enable_for_modded_screens = !cfg.enable_for_modded_screens,
                8 => cfg.enable_for_config_screens = !cfg.enable_for_config_screens,
                9 => cfg.force_enable_all_screens = !cfg.force_enable_all_screens,
                _ => {}
            },
            ConfigTab::Appearance => match idx {
                0 => cfg.screen_alpha = step_cycle(cfg.screen_alpha, 0.1, 0.2, 1.0),
                1 => {
                    cfg.render_scale_percent = match cfg.render_scale_percent {
                        25 => 50,
                        50 => 75,
                        75 => 100,
                        _ => 25,
                    }
                }
                2 => cfg.use_linear_filtering = !cfg.use_linear_filtering,
                3 => cfg.use_anisotropic_filtering = !cfg.use_anisotropic_filtering,
                4 => cfg.disable_background_blur = !cfg.disable_background_blur,
                5 => cfg.blur_world_background = !cfg.blur_world_background,
                6 => cfg.world_blur_strength = (cfg.world_blur_strength % 10) + 1,
                7 => cfg.world_effect = cfg.world_effect.cycle(),
                8 => cfg.disable_screen_dimming = !cfg.disable_screen_dimming,
                9 => cfg.depth_test = !cfg.depth_test,
                10 => cfg.drop_shadow_enabled = !cfg.drop_shadow_enabled,
                11 => cfg.lighting_enabled = !cfg.lighting_enabled,
                _ => {}
            },
            ConfigTab::ThirdPerson => match idx {
                0 => cfg.screen_distance = step_cycle(cfg.screen_distance, 0.25, 1.0, 4.0),
                1 => cfg.screen_scale = step_cycle(cfg.screen_scale, 0.1, 0.5, 2.0),
                2 => cfg.screen_side_offset = step_cycle(cfg.screen_side_offset, 0.25, -2.0, 2.0),
                3 => {
                    cfg.screen_height_offset = step_cycle(cfg.screen_height_offset, 0.25, -2.0, 2.0)
                }
                4 => cfg.screen_yaw_offset = step_cycle(cfg.screen_yaw_offset, 15.0, -45.0, 45.0),
                5 => {
                    cfg.screen_pitch_offset = step_cycle(cfg.screen_pitch_offset, 10.0, -30.0, 30.0)
                }
                6 => {
                    cfg.third_person_curved_screen_enabled = !cfg.third_person_curved_screen_enabled
                }
                7 => {
                    cfg.third_person_curved_screen_arc_degrees = step_cycle(
                        cfg.third_person_curved_screen_arc_degrees,
                        15.0,
                        15.0,
                        150.0,
                    )
                }
                8 => cfg.mirror_third_person = !cfg.mirror_third_person,
                9 => cfg.camera_collision_enabled = !cfg.camera_collision_enabled,
                10 => cfg.render_player_in_front = !cfg.render_player_in_front,
                _ => {}
            },
            ConfigTab::FirstPerson => match idx {
                0 => {
                    cfg.first_person_screen_distance =
                        step_cycle(cfg.first_person_screen_distance, 0.25, 1.0, 4.0)
                }
                1 => {
                    cfg.first_person_screen_scale =
                        step_cycle(cfg.first_person_screen_scale, 0.1, 0.5, 2.0)
                }
                2 => {
                    cfg.first_person_curved_screen_enabled = !cfg.first_person_curved_screen_enabled
                }
                3 => cfg.anchor_rotation_in_first_person = !cfg.anchor_rotation_in_first_person,
                4 => cfg.hand_poke_animation = !cfg.hand_poke_animation,
                5 => cfg.use_crosshair_for_first_person = !cfg.use_crosshair_for_first_person,
                6 => cfg.first_person_screen_follow_pitch = !cfg.first_person_screen_follow_pitch,
                7 => cfg.first_person_screen_follow_yaw = !cfg.first_person_screen_follow_yaw,
                _ => {}
            },
            ConfigTab::Animations => match idx {
                0 => cfg.open_animation_duration_ms = (cfg.open_animation_duration_ms + 50) % 600,
                1 => cfg.open_animation_easing = cfg.open_animation_easing.cycle(),
                2 => cfg.animate_close = !cfg.animate_close,
                3 => cfg.close_animation_duration_ms = (cfg.close_animation_duration_ms + 50) % 600,
                4 => cfg.transition_duration_ms = (cfg.transition_duration_ms + 100) % 1000,
                5 => cfg.transition_easing = cfg.transition_easing.cycle(),
                6 => cfg.transition_skip_percentage = (cfg.transition_skip_percentage + 10) % 90,
                7 => cfg.animate_body_rotation = !cfg.animate_body_rotation,
                _ => {}
            },
            ConfigTab::Fov => match idx {
                0 => cfg.override_fov = !cfg.override_fov,
                1 => cfg.fov_override_mode = cfg.fov_override_mode.cycle(),
                2 => cfg.target_fov = step_cycle(cfg.target_fov, 5.0, 50.0, 110.0),
                3 => cfg.target_fov_percent = step_cycle(cfg.target_fov_percent, 10.0, 60.0, 140.0),
                4 => cfg.fov_transition_duration_ms = (cfg.fov_transition_duration_ms + 100) % 1000,
                _ => {}
            },
            ConfigTab::Presets => {
                if let Some(id) = presets.all_ids().get(idx) {
                    self.last_preset_changes = presets.apply(id, cfg);
                }
            }
        }
        cfg.clamp();
        cfg.save(game_dir);
        ConfigAction::None
    }

    pub fn key_press(&self, key: KeyCode) -> bool {
        key == KeyCode::Escape
    }
}

fn step_cycle(val: f32, step: f32, min: f32, max: f32) -> f32 {
    let next = val + step;
    if next > max + 1e-4 {
        min
    } else {
        next.clamp(min, max)
    }
}

fn in_rect(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}
