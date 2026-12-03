//! Jacaranda-style settings screen for Hold My Items 5.2.3 + Punchy! FPA.
//!
//! Reuses `jacaranda::core::ui` (`Ui`, `Form`, `Theme`, `paint`) and
//! `jacaranda::mc::ui::gfx::GfxImpl` so Hold My Items renders with the exact
//! same plum/lavender bevels, sliders, toggles, segmented controls, and
//! scrolling cards as Jacaranda.

use std::time::Instant;

use horizon_client::hud::HudBatch;
use winit::{
    event::MouseButton,
    keyboard::{KeyCode, ModifiersState},
};

use crate::game::{
    Game, Screen,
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

use super::{
    native::{apply_config, loaded_config, read_config},
    runtime::{self as hmi, Config},
};

/// Cap per-frame animation delta so a stall does not jump scroll/button easing.
const MAX_STEP: f32 = 0.1;

const TABS_FULL: [&str; 4] = [
    "Viewmodel & Offsets",
    "General & Effects",
    "Punchy! FPA",
    "Actions",
];

const TABS_COMPACT: [&str; 4] = ["Viewmodel", "General", "Punchy!", "Actions"];

/// Modal Jacaranda-styled configuration screen for Hold My Items.
pub(in crate::game) struct HmiScreen {
    parent: Screen,
    ui: Ui,
    config: Config,
    saved: Config,
    tab: usize,
    dirty: bool,
    live_apply: Option<Config>,
    save_config: Option<Config>,
    open_overlay: bool,
    closing: bool,
    last: Option<Instant>,
    start: Instant,
}

impl HmiScreen {
    /// Opens the Hold My Items settings screen over `parent`.
    pub(in crate::game) fn new(game: &Game<'_>, parent: Screen) -> Self {
        let current = loaded_config(game).unwrap_or_default();
        theme::set_dark(true);
        Self {
            parent,
            ui: Ui::new(),
            tab: current.punchy_ui_tab.min(3),
            saved: current.clone(),
            config: current,
            dirty: false,
            live_apply: None,
            save_config: None,
            open_overlay: false,
            closing: false,
            last: None,
            start: Instant::now(),
        }
    }

    pub(in crate::game) fn parent(&self) -> Screen {
        self.parent
    }

    fn step(&mut self) -> f32 {
        let now = Instant::now();
        let step = self
            .last
            .map_or(0.0, |last| now.duration_since(last).as_secs_f32())
            .min(MAX_STEP);
        self.last = Some(now);
        step
    }

    fn mark_changed(&mut self) {
        self.dirty = self.config != self.saved;
        self.live_apply = Some(self.config.clone());
    }

    fn request_save_and_close(&mut self) {
        self.saved = self.config.clone();
        self.dirty = false;
        self.save_config = Some(self.config.clone());
        self.closing = true;
    }

    fn request_cancel(&mut self) {
        if self.dirty {
            self.config = self.saved.clone();
            self.live_apply = Some(self.saved.clone());
            self.dirty = false;
        }
        self.closing = true;
    }

    /// Renders one frame of the screen through `batch` and returns whether it remains open.
    pub(in crate::game) fn frame(&mut self, game: &Game<'_>, batch: &mut HudBatch) -> bool {
        let step = self.step();
        let mut gfx = GfxImpl::new(game, batch, self.start);
        self.ui.begin(&mut gfx, step, 0);
        let escape_pressed = !self.ui.take_escapes().is_empty();

        let t = theme();
        let (sw, sh) = (gfx.screen_width(), gfx.screen_height());
        gfx.fill(0, 0, sw, sh, t.backdrop);

        let w = (sw - 24).clamp(240.min(sw), 640);
        let h = (sh - 24).clamp(200.min(sh), 440);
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
        self.draw_tabs(&mut gfx, x0 + 1, body_top, x1 - 1, body_bottom);

        gfx.fill(x0 + 1, body_bottom, x1 - 1, body_bottom + 1, t.sep);
        gfx.fill(x0 + 1, body_bottom + 1, x1 - 1, y1 - 1, t.rail);
        self.draw_footer(&mut gfx, x0, body_bottom + 1, x1);

        self.ui.end(&mut gfx, 0);
        if escape_pressed
            || self
                .ui
                .unhandled_keys()
                .iter()
                .any(|(key, _)| *key == keys::ESCAPE)
        {
            self.request_cancel();
        }
        !self.closing
    }

    fn draw_title(&mut self, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32) {
        let t = theme();
        let title = "Hold My Items 5.2.3";
        paint::heading(g, title, x0 + 10, y0 + 9, t.ink_1);

        let chip_x = x0 + 10 + paint::heading_width(g, title) + 10;
        let mode_label = if self.config.punchy_mode {
            "Punchy! FPA"
        } else {
            "HMI 5.2.3"
        };
        let chip_w = g.text_width(mode_label) + 14;
        let close_w = 18;
        let close_x = x1 - 8 - close_w;
        let theme_label = if theme::dark() { "Light" } else { "Dark" };
        let theme_w = 42.max(g.text_width(theme_label) + 14);
        let theme_x = close_x - 6 - theme_w;

        if chip_x + chip_w + 8 <= theme_x {
            let chip_y = y0 + 6;
            let chip_h = 16;
            let hot = self
                .ui
                .hover(chip_x, chip_y, chip_x + chip_w, chip_y + chip_h);
            let bevel = if self.config.punchy_mode {
                t.accent
            } else {
                t.light.with_face(if hot { t.j50 } else { t.chip })
            };
            paint::bevel(
                g,
                chip_x,
                chip_y,
                chip_x + chip_w,
                chip_y + chip_h,
                bevel,
                1,
                false,
            );
            let ink = if self.config.punchy_mode {
                theme::Theme::INK_ON_ACCENT
            } else {
                t.ink_2
            };
            paint::ink(g, mode_label, chip_x + 7, chip_y + 4, ink);
            if hot {
                self.ui.tooltip("Click to switch animation mode.");
            }
            if self
                .ui
                .click(chip_x, chip_y, chip_x + chip_w, chip_y + chip_h)
            {
                self.config.punchy_mode = !self.config.punchy_mode;
                self.mark_changed();
            }
        }

        if self.ui.button(
            g,
            "title/theme",
            theme_x,
            y0 + 6,
            theme_w,
            16,
            theme_label,
            false,
        ) {
            theme::set_dark(!theme::dark());
        }

        if self
            .ui
            .button(g, "title/close", close_x, y0 + 5, close_w, 18, "X", false)
        {
            self.request_cancel();
        }
    }

    fn draw_tabs(&mut self, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32) {
        let labels = if x1 - x0 >= 460 {
            &TABS_FULL
        } else {
            &TABS_COMPACT
        };
        let chosen = self.ui.strip(
            g,
            "hmi/tabs",
            x0 + 8,
            y0 + 6,
            x1 - x0 - 16,
            labels,
            None,
            self.tab as i32,
        );
        let next_tab = chosen.clamp(0, 3) as usize;
        if next_tab != self.tab {
            self.tab = next_tab;
            self.config.punchy_ui_tab = next_tab;
            self.mark_changed();
        }

        let scroll_top = y0 + 6 + self.ui.strip_height() + 6;
        let sid = format!("hmi/scroll/{}", self.tab);
        self.ui.begin_scroll(g, &sid, x0, scroll_top, x1, y1);

        let form_id = format!("hmi/form/{}", self.tab);
        let mut form = Form::new(&mut self.ui, g, &form_id, 8, (x1 - x0) - 10);
        let mut changed = false;

        match self.tab {
            0 => self.draw_viewmodel_tab(&mut form, g, &mut changed),
            1 => self.draw_general_tab(&mut form, g, &mut changed),
            2 => self.draw_punchy_tab(&mut form, g, &mut changed),
            _ => self.draw_actions_tab(&mut form, g, &mut changed),
        }

        form.end(&mut self.ui);
        let content_h = form.height();
        self.ui
            .end_scroll(g, &sid, x0, scroll_top, x1, y1, content_h);

        if changed {
            self.mark_changed();
        }
    }

    fn draw_viewmodel_tab(&mut self, f: &mut Form, g: &mut dyn Gfx, changed: &mut bool) {
        f.heading(g, "Held Item Position & Swing");

        slider_f32(
            f,
            &mut self.ui,
            g,
            "X Offset",
            -1.0,
            1.0,
            0.0,
            0.01,
            "%.2f",
            "Horizontal viewmodel offset (-1.00 to +1.00).",
            &mut self.config.x_offset,
            changed,
        );
        slider_f32(
            f,
            &mut self.ui,
            g,
            "Y Offset",
            -1.0,
            1.0,
            0.0,
            0.01,
            "%.2f",
            "Vertical viewmodel offset (-1.00 to +1.00).",
            &mut self.config.y_offset,
            changed,
        );
        slider_f32(
            f,
            &mut self.ui,
            g,
            "Z Offset",
            -1.0,
            1.0,
            0.0,
            0.01,
            "%.2f",
            "Depth viewmodel offset (-1.00 to +1.00).",
            &mut self.config.z_offset,
            changed,
        );

        let swing = f.int_slider(
            &mut self.ui,
            g,
            "Base Swing Speed",
            self.config.swing_speed as i32,
            2,
            30,
            10,
            Some(" ticks"),
            Some("Base hand swing duration in ticks (2 to 30)."),
        );
        let swing_u32 = swing.clamp(2, 30) as u32;
        if swing_u32 != self.config.swing_speed {
            self.config.swing_speed = swing_u32;
            *changed = true;
        }

        f.gap(4);
        if f.button(
            &mut self.ui,
            g,
            "Quick Reset Offsets",
            "Reset X/Y/Z to 0.00",
            false,
            Some("Resets X, Y, and Z viewmodel offsets back to 0.00."),
        ) {
            self.config.x_offset = 0.0;
            self.config.y_offset = 0.0;
            self.config.z_offset = 0.0;
            *changed = true;
        }
    }

    fn draw_general_tab(&mut self, f: &mut Form, g: &mut dyn Gfx, changed: &mut bool) {
        f.heading(g, "Rendering & Immersion");
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "3D Held Blocks",
            "Render held blocks with 3D perspective and depth.",
            &mut self.config.block_render_3d,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Hand Glow & Petal Particles",
            "Emit ambient particles from glowing and floral held items.",
            &mut self.config.hand_particles,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Dynamic Hand Lighting",
            "Cast dynamic colored light from held torches and light sources.",
            &mut self.config.dynamic_lights,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Camera Shake (Eat/Drink/Walk)",
            "Subtle camera motion when eating, drinking, or walking.",
            &mut self.config.camera_shake,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Hand Switch & Bell Sounds",
            "Play tactile audio cues when swapping items or ringing bells.",
            &mut self.config.switch_sounds,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Alternating Sword Combos",
            "Alternate swing directions on consecutive sword attacks.",
            &mut self.config.sword_counter_attack,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Enchanted Tool Outlines",
            "Highlight enchanted held tools with a subtle outline.",
            &mut self.config.enchanted_outlines,
            changed,
        );
    }

    fn draw_punchy_tab(&mut self, f: &mut Form, g: &mut dyn Gfx, changed: &mut bool) {
        f.heading(g, "Animation Engine");
        let mode = f.segmented(
            &mut self.ui,
            g,
            "Animation Mode",
            &["Hold My Items 5.2.3", "Punchy! FPA"],
            i32::from(self.config.punchy_mode),
            Some("Switch between classic Hold My Items 5.2.3 and Punchy! first-person animations."),
        );
        let punchy_on = mode == 1;
        if punchy_on != self.config.punchy_mode {
            self.config.punchy_mode = punchy_on;
            *changed = true;
        }

        slider_f32(
            f,
            &mut self.ui,
            g,
            "Punchy! Anim Speed",
            0.25,
            2.50,
            1.0,
            0.05,
            "%.2fx",
            "Playback speed multiplier for Punchy! animations (0.25x to 2.50x).",
            &mut self.config.punchy_anim_speed,
            changed,
        );

        f.heading(g, "Punchy! Features");
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Punchy! Custom HUD UI",
            "Use the styled Punchy! theme for the in-world HUD overlay.",
            &mut self.config.punchy_custom_ui,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Camera Animations",
            "Apply Punchy! first-person camera tilts and impact motion.",
            &mut self.config.punchy_camera_animations,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Walk Bob & Lean",
            "Procedural arm sway and body lean while moving.",
            &mut self.config.punchy_walk_bob,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Sprint Swing",
            "Blend sprint posture into held item animations.",
            &mut self.config.punchy_sprint_swing,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Swim Animations",
            "Animate arms and held items while swimming.",
            &mut self.config.punchy_swim_anim,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Arm Physics Lag",
            "Add springy inertia to arms when turning the camera.",
            &mut self.config.punchy_arm_physics,
            changed,
        );
        toggle_bool(
            f,
            &mut self.ui,
            g,
            "Show Empty Offhand",
            "Render the empty offhand arm in first-person view.",
            &mut self.config.punchy_show_empty_offhand,
            changed,
        );
    }

    fn draw_actions_tab(&mut self, f: &mut Form, g: &mut dyn Gfx, changed: &mut bool) {
        f.heading(g, "In-World Overlay & Defaults");
        if f.button(
            &mut self.ui,
            g,
            "Punchy! In-World Overlay",
            "Open Overlay",
            false,
            Some("Closes this window and opens the compact in-world Punchy! HUD overlay."),
        ) {
            if self.dirty {
                self.saved = self.config.clone();
                self.dirty = false;
                self.save_config = Some(self.config.clone());
            }
            self.open_overlay = true;
            self.closing = true;
        }

        if f.button(
            &mut self.ui,
            g,
            "Reset All Defaults",
            "Reset All",
            false,
            Some("Restores all Hold My Items and Punchy! settings to their defaults."),
        ) {
            self.config = Config::default();
            self.config.punchy_ui_tab = self.tab;
            *changed = true;
        }

        f.gap(4);
        f.note(
            &mut self.ui,
            g,
            "Changes preview live in-game. Click Save/Done to write config.json, or Cancel to revert.",
            theme().ink_3,
        );
    }

    fn draw_footer(&mut self, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32) {
        let t = theme();
        let by = y0 + 5;
        let bh = 19;

        if self
            .ui
            .button(g, "footer/reset", x0 + 10, by, 60, bh, "Reset", false)
        {
            self.config = Config::default();
            self.config.punchy_ui_tab = self.tab;
            self.mark_changed();
        }

        if self.dirty {
            paint::ink(g, "Not saved yet", x0 + 78, by + 6, t.ink_accent);
        }

        let bw = 64;
        let save_x = x1 - 10 - bw;
        let cancel_x = save_x - 6 - bw;

        let cancel_label = if self.dirty { "Cancel" } else { "Close" };
        if self.ui.button(
            g,
            "footer/cancel",
            cancel_x,
            by,
            bw,
            bh,
            cancel_label,
            false,
        ) {
            self.request_cancel();
        }

        let save_label = if self.dirty { "Save" } else { "Done" };
        if self
            .ui
            .button(g, "footer/save", save_x, by, bw, bh, save_label, true)
        {
            if self.dirty {
                self.request_save_and_close();
            } else {
                self.closing = true;
            }
        }
    }

    pub(in crate::game) fn mouse_moved(&mut self, x: f64, y: f64) {
        self.ui.mouse_moved(x, y);
    }

    pub(in crate::game) fn mouse_down(&mut self, x: f64, y: f64, button: i32) {
        self.ui.mouse_down(x, y, button);
    }

    pub(in crate::game) fn mouse_up(&mut self, x: f64, y: f64, button: i32) {
        self.ui.mouse_up(x, y, button);
    }

    pub(in crate::game) fn scroll(&mut self, x: f64, y: f64, amount: f64) {
        self.ui.scroll(x, y, amount);
    }

    pub(in crate::game) fn key(&mut self, key: KeyCode, mods: ModifiersState) -> bool {
        let Some(code) = winit_key(key) else {
            return false;
        };
        self.ui.key(code, winit_mods(mods));
        true
    }

    pub(in crate::game) fn character(&mut self, text: &str) {
        for ch in text.chars() {
            self.ui.character(ch);
        }
    }

    pub(in crate::game) fn typing(&self) -> bool {
        self.ui.typing()
    }

    pub(in crate::game) fn close(&mut self) {
        self.request_cancel();
    }

    pub(in crate::game) fn take_live_apply(&mut self) -> Option<Config> {
        self.live_apply.take()
    }

    pub(in crate::game) fn take_save(&mut self) -> Option<Config> {
        self.save_config.take()
    }

    pub(in crate::game) fn take_open_overlay(&mut self) -> bool {
        std::mem::take(&mut self.open_overlay)
    }
}

