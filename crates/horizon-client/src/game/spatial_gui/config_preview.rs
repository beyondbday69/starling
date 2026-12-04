//! Live config screen previews (`config/preview/{AnimationPreview, CurvePreview,
//! DropShadowPreview, ScreenAlphaPreview, WorldEffectPreview}.java`).

use super::config::{SpatialGuiConfig, WorldEffect};
use super::lang;
use super::util;
use horizon_client::hud::{HudAtlas, HudBatch, rgba};
use std::time::{SystemTime, UNIX_EPOCH};

const SKY_BLUE: u32 = 0x5AB4FF;
const DARK_GRAY: u32 = 0x262B36;
const DARKEST_GRAY: u32 = 0x12151C;
const LIGHT_GRAY: u32 = 0xA0A8B8;

/// Renders the `AnimationPreview` widget inside `x, y, width`. Returns consumed height.
pub fn render_animation_preview(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cfg: &SpatialGuiConfig,
    x: f32,
    y: f32,
    width: f32,
) -> f32 {
    let height = (width * 0.5).max(40.0);
    let scale_ms = cfg.open_animation_duration_ms.max(1);
    let cycle_ms = scale_ms + 700;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let elapsed = (now_ms % cycle_ms) as f32;
    let progress = (elapsed / scale_ms as f32).min(1.0);
    let eased = util::ease(cfg.open_animation_easing, progress);
    let scale = 0.25 + 0.75 * eased;

    let title = lang::tr("yacl3.spatial-gui.config.preview.title");
    let tw = HudBatch::text_width(atlas, &title);
    batch.text(atlas, &title, x + (width - tw) * 0.5, y, 0xFFFF_FFFF, true);

    let half_w = (width * 0.3 * scale).round();
    let half_h = (height * 0.35 * scale).round();
    let cx = x + width * 0.5;
    let cy = y + height * 0.5 + 5.0;
    let left = cx - half_w;
    let top = cy - half_h;
    let w = (half_w * 2.0).max(2.0);
    let h = (half_h * 2.0).max(2.0);

    let alpha_u8 = (eased.clamp(0.15, 1.0) * 255.0).round() as u8;
    let bg = rgba(
        ((DARK_GRAY >> 16) & 0xFF) as u8,
        ((DARK_GRAY >> 8) & 0xFF) as u8,
        (DARK_GRAY & 0xFF) as u8,
        alpha_u8,
    );
    let border = rgba(
        ((SKY_BLUE >> 16) & 0xFF) as u8,
        ((SKY_BLUE >> 8) & 0xFF) as u8,
        (SKY_BLUE & 0xFF) as u8,
        alpha_u8,
    );
    batch.fill(atlas, left, top, w, h, bg);
    draw_outline(batch, atlas, left, top, w, h, border);
    height
}

/// Renders the top-down `CurvePreview` for either third-person or first-person arc degrees.
pub fn render_curve_preview(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cfg: &SpatialGuiConfig,
    third_person: bool,
    x: f32,
    y: f32,
    width: f32,
) -> f32 {
    let height = (width * 0.5 + 24.0).max(56.0);
    let mut degrees = if third_person {
        cfg.third_person_curved_screen_arc_degrees
    } else {
        cfg.first_person_curved_screen_arc_degrees
    };
    if degrees.abs() < 1.0 {
        degrees = 1.0;
    }
    let arc = -degrees.to_radians();
    let radius = (width * 0.7) / arc;
    let cx = x + width * 0.5;
    let cy = y + height * 0.5;

    let steps = (width as i32).max(16);
    for i in 0..steps {
        let angle = arc * (i as f32 / steps as f32 - 0.5);
        let px = cx + radius * angle.sin();
        let py = cy - radius * (1.0 - angle.cos());
        batch.fill(atlas, px, py, 1.5, 1.5, rgba(255, 255, 255, 255));
    }

    let title = lang::tr("yacl3.spatial-gui.config.preview.top-down");
    let tw = HudBatch::text_width(atlas, &title);
    batch.text(
        atlas,
        &title,
        x + (width - tw) * 0.5,
        y + 4.0,
        0xFFFF_FFFF,
        true,
    );

    let arrow_w = HudBatch::text_width(atlas, "↑");
    batch.text(
        atlas,
        "↑",
        x + (width - arrow_w) * 0.5,
        y + height - 16.0,
        0xFFFF_FFFF,
        true,
    );
    height
}

