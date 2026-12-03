// EaseGUI for Starling: widgets ease in when a screen opens.
//
// Injected as `crate::ui::easegui` (ui.rs of horizon-client-render). The Java mod pushes a
// pose-stack transform around a widget's draw; Starling's menus are vertices in a
// `HudBatch`, so the HEAD hook of a draw function notes where its vertices start and the
// RETURN hook maps them with the animation's `Transform`.
//
// Ported from EaseGUI by Weyne1 (LGPL-3.0); the animation maths is in `easegui_core`.
use crate::ui::easegui_core::{
    animator::{WidgetContext, begin_widget},
    category::WidgetCategory,
    config::EaseGuiConfig,
    state::{ScreenTracker, WidgetKey, WidgetStates},
    transform::{Rect, Transform, scale_alpha_abgr},
};
use std::cell::RefCell;
use std::time::Instant;

pub const ID: &str = "easegui";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str = "Animates menus: buttons and sliders slide, scale and fade in.";

struct Runtime {
    config: EaseGuiConfig,
    tracker: ScreenTracker,
    states: WidgetStates,
    epoch: Instant,
    last_frame_ms: i64,
    last_vertex_count: usize,
    /// Open draws: where the widget's vertices start and the transform to apply.
    stack: Vec<(usize, Option<Transform>)>,
    /// The title screen's button being drawn: its loop has no function to wrap, so
    /// each button's draw is closed by the next one (or by the end of the screen).
    pending: Option<(usize, Option<Transform>)>,
    last_logo_ms: i64,
    last_container_ms: i64,
}

fn config_path() -> std::path::PathBuf {
    std::path::PathBuf::from("config").join("easegui.json")
}