fn toggle_bool(
    f: &mut Form,
    ui: &mut Ui,
    g: &mut dyn Gfx,
    label: &str,
    tip: &str,
    value: &mut bool,
    changed: &mut bool,
) {
    let next = f.toggle(ui, g, label, *value, Some(tip));
    if next != *value {
        *value = next;
        *changed = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn slider_f32(
    f: &mut Form,
    ui: &mut Ui,
    g: &mut dyn Gfx,
    label: &str,
    min: f32,
    max: f32,
    default: f32,
    step: f32,
    fmt: &str,
    tip: &str,
    value: &mut f32,
    changed: &mut bool,
) {
    let next = f.slider(
        ui,
        g,
        label,
        *value,
        min,
        max,
        default,
        step,
        fmt,
        Some(tip),
    );
    if (next - *value).abs() > 1e-5 {
        *value = next;
        *changed = true;
    }
}

impl Game<'_> {
    /// Opens the Jacaranda-style Hold My Items settings screen over `parent`.
    pub(in crate::game) fn open_holdmyitems(&mut self, parent: Screen) {
        if self.hmi_screen.is_some() {
            return;
        }
        let screen = HmiScreen::new(self, parent);
        self.hmi_screen = Some(screen);
        self.set_screen(Screen::HoldMyItems);
    }

    /// Draws one frame of `Screen::HoldMyItems` and applies any live or persisted config changes.
    pub(in crate::game) fn draw_holdmyitems(&mut self, batch: &mut HudBatch) {
        let Some(mut screen) = self.hmi_screen.take() else {
            self.set_screen(Screen::Playing);
            return;
        };
        let open = screen.frame(self, batch);
        if let Some(cfg) = screen.take_live_apply() {
            apply_config(Ok(cfg));
        }
        if let Some(cfg) = screen.take_save() {
            self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &cfg.to_json());
            apply_config(Ok(cfg));
        }
        let open_overlay = screen.take_open_overlay();
        let parent = screen.parent();
        if open_overlay {
            self.hmi_screen = None;
            self.open_punchy_overlay();
        } else if !open {
            self.hmi_screen = None;
            self.set_screen(parent);
        } else {
            self.hmi_screen = Some(screen);
        }
    }

    pub(in crate::game) fn holdmyitems_cursor_moved(&mut self) {
        let (x, y) = (f64::from(self.cursor.0), f64::from(self.cursor.1));
        if let Some(screen) = &mut self.hmi_screen {
            screen.mouse_moved(x, y);
        }
    }

    pub(in crate::game) fn holdmyitems_mouse(&mut self, pressed: bool, button: MouseButton) {
        let index = winit_button(button);
        if index < 0 {
            return;
        }
        let (x, y) = (f64::from(self.cursor.0), f64::from(self.cursor.1));
        if let Some(screen) = &mut self.hmi_screen {
            if pressed {
                screen.mouse_down(x, y, index);
            } else {
                screen.mouse_up(x, y, index);
            }
        }
    }

    pub(in crate::game) fn holdmyitems_scroll(&mut self, amount: f64) {
        let (x, y) = (f64::from(self.cursor.0), f64::from(self.cursor.1));
        if let Some(screen) = &mut self.hmi_screen {
            screen.scroll(x, y, amount);
        }
    }

    pub(in crate::game) fn holdmyitems_screen_key(&mut self, key: KeyCode) -> bool {
        let mods = self.modifiers;
        let Some(screen) = &mut self.hmi_screen else {
            return false;
        };
        screen.key(key, mods)
    }

    pub(in crate::game) fn holdmyitems_screen_text(&mut self, text: &str) {
        if let Some(screen) = &mut self.hmi_screen {
            screen.character(text);
        }
    }

    pub(in crate::game) fn holdmyitems_screen_typing(&self) -> bool {
        self.hmi_screen.as_ref().is_some_and(HmiScreen::typing)
    }

    pub(in crate::game) fn holdmyitems_screen_close(&mut self) {
        if let Some(screen) = &mut self.hmi_screen {
            screen.close();
        }
    }

    /// Reloads `config.json` from disk into the active HMI state if needed.
    #[allow(dead_code)]
    pub(in crate::game) fn holdmyitems_reload_config(&self) {
        apply_config(read_config(self));
    }
}
