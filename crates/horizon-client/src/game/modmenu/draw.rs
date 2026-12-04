//! Shared drawing primitives for Mod Menu widgets, badges, buttons, and text wrapping.

use horizon_client::{
    hud::{HudAtlas, HudBatch},
    ui,
};

use super::config::ModMenuConfig;
use super::lang::{has_key, tr, tr_args};
use super::layout::Rect;
use super::model::{Badge, Catalog, ModInfo};

pub fn fit_text(atlas: &HudAtlas, text: &str, max_w: f32) -> String {
    if HudBatch::text_width(atlas, text) <= max_w {
        return text.to_owned();
    }
    let mut s = text.to_owned();
    while !s.is_empty() && HudBatch::text_width(atlas, &format!("{s}...")) > max_w {
        s.pop();
    }
    format!("{s}...")
}

pub fn wrap_lines(atlas: &HudAtlas, text: &str, max_w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let next = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if HudBatch::text_width(atlas, &next) > max_w && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                line = word.to_owned();
            } else {
                line = next;
            }
        }
        lines.push(line);
    }
    lines
}

pub fn draw_wrapped_string(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    text: &str,
    x: f32,
    y: f32,
    max_w: f32,
    max_lines: usize,
    rgb: u32,
) {
    let lines = wrap_lines(atlas, text, max_w);
    let count = lines.len().min(max_lines);
    for (i, line) in lines.iter().take(count).enumerate() {
        let shown = if i + 1 == max_lines && lines.len() > max_lines {
            fit_text(atlas, &format!("{line}..."), max_w)
        } else {
            line.clone()
        };
        batch.text(atlas, &shown, x, y + i as f32 * 9.0, rgb, false);
    }
}

pub fn draw_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    r: Rect,
    label: &str,
    cursor: (f32, f32),
    active: bool,
    focused: bool,
) {
    let hot = active && (r.contains([cursor.0, cursor.1]) || focused);
    let sprite = if !active {
        "gui/sprites/widget/button_disabled"
    } else if hot {
        "gui/sprites/widget/button_highlighted"
    } else {
        "gui/sprites/widget/button"
    };
    ui::nine_slice(batch, atlas, sprite, r.x, r.y, r.w, r.h, u32::MAX);
    let shown = fit_text(atlas, label, (r.w - 8.0).max(8.0));
    let tw = HudBatch::text_width(atlas, &shown);
    let color = if !active {
        0xFFA0_A0A0
    } else if hot {
        0xFFFF_FFA0
    } else {
        0xFFFF_FFFF
    };
    batch.text(
        atlas,
        &shown,
        r.x + ((r.w - tw) / 2.0).floor(),
        r.y + ((r.h - 8.0) / 2.0).floor(),
        color,
        true,
    );
}

pub fn draw_badge(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, badge: Badge) -> f32 {
    let label = tr(badge.key());
    let w = HudBatch::text_width(atlas, &label).ceil() + 6.0;
    let outline = badge.outline();
    let fill = badge.fill();
    batch.fill(atlas, x + 1.0, y - 1.0, w - 1.0, 1.0, outline);
    batch.fill(atlas, x, y, 1.0, 9.0, outline);
    batch.fill(atlas, x + 1.0, y + 9.0, w - 1.0, 1.0, outline);
    batch.fill(atlas, x + w, y, 1.0, 9.0, outline);
    batch.fill(atlas, x + 1.0, y, w - 1.0, 9.0, fill);
    batch.text(atlas, &label, x + 3.0, y + 1.0, 0xFFCA_CACA, false);
    w + 3.0
}

pub fn draw_badges(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    start_x: f32,
    start_y: f32,
    max_x: f32,
    m: &ModInfo,
) {
    let mut bx = start_x;
    for &badge in &m.badges {
        let label = tr(badge.key());
        let w = HudBatch::text_width(atlas, &label).ceil() + 6.0;
        if bx + w < max_x {
            bx += draw_badge(batch, atlas, bx, start_y, badge);
        }
    }
}

pub fn draw_update_badge(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32) {
    batch.sprite_scaled(
        atlas,
        "gui/sprites/icon/trial_available",
        x,
        y,
        8.0,
        8.0,
        u32::MAX,
    );
}

pub fn draw_java_icon_bg(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    m: &ModInfo,
    config: &ModMenuConfig,
    x: f32,
    y: f32,
    size: f32,
) {
    let color = if !config.random_java_colors {
        0xFFDD_5656
    } else {
        let mut h: u32 = 2166136261;
        for b in m.name.bytes().chain(m.version.bytes()) {
            h = (h ^ u32::from(b)).wrapping_mul(16777619);
        }
        let hue = (h % 360) as f32;
        hsv_to_argb(hue, 0.75, 0.9)
    };
    batch.fill(atlas, x, y, size, size, color);
}

