// EaseGUI for Starling: widgets ease in when a screen opens.
//
// Injected as `crate::ui::easegui` (ui.rs of horizon-client-render). The Java mod pushes a
// pose-stack transform around a widget's draw; Starling's menus are vertices in a
// `HudBatch`, so the HEAD hook of a draw function notes where its vertices start and the
// RETURN hook maps them with the animation's `Transform`.
//
// Ported from EaseGUI by Weyne1 (LGPL-3.0); the animation maths is in `easegui_core`.
use crate::ui::easegui_core::{
    animator::{begin_widget, WidgetContext},
    category::WidgetCategory,
    config::EaseGuiConfig,
    state::{ScreenTracker, WidgetKey, WidgetStates},
    transform::{scale_alpha_abgr, Rect, Transform},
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
    /// Open draws: where the widget's vertices start and the transform to apply.
    stack: Vec<(usize, Option<Transform>)>,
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
            stack: Vec::new(),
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
        // A new frame is the first widget more than a millisecond after the last one.
        if now > rt.last_frame_ms + 1 {
            rt.tracker
                .increment_frame(screen.0 as i32, screen.1 as i32);
            if rt.tracker.frame_id() % 600 == 0 {
                let frame = rt.tracker.frame_id();
                rt.states.prune(frame, 120);
            }
        }
        rt.last_frame_ms = now;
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
    let Some((start, t)) = with(|rt| rt.stack.pop()) else {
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