impl Runtime {
    fn new() -> Self {
        let mut config = EaseGuiConfig::load(&config_path());
        if config.merge_defaults() {
            let _ = std::fs::create_dir_all("config");
            let _ = config.save(&config_path());
        }
        Runtime {
            config,
            tracker: ScreenTracker::new(),
            states: WidgetStates::default(),
            epoch: Instant::now(),
            last_frame_ms: -1,
            last_vertex_count: 0,
            stack: Vec::new(),
            pending: None,
            last_logo_ms: -1,
            last_container_ms: -1,
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<Option<Runtime>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RUNTIME.with(|r| f(r.borrow_mut().get_or_insert_with(Runtime::new)))
}

/// HEAD of a widget draw: `kind` picks the category, `rect` is [x, y, w, h] in GUI pixels.
pub fn begin(vertex_count: usize, kind: WidgetCategory, rect: [f32; 4], screen: (f32, f32)) {
    with(|rt| {
        let now = rt.epoch.elapsed().as_millis() as i64;
        // A new frame starts when the HUD batch resets (smaller vertex count) or
        // after an idle gap, never mid-frame if drawing widgets takes > 1 ms.
        if rt.last_frame_ms < 0
            || vertex_count < rt.last_vertex_count
            || now > rt.last_frame_ms + 500
        {
            rt.tracker.increment_frame(screen.0 as i32, screen.1 as i32);
            if rt.tracker.frame_id() % 600 == 0 {
                let frame = rt.tracker.frame_id();
                rt.states.prune(frame, 120);
            }
        }
        rt.last_frame_ms = now;
        rt.last_vertex_count = vertex_count;
        let key = WidgetKey {
            screen: 0,
            x: rect[0] as i32,
            y: rect[1] as i32,
            width: rect[2] as i32,
            height: rect[3] as i32,
        };
        let ctx = WidgetContext {
            screen_id: "global",
            category: kind,
            rect: Rect::new(rect[0], rect[1], rect[2], rect[3]),
            base_alpha: 1.0,
            screen_size: (screen.0 as i32, screen.1 as i32),
            in_container_screen: false,
            parent_animation: false,
        };
        let state = rt.states.get_mut(key);
        let t = begin_widget(&rt.config, &ctx, state, &rt.tracker, now);
        rt.stack.push((vertex_count, t));
    });
}

/// RETURN of a widget draw: apply the transform to what it drew.
pub fn end(vertices: &mut [crate::hud::HudVertex]) {
    let Some((start, t)) = with(|rt| {
        rt.last_vertex_count = rt.last_vertex_count.max(vertices.len());
        rt.stack.pop()
    }) else {
        return;
    };
    let Some(t) = t else { return };
    if start > vertices.len() {
        return;
    }
    for v in &mut vertices[start..] {
        v.pos = t.map_point(v.pos);
        v.color = scale_alpha_abgr(v.color, t.alpha);
    }
}

fn apply(t: Transform, vertices: &mut [crate::hud::HudVertex], start: usize) {
    if start > vertices.len() {
        return;
    }
    for v in &mut vertices[start..] {
        v.pos = t.map_point(v.pos);
        v.color = scale_alpha_abgr(v.color, t.alpha);
    }
}

/// Close the title button drawn last, if any.
pub fn close_pending(vertices: &mut [crate::hud::HudVertex]) {
    if let Some((start, Some(t))) = with(|rt| {
        rt.last_vertex_count = rt.last_vertex_count.max(vertices.len());
        rt.pending.take()
    }) {
        apply(t, vertices, start);
    }
}

/// The title screen's buttons: closes the previous button, then opens this one.
pub fn begin_pending(vertices: &mut [crate::hud::HudVertex], rect: [f32; 4], screen: (f32, f32)) {
    close_pending(vertices);
    let start = vertices.len();
    begin(start, WidgetCategory::ButtonLike, rect, screen);
    with(|rt| rt.pending = rt.stack.pop());
}

/// Where each letter of the logo ends in the 256-wide sprite, M I N E C R A F T left to
/// right. The letters overlap by a few pixels, so the cuts sit in the middle of each
/// overlap (worked out from the Java mod's per-letter textures).
const LETTER_CUTS: [f32; 10] = [
    0.0, 48.0, 61.0, 91.0, 117.0, 144.0, 171.0, 199.0, 225.0, 256.0,
];

const LOGO_SPRITE: &str = "gui/title/minecraft";

/// `LogoAnimator.render`: draws the title logo and edition banner with their animations.
/// Returns false when the logo is not animated, so the game draws it as it does.
pub fn draw_logo(batch: &mut crate::hud::HudBatch, atlas: &crate::hud::HudAtlas, w: f32) -> bool {
    use crate::ui::easegui_core::animator::{edition_elapsed, logo_cascade_delay, logo_settings};
    let (Some(logo_rect), Some(edition_rect)) = (
        atlas.sprites.get(LOGO_SPRITE).copied(),
        atlas.sprites.get(crate::title_edition::SPRITE).copied(),
    ) else {
        return false;
    };
    with(|rt| {
        let now = rt.epoch.elapsed().as_millis() as i64;
        let Some(logo) = logo_settings(&rt.config).cloned() else {
            return false;
        };
        // The title came back after other screens: the animation starts again.
        if rt.last_logo_ms < 0 || now - rt.last_logo_ms > 500 {
            rt.tracker.on_screen_opened(false, false);
        }
        rt.last_logo_ms = now;
        let start = rt.tracker.title_actual_start_time(now, false);

        let x0 = (w / 2.0).floor() - 128.0;
        let whole = Rect::new(x0, 30.0, 256.0, 44.0);
        let profile = logo.logo_profile.as_ref();

        // The logo: 44 of the sprite's 64 rows, cut into letters.
        let (v_span, u_span) = (logo_rect.v1 - logo_rect.v0, logo_rect.u1 - logo_rect.u0);
        for i in 0..9 {
            let (a, b) = if logo.animate_whole_text {
                (0.0, 256.0)
            } else {
                (LETTER_CUTS[i], LETTER_CUTS[i + 1])
            };
            if logo.animate_whole_text && i > 0 {
                break;
            }
            let elapsed = if logo.animate_whole_text {
                now - start
            } else {
                now - start - logo_cascade_delay(profile, i)
            };
            let t = Transform::from_elapsed(&rt.config, profile, whole, elapsed, 1.0);
            let mut r = logo_rect;
            r.u0 = logo_rect.u0 + u_span * a / 256.0;
            r.u1 = logo_rect.u0 + u_span * b / 256.0;
            r.v1 = logo_rect.v0 + v_span * 44.0 / 64.0;
            let first = batch.vertices.len();
            batch.rect_uv(x0 + a, 30.0, b - a, 44.0, r, u32::MAX);
            if let Some(t) = t {
                apply(t, &mut batch.vertices, first);
            }
        }

        // The edition banner waits for the last letter.
        let (ex, ey) = ((w / 2.0).floor() - 64.0, 30.0 + 44.0 - 7.0);
        let erect = Rect::new(ex, ey, 128.0, 14.0);
        let elapsed = edition_elapsed(&logo, start, now);
        let t = match logo.edition_profile.as_ref() {
            Some(p) => Transform::from_elapsed(&rt.config, Some(p), erect, elapsed, 1.0),
            None => None,
        };
        let mut r = edition_rect;
        r.v1 = edition_rect.v0 + (edition_rect.v1 - edition_rect.v0) * 14.0 / 16.0;
        let first = batch.vertices.len();
        batch.rect_uv(ex, ey, 128.0, 14.0, r, u32::MAX);
        if let Some(t) = t {
            apply(t, &mut batch.vertices, first);
        }
        true
    })
}

/// HEAD of an inventory screen's draw: the panel eases in as one.
pub fn begin_container(vertex_count: usize, screen_id: &str, size: (f32, f32)) {
    use crate::ui::easegui_core::animator::begin_container;
    with(|rt| {
        let now = rt.epoch.elapsed().as_millis() as i64;
        // Not drawn for a moment: the screen was closed, so it opens again.
        if rt.last_container_ms < 0 || now - rt.last_container_ms > 500 {
            rt.tracker.on_screen_opened(false, true);
        }
        rt.last_container_ms = now;
        let bounds = Rect::new((size.0 - 176.0) / 2.0, (size.1 - 166.0) / 2.0, 176.0, 166.0);
        let t = begin_container(&rt.config, screen_id, &mut rt.tracker, bounds, now);
        rt.stack.push((vertex_count, t));
    });
}

/// RETURN of an inventory screen's draw. The dimming fill over the whole screen that
/// opens the draw stays where it is.
pub fn end_container(vertices: &mut [crate::hud::HudVertex], size: (f32, f32)) {
    let Some((mut start, t)) = with(|rt| {
        rt.last_vertex_count = rt.last_vertex_count.max(vertices.len());
        rt.stack.pop()
    }) else {
        return;
    };
    let Some(t) = t else { return };
    let at_corner = |v: &crate::hud::HudVertex| {
        (v.pos[0] == 0.0 || v.pos[0] == size.0) && (v.pos[1] == 0.0 || v.pos[1] == size.1)
    };
    while start < vertices.len() && at_corner(&vertices[start]) {
        start += 1;
    }
    apply(t, vertices, start);
}