/// Renders `DropShadowPreview` showing shadow alpha and horizontal/vertical offset.
pub fn render_drop_shadow_preview(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cfg: &SpatialGuiConfig,
    x: f32,
    y: f32,
    width: f32,
) -> f32 {
    let height = (width * 0.5).max(40.0);
    let alpha = (cfg.drop_shadow_opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let dx = ((cfg.drop_shadow_x_offset / 0.05).clamp(-1.0, 1.0) * 10.0).round();
    let dy = -((cfg.drop_shadow_y_offset / 0.05).clamp(-1.0, 1.0) * 10.0).round();

    batch.fill(
        atlas,
        x,
        y,
        width,
        height,
        rgba(
            ((LIGHT_GRAY >> 16) & 0xFF) as u8,
            ((LIGHT_GRAY >> 8) & 0xFF) as u8,
            (LIGHT_GRAY & 0xFF) as u8,
            40,
        ),
    );

    let pw = width * 0.5;
    let ph = height * 0.6;
    let left = x + (width - pw) * 0.5;
    let top = y + (height - ph) * 0.5;

    batch.fill(atlas, left + dx, top + dy, pw, ph, rgba(0, 0, 0, alpha));
    batch.fill(
        atlas,
        left,
        top,
        pw,
        ph,
        rgba(
            ((SKY_BLUE >> 16) & 0xFF) as u8,
            ((SKY_BLUE >> 8) & 0xFF) as u8,
            (SKY_BLUE & 0xFF) as u8,
            255,
        ),
    );
    batch.fill(
        atlas,
        left + 1.0,
        top + 1.0,
        (pw - 2.0).max(1.0),
        (ph - 2.0).max(1.0),
        rgba(
            ((DARKEST_GRAY >> 16) & 0xFF) as u8,
            ((DARKEST_GRAY >> 8) & 0xFF) as u8,
            (DARKEST_GRAY & 0xFF) as u8,
            255,
        ),
    );
    height
}

/// Renders `ScreenAlphaPreview` showing the translucent panel and border.
pub fn render_screen_alpha_preview(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cfg: &SpatialGuiConfig,
    x: f32,
    y: f32,
    width: f32,
) -> f32 {
    let height = (width * 0.5).max(40.0);
    let alpha = (cfg.screen_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    let pw = (width * 0.6).round();
    let ph = (height * 0.7).round();
    let left = x + (width - pw) * 0.5;
    let top = y + (height - ph) * 0.5;

    let bg = rgba(
        ((DARK_GRAY >> 16) & 0xFF) as u8,
        ((DARK_GRAY >> 8) & 0xFF) as u8,
        (DARK_GRAY & 0xFF) as u8,
        alpha,
    );
    let border = rgba(
        ((SKY_BLUE >> 16) & 0xFF) as u8,
        ((SKY_BLUE >> 8) & 0xFF) as u8,
        (SKY_BLUE & 0xFF) as u8,
        alpha,
    );
    batch.fill(atlas, left, top, pw, ph, bg);
    draw_outline(batch, atlas, left, top, pw, ph, border);
    height
}

/// Renders `WorldEffectPreview` (before/after HSV spectrum strip).
pub fn render_world_effect_preview(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cfg: &SpatialGuiConfig,
    x: f32,
    y: f32,
    width: f32,
) -> f32 {
    let grad_h = 16.0;
    let gap = 4.0;
    let cols = (width as i32).max(16);
    let block_w = (cols / 16).max(1);
    let after_top = y + grad_h + gap;

    for col in 0..cols {
        let pos = col as f32 / cols as f32;
        let src_pos = if cfg.world_effect == WorldEffect::Pixelate {
            let center = ((col / block_w) * block_w) as f32 + block_w as f32 * 0.5;
            (center / cols as f32).min(1.0)
        } else {
            pos
        };
        let (r0, g0, b0) = hsv_to_rgb(pos * 0.85, 0.65, 0.9);
        let (r1, g1, b1) =
            apply_world_effect(cfg.world_effect, hsv_to_rgb(src_pos * 0.85, 0.65, 0.9));
        let cx = x + col as f32;
        batch.fill(atlas, cx, y, 1.0, grad_h, rgba(r0, g0, b0, 255));
        batch.fill(atlas, cx, after_top, 1.0, grad_h, rgba(r1, g1, b1, 255));
    }
    grad_h * 2.0 + gap
}

fn draw_outline(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, w: f32, h: f32, col: u32) {
    batch.fill(atlas, x, y, w, 1.0, col);
    batch.fill(atlas, x, y + h - 1.0, w, 1.0, col);
    batch.fill(atlas, x, y, 1.0, h, col);
    batch.fill(atlas, x + w - 1.0, y, 1.0, h, col);
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h6 = (h.fract() * 6.0).clamp(0.0, 6.0);
    let f = h6.fract();
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match (h6.floor() as i32) % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    (
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    )
}

fn apply_world_effect(effect: WorldEffect, (r, g, b): (u8, u8, u8)) -> (u8, u8, u8) {
    let (rf, gf, bf) = (r as f32, g as f32, b as f32);
    let gray = rf * 0.2126 + gf * 0.7152 + bf * 0.0722;
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let (ro, go, bo) = match effect {
        WorldEffect::Dim => (rf * 0.5, gf * 0.5, bf * 0.5),
        WorldEffect::Dark => (rf * 0.25, gf * 0.25, bf * 0.25),
        WorldEffect::Grayscale => (gray, gray, gray),
        WorldEffect::Desaturate => (
            lerp(rf, gray, 0.6),
            lerp(gf, gray, 0.6),
            lerp(bf, gray, 0.6),
        ),
        _ => (rf, gf, bf),
    };
    (
        ro.clamp(0.0, 255.0).round() as u8,
        go.clamp(0.0, 255.0).round() as u8,
        bo.clamp(0.0, 255.0).round() as u8,
    )
}
