//! Punchy 3.2b, ported to Horizon as a native mod, stage by stage (see the
//! bundle's `STAGE1_NOTES.md`). The module tree mirrors the Java packages of
//! `punchy.client.*`: `client::animation` holds the animation engine, its data
//! model (`client::animation::data`) and its loaders (`client::animation::io`).
//!
//! Stage 1: the data model, the easing tables and the two animation loaders,
//! plus the bundled animation assets. Nothing renders yet.

pub mod client;

use client::animation::data::animation_clip::AnimationClip;
use std::collections::HashMap;

/// The mod's id: its data folder (`native-data/punchy/`) and its row's id.
pub const ID: &str = "punchy";
pub const NAME: &str = "Punchy";
/// The upstream version this port follows (the Fabric mod's `3.2b`).
pub const VERSION: &str = "3.2b";
pub const DESCRIPTION: &str = "First-person animations. Special thanks to Godku for the support.";

/// Clip/bone-track/keyframe totals of one loaded animation file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadCounts {
    pub clips: usize,
    pub bone_tracks: usize,
    pub keyframes: usize,
}

impl LoadCounts {
    /// Totals over a loaded clip map, the counts the Java loaders' output has:
    /// one keyframe per (bone, timestamp) after a bone's channels are merged.
    pub fn of(clips: &HashMap<String, AnimationClip>) -> Self {
        let mut counts = Self::default();
        counts.clips = clips.len();
        for clip in clips.values() {
            counts.bone_tracks += clip.tracks().len();
            for track in clip.tracks().values() {
                counts.keyframes += track.keyframes().len();
            }
        }
        counts
    }
}

/// The two bundled animation files, parsed: the first-person set
/// (`player.animation.json`, through the first-person loader) and the
/// third-person set (`player_3_p.animation.json`, its own loader).
pub struct BuiltinAnimations {
    pub first_person: HashMap<String, AnimationClip>,
    pub third_person: HashMap<String, AnimationClip>,
    pub first_person_counts: LoadCounts,
    pub third_person_counts: LoadCounts,
}

// The shared engine instance the host glue drives (Stage 2). Built
// once from the bundled animation files; the glue's tick/frame hooks
// feed it snapshots and frame times. The engine holds `Rc` clips and
// is a single-threaded game object (all hooks run on the game
// thread), so it lives in a thread-local, not a lock.
thread_local! {
    static ENGINE: std::cell::RefCell<Option<client::engine::PunchyEngine>> =
        const { std::cell::RefCell::new(None) };
}

/// Build the shared engine from the bundled files' texts if it does
/// not exist yet.
pub fn ensure_engine(first_person_json: &str, third_person_json: &str) {
    ENGINE.with(|engine| {
        if engine.borrow().is_none() {
            let builtin = parse_builtin(first_person_json, third_person_json);
            *engine.borrow_mut() = Some(client::engine::PunchyEngine::new(builtin.first_person));
        }
    });
}

/// True once the glue has built the shared engine.
pub fn engine_started() -> bool {
    ENGINE.with(|engine| engine.borrow().is_some())
}

/// Drive the engine one game tick (a no-op before the glue builds it).
pub fn engine_tick(snapshot: &client::state::PlayerSnapshot) {
    ENGINE.with(|engine| {
        if let Some(engine) = engine.borrow_mut().as_mut() {
            engine.tick(snapshot);
        }
    });
}

/// Drive the engine one render frame and return the merged pose
/// matrices by bone name (empty before the glue builds it).
pub fn engine_frame(
    dt_seconds: f32,
    partial_ticks: f32,
) -> HashMap<String, client::animation::data::mat4::Mat4> {
    ENGINE.with(|engine| match engine.borrow_mut().as_mut() {
        Some(engine) => engine.frame(dt_seconds, partial_ticks),
        None => HashMap::new(),
    })
}

/// The engine's one-line debug state, for the debug chat command.
pub fn engine_debug_state() -> Option<String> {
    ENGINE.with(|engine| engine.borrow().as_ref().map(|engine| engine.debug_state()))
}

/// Parses the bundled animation files' texts through the ported loaders.
pub fn parse_builtin(first_person_json: &str, third_person_json: &str) -> BuiltinAnimations {
    let first_person =
        client::animation::io::punchy_animation_loader::load_all_from_str(first_person_json);
    let third_person =
        client::animation::io::punchy_third_person_animation_loader::load_all_from_str(
            third_person_json,
        );
    BuiltinAnimations {
        first_person_counts: LoadCounts::of(&first_person),
        third_person_counts: LoadCounts::of(&third_person),
        first_person,
        third_person,
    }
}
