//! Punchy 3.2b, ported to Horizon as a native mod, stage by stage (see the
//! bundle's `STAGE1_NOTES.md`). The module tree mirrors the Java packages of
//! `punchy.client.*`: `client::animation` holds the animation engine, its data
//! model (`client::animation::data`) and its loaders (`client::animation::io`).
//!
//! Stage 1: the data model, the easing tables and the two animation loaders,
//! plus the bundled animation assets.
//! Stage 2: the engine core and all state machines, driven by snapshots.
//! Stage 3: the first-person render pipeline (`client::render`,
//! `client::renderer`, `client::model`, `client::modelparts`,
//! `client::bedrockitems`, `client::glow`, `client::fixes`) — the frame's
//! posed arms and camera are computed here and stored for the glue's
//! hand/camera hooks.

pub mod client;
pub mod config;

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
            let mut built = client::engine::PunchyEngine::with_animations(
                builtin.first_person,
                builtin.third_person,
            );
            // Stage 5: a config loaded before the engine existed
            // applies now.
            built.apply_config(current_config(), current_tuning());
            *engine.borrow_mut() = Some(built);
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

/// Stage 6: drain the sounds the engine's last tick decided —
/// (tracked plays, untracked model-part plays, (stop, forget)) —
/// for the glue to resolve against the client's resources and play
/// through the host's local-sound path. Empty before the engine
/// exists.
pub fn engine_take_sound_plays() -> (
    Vec<client::animation::punchy_animation_manager::PendingPlay>,
    Vec<client::animation::punchy_animation_manager::PendingPlay>,
    (bool, bool),
) {
    ENGINE.with(|engine| match engine.borrow_mut().as_mut() {
        Some(engine) => engine.take_sound_plays(),
        None => (Vec::new(), Vec::new(), (false, false)),
    })
}

// Stage 5: the live config + tuning pair. The glue loads them at
// startup (the config from the per-mod setting store, the tuning
// from the bundled template / the mod's data dir), the settings and
// menu glue reads and writes them here, and every change is applied
// to the shared engine so the resolver chain, the boat driver and
// the replay read the real values.
thread_local! {
    static CONFIG: std::cell::RefCell<config::punchy_config::PunchyConfig> =
        std::cell::RefCell::new(config::punchy_config::PunchyConfig::default());
    static TUNING: std::cell::RefCell<config::punchy_tuning_config::TuningData> =
        std::cell::RefCell::new(config::punchy_tuning_config::TuningData::default());
}

/// The live config (Java's defaults until the glue loads one).
pub fn current_config() -> config::punchy_config::PunchyConfig {
    CONFIG.with(|config| config.borrow().clone())
}

/// The live tuning data (empty until the glue loads it).
pub fn current_tuning() -> config::punchy_tuning_config::TuningData {
    TUNING.with(|tuning| tuning.borrow().clone())
}

/// Store a new config + tuning pair and apply it to the shared
/// engine (built or not — `ensure_engine` applies the stored pair
/// when it builds the engine after this call).
pub fn set_config(
    config: config::punchy_config::PunchyConfig,
    tuning: config::punchy_tuning_config::TuningData,
) {
    CONFIG.with(|stored| *stored.borrow_mut() = config.clone());
    TUNING.with(|stored| *stored.borrow_mut() = tuning.clone());
    ENGINE.with(|engine| {
        if let Some(engine) = engine.borrow_mut().as_mut() {
            engine.apply_config(config, tuning);
        }
    });
}

/// Store a new config, keeping the current tuning data.
pub fn set_config_only(config: config::punchy_config::PunchyConfig) {
    let tuning = current_tuning();
    set_config(config, tuning);
}

// Stage 3: the player geometry the arm posing composes against, and
// the last frame's posed arms + camera. The frame hook computes the
// pose once per frame; the hand-render and camera-shake hooks (which
// fire later in the same frame, without a frame step of their own)
// read it back instead of re-advancing playback.
thread_local! {
    static PLAYER_GEO: std::cell::RefCell<Option<client::model::simple_bedrock_geo::SimpleBedrockGeo>> =
        const { std::cell::RefCell::new(None) };
    static LAST_POSES: std::cell::RefCell<Option<client::render::punchy_player_renderer::FramePose>> =
        const { std::cell::RefCell::new(None) };
    // Stage 4a: the last frame's third-person pose matrices, computed
    // from the TP manager alongside the first-person frame pose.
    // Stored (and reported by the debug command through the engine)
    // up to the pose-application boundary — Stage 4b's render-pose
    // hook is what will consume them.
    static LAST_TP_POSES: std::cell::RefCell<std::collections::HashMap<String, client::animation::data::mat4::Mat4>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Parse and store the player geometry (`player.geo.json`), once.
pub fn ensure_player_geo(text: &str) {
    PLAYER_GEO.with(|geo| {
        if geo.borrow().is_none() {
            *geo.borrow_mut() =
                client::model::simple_bedrock_geo::SimpleBedrockGeo::parse_file(text);
        }
    });
}

/// True once the player geometry is stored.
pub fn player_geo_ready() -> bool {
    PLAYER_GEO.with(|geo| geo.borrow().is_some())
}

/// Drive the engine one render frame and build the frame's posed
/// arms + camera pose, stored for the frame's other hooks. Returns
/// the pose, or None before the engine/geometry exist.
pub fn engine_frame_pose(
    dt_seconds: f32,
    partial_ticks: f32,
    main_arm: client::state::Arm,
) -> Option<client::render::punchy_player_renderer::FramePose> {
    let poses = engine_frame(dt_seconds, partial_ticks);
    // Stage 4a: compute and store the third-person pose for this
    // frame too (up to the application boundary).
    ENGINE.with(|engine| {
        if let Some(engine) = engine.borrow().as_ref() {
            let tp = engine.third_person_frame(partial_ticks);
            LAST_TP_POSES.with(|last| *last.borrow_mut() = tp);
        }
    });
    let pose = PLAYER_GEO.with(|geo| {
        geo.borrow().as_ref().map(|geo| {
            client::render::punchy_player_renderer::FramePose::build(geo, &poses, main_arm)
        })
    })?;
    LAST_POSES.with(|last| *last.borrow_mut() = Some(pose.clone()));
    Some(pose)
}

/// The last frame's third-person pose matrices by bone name (Stage
/// 4a: stored for the debug surface and the Stage 4b boundary).
pub fn last_third_person_pose() -> HashMap<String, client::animation::data::mat4::Mat4> {
    LAST_TP_POSES.with(|last| last.borrow().clone())
}

/// The pose the frame hook last built (this frame's, when called
/// from the hand/camera hooks of the same frame).
pub fn last_frame_pose() -> Option<client::render::punchy_player_renderer::FramePose> {
    LAST_POSES.with(|last| last.borrow().clone())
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