fn hsv_to_argb(h: f32, s: f32, v: f32) -> u32 {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h as u32) / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to_u8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    0xFF00_0000 | (to_u8(r) << 16) | (to_u8(g) << 8) | to_u8(b)
}

pub fn draw_mod_icon(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    m: &ModInfo,
    config: &ModMenuConfig,
    x: f32,
    y: f32,
    size: f32,
) {
    if m.id == "java" {
        draw_java_icon_bg(batch, atlas, m, config, x, y, size);
        return;
    }
    let sprite = if m.id == "minecraft" {
        "gui/sprites/icon/info"
    } else {
        "gui/sprites/pack/unknown"
    };
    // Fallback tiled/colored icon box with mod initial if no dedicated sprite is in atlas.
    if atlas.sprites.contains_key(sprite) {
        batch.sprite_scaled(atlas, sprite, x, y, size, size, u32::MAX);
    } else {
        let hash = m.id.bytes().fold(0x811c_9dc5_u32, |acc, b| {
            (acc ^ u32::from(b)).wrapping_mul(16777619)
        });
        let bg = hsv_to_argb((hash % 360) as f32, 0.45, 0.45);
        batch.fill(atlas, x, y, size, size, 0xFF18_1818);
        batch.fill(atlas, x + 1.0, y + 1.0, size - 2.0, size - 2.0, bg);
        let letter = m
            .translated_name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        let lw = HudBatch::text_width(atlas, &letter);
        batch.text(
            atlas,
            &letter,
            x + ((size - lw) / 2.0).floor(),
            y + ((size - 8.0) / 2.0).floor(),
            0xFFFF_FFFF,
            true,
        );
    }
}

pub fn mods_button_label(catalog: &Catalog, config: &ModMenuConfig, is_title: bool) -> String {
    let base = tr("modmenu.title");
    if !config.mod_count_location.on_mods_button() {
        return base;
    }
    let short = if is_title {
        config.mods_button_style.short_text()
    } else {
        config.game_menu_button_style.short_text()
    };
    let count = catalog.displayed_count(config).to_string();
    if short {
        format!("{base} {}", tr_args("modmenu.loaded.short", &[&count]))
    } else {
        let specific = format!("modmenu.loaded.{count}");
        let key = if config.easter_eggs && has_key(&format!("{specific}.secret")) {
            format!("{specific}.secret")
        } else if has_key(&specific) {
            specific
        } else {
            "modmenu.loaded".to_owned()
        };
        format!("{base} {}", tr_args(&key, &[&count]))
    }
}

pub fn title_mod_count_suffix(catalog: &Catalog, config: &ModMenuConfig) -> String {
    if !config.modify_title_screen || !config.mod_count_location.on_title_screen() {
        return String::new();
    }
    let count = catalog.displayed_count(config);
    let count_str = count.to_string();
    let specific = format!("modmenu.mods.{count_str}");
    let key = if config.easter_eggs && has_key(&format!("{specific}.secret")) {
        format!("{specific}.secret")
    } else if has_key(&specific) {
        specific
    } else if count == 1 {
        "modmenu.mods.1".to_owned()
    } else {
        "modmenu.mods.n".to_owned()
    };
    tr_args(&key, &[&count_str])
}

pub fn showing_text(counts: [usize; 4]) -> String {
    let [shown_mods, total_mods, shown_libs, total_libs] = counts;
    let one = |n: usize| if n == 1 { "1" } else { "n" };
    let fmt_count = |shown: usize, total: usize| {
        if shown == total {
            total.to_string()
        } else {
            format!("{shown}/{total}")
        }
    };
    let m_str = fmt_count(shown_mods, total_mods);
    let l_str = fmt_count(shown_libs, total_libs);
    if total_libs == 0 {
        tr_args(
            &format!("modmenu.showingMods.{}", one(total_mods)),
            &[&m_str],
        )
    } else if total_mods == 0 {
        tr_args(
            &format!("modmenu.showingLibraries.{}", one(total_libs)),
            &[&l_str],
        )
    } else {
        tr_args(
            &format!(
                "modmenu.showingModsLibraries.{}.{}",
                one(total_mods),
                one(total_libs)
            ),
            &[&m_str, &l_str],
        )
    }
}

pub fn draw_scrollbar(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    h: f32,
    scroll: f32,
    max_scroll: f32,
) {
    if max_scroll <= 0.0 || h <= 0.0 {
        return;
    }
    let content_h = h + max_scroll;
    let thumb_h = ((h * h) / content_h).round().clamp(16.0, h);
    let thumb_y = y + ((h - thumb_h) * (scroll / max_scroll)).round();
    batch.fill(atlas, x, y, 6.0, h, 0xFF00_0000);
    batch.fill(atlas, x, thumb_y, 6.0, thumb_h, 0xFF80_8080);
    batch.fill(
        atlas,
        x,
        thumb_y,
        5.0,
        (thumb_h - 1.0).max(1.0),
        0xFFC0_C0C0,
    );
}
