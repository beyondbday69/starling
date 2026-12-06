// Punchy's host glue: builds the engine's `PlayerSnapshot` out of the
// game each tick and drives the engine from the native_frame /
// native_tick / native_command hooks. This file is bundle glue (it is
// only compiled by the native-mod build, like the sibling mods'
// runtime files); the engine itself lives in the `punchy` module and
// has no game dependency.
//
// Snapshot mapping (Java read -> here) and the gaps are listed in
// STAGE2_NOTES.md / STAGE3_NOTES.md. Stage 3 adds: the hand-render
// injection (item_activation_geometry HEAD, the point Hold My Items
// uses), the camera-shake and key injections, real item components
// in the snapshot (enchantments, charged projectiles, consumable,
// kinetic weapon — read from the stack's data at the tick, the same
// reads the game's own item-use code makes), the real main arm, and
// the inspect key (Java's default: GLFW_KEY_I, `key.punchy.inspect`).
// Stage 5 adds: the config + tuning load from the per-mod setting
// store (applied to the engine through the crate's config store),
// the Options > Mods settings rows (the fallback entry point), the
// HUD menu overlay (draw + key/mouse drive, the Hold My Items
// overlay pattern), and the rebindable inspect / open-menu keys
// (declared in list.rs, read through `native_mod_key`).
// Stage 6 adds: the bundled sound pack registration (the merged
// sounds.json + the 22 .oggs, enabled like Hold My Items' pack)
// and the per-tick playback drain — the engine's decided sounds
// resolve against the client's resources and play through
// `Game::play_local_sound`, with the started handles kept so a
// reset can stop them (Java's active-sound list).

use crate::game::punchy::client::animation::data::mat4::Mat4 as PunchyMat4;
use crate::game::punchy::client::render::render_pipelines_bridge::is_identity_delta;
use crate::game::punchy::client::state::{
    Arm, Hand, ItemSnapshot, PlayerSnapshot, RideKind,
};
use crate::game::Screen;
use crate::mesher::Vertex;

/// The `/punchy` debug command name (registered for chat completion).
pub const COMMAND_PUNCHY: &str = "punchy";

/// Glue-side edge/counter state the snapshot derivation needs (the
/// tick hook sees levels, the engine's snapshot carries edges).
#[derive(Default)]
struct GlueState {
    attack_held: bool,
    mining: bool,
    using_ticks: i32,
    fall_distance: f32,
    /// Set by the key injection, consumed by the next tick's snapshot.
    inspect_pending: bool,
    /// Set by the key injection for pack-defined triggerables
    /// (Stage 5's definitions write here), consumed by the snapshot.
    triggerable_pending: Option<String>,
    /// Stage 5: the config + tuning were loaded from the setting
    /// store (once; the settings/menu paths reload on save).
    config_loaded: bool,
    /// Stage 5: the menu overlay is open (drawn by the HUD hook,
    /// driven by the key hook, like Hold My Items' overlay).
    menu_open: bool,
    /// Stage 5: the menu overlay's / settings page's current tab
    /// (an index into `PAGE_TABS`) and the overlay's cursor row.
    menu_tab: usize,
    menu_cursor: usize,
    settings_tab: usize,
}

static GLUE: std::sync::Mutex<GlueState> = std::sync::Mutex::new(GlueState {
    attack_held: false,
    mining: false,
    using_ticks: 0,
    fall_distance: 0.0,
    inspect_pending: false,
    triggerable_pending: None,
    config_loaded: false,
    menu_open: false,
    menu_tab: 0,
    menu_cursor: 0,
    settings_tab: 0,
});

/// Stage 7: the one-time API/compat/platform init ran (the tick
/// hook performs it on the first tick, when a snapshot exists for
/// the compat facts).
static PUNCHY_API_READY: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Stage 6: the bundled sound pack (pack.mcmeta + the merged
/// sounds.json + the 22 animation-sound .oggs), written into the
/// packs folder and enabled like Hold My Items' bundled pack, so
/// the client's sound system knows `punchy:animationssounds/*`.
const PUNCHY_PACK: &[u8] = crate::native_data!("punchy", "punchy-pack.zip");
const PUNCHY_PACK_FILENAME: &str = "punchy-pack.zip";
const PUNCHY_PACK_ID: &str = "file/punchy-pack.zip";

/// Stage 6 glue state for playback: the pack is ensured once, the
/// client's defined sound events are cached on first use (the
/// host's `sound_events` builds a fresh list per call), and the
/// handles of the plays this mod started are kept so a reset can
/// stop them (Java's `ACTIVE_ANIMATION_SOUNDS`).
#[derive(Default)]
struct SoundGlue {
    pack_ensured: bool,
    sound_events: Option<std::collections::HashSet<String>>,
    active_sounds: Vec<crate::mod_api::SoundRef>,
}

static SOUND_GLUE: std::sync::Mutex<SoundGlue> = std::sync::Mutex::new(SoundGlue {
    pack_ensured: false,
    sound_events: None,
    active_sounds: Vec::new(),
});

/// Stage 6: Java's `SoundSource` lookup for a category name
/// (case-insensitive, against the source's name, its plural and its
/// enum name); Master when nothing matches.
fn punchy_sound_source(category: Option<&str>) -> crate::mod_api::SoundSource {
    use crate::mod_api::SoundSource;
    let Some(category) = category else {
        return SoundSource::Master;
    };
    let name = category.trim().to_ascii_lowercase();
    for (source, names) in [
        (SoundSource::Master, ["master", "masters"][..].as_ref()),
        (SoundSource::Music, ["music", "musics"].as_ref()),
        (SoundSource::Records, ["record", "records"].as_ref()),
        (SoundSource::Weather, ["weather", "weathers"].as_ref()),
        (SoundSource::Blocks, ["block", "blocks"].as_ref()),
        (SoundSource::Hostile, ["hostile", "hostiles"].as_ref()),
        (SoundSource::Neutral, ["neutral", "neutrals"].as_ref()),
        (SoundSource::Players, ["player", "players"].as_ref()),
        (SoundSource::Ambient, ["ambient", "ambients"].as_ref()),
        (SoundSource::Voice, ["voice", "voices"].as_ref()),
        (SoundSource::Ui, ["ui", "uis"].as_ref()),
    ] {
        if names.iter().any(|n| *n == name) {
            return source;
        }
    }
    SoundSource::Master
}

/// Stage 5: the mod's lang table (the bundled `en_us.json`, staged
/// in the bundle's `data/` like the animation files), parsed once.
/// All menu/settings text resolves through it.
fn punchy_lang() -> &'static crate::game::punchy::client::menu::api::text::MapLang {
    static LANG: std::sync::OnceLock<
        crate::game::punchy::client::menu::api::text::MapLang,
    > = std::sync::OnceLock::new();
    LANG.get_or_init(|| {
        let bytes = crate::native_data!("punchy", "en_us.json");
        match std::str::from_utf8(bytes) {
            Ok(text) => {
                crate::game::punchy::client::menu::api::text::MapLang::from_json(text)
            }
            Err(_) => Default::default(),
        }
    })
}

/// Point-in-rectangle, the sibling overlay's helper shape.
fn punchy_point_in_rect(cx: f32, cy: f32, r: [f32; 4]) -> bool {
    cx >= r[0] && cx <= r[0] + r[2] && cy >= r[1] && cy <= r[1] + r[3]
}

/// Stage 5: the menu overlay's layout — one fixed panel shape the
/// draw and the mouse hit-test share (the sibling overlay's
/// convention): origin, size and the rows' first y for a page of
/// `row_count` rows.
fn punchy_menu_layout(row_count: usize) -> (f32, f32, f32, f32, f32) {
    let ox = 14.0_f32;
    let oy = 14.0_f32;
    let ow = 340.0_f32;
    let rows_y = oy + 55.0;
    let oh = 58.0 + (row_count as f32) * 15.0 + 18.0;
    (ox, oy, ow, oh, rows_y)
}

/// Loads the bundled animation files and builds the shared engine,
/// once. The texts come from the bundle's `data/` folder, staged as
/// `native-data/punchy/` (the same macro the list hook uses).
fn punchy_ensure_engine() {
    if crate::game::punchy::engine_started() {
        return;
    }
    let first = crate::native_data!("punchy", "player.animation.json");
    let third = crate::native_data!("punchy", "player_3_p.animation.json");
    let (Ok(first), Ok(third)) = (std::str::from_utf8(first), std::str::from_utf8(third)) else {
        log::warn!("[Punchy] bundled animation files are not UTF-8");
        return;
    };
    crate::game::punchy::ensure_engine(first, third);
    // Stage 3: the player geometry the arm posing composes against.
    if !crate::game::punchy::player_geo_ready() {
        let geo = crate::native_data!("punchy", "player.geo.json");
        match std::str::from_utf8(geo) {
            Ok(text) => crate::game::punchy::ensure_player_geo(text),
            Err(_) => log::warn!("[Punchy] bundled player.geo.json is not UTF-8"),
        }
    }
}

/// Java's `ItemUseAnimation` name for a resolved animation (the
/// snapshot carries the name, as Java's machines compare it).
fn punchy_use_animation_name(animation: horizon_core::use_animation::UseAnimation) -> &'static str {
    use horizon_core::use_animation::UseAnimation;
    match animation {
        UseAnimation::None => "none",
        UseAnimation::Eat => "eat",
        UseAnimation::Drink => "drink",
        UseAnimation::Block => "block",
        UseAnimation::Bow => "bow",
        UseAnimation::Trident => "trident",
        UseAnimation::Crossbow => "crossbow",
        UseAnimation::Spyglass => "spyglass",
        UseAnimation::TootHorn => "toot_horn",
        UseAnimation::Brush => "brush",
        UseAnimation::Bundle => "bundle",
        UseAnimation::Spear => "spear",
    }
}

/// The snapshot's view of one held stack, with real components
/// (Stage 3): the use animation resolves the way the game's own
/// `item_use_state` resolves it (fixed per-item animations, then
/// the consumable component, then blocks-attacks, then kinetic),
/// enchantments and charged projectiles come off the stack's
/// data, and the use duration is the consumable's seconds or the
/// vanilla fixed durations. `on_cooldown` still has no read at
/// these hooks and stays false (see STAGE3_NOTES.md).
fn punchy_item_snapshot(
    items: &horizon_client::items::Items,
    stack: Option<&horizon_client::items::ItemStack>,
) -> ItemSnapshot {
    let Some(stack) = stack else {
        return ItemSnapshot::default();
    };
    use horizon_core::use_animation::UseAnimation;
    let id = stack.item.to_string();
    let name = id.rsplit(':').next().unwrap_or("");
    let data = stack.data();
    let info = items.get(&stack.item);
    let consumable = horizon_client::item_sync::consumable(stack, items);
    let kinetic = data.is_some_and(|d| d.kinetic_weapon().is_some())
        || name.ends_with("_spear")
        || name == "spear";
    let fixed = match &*stack.item {
        "minecraft:bow" => Some(UseAnimation::Bow),
        "minecraft:crossbow" => Some(UseAnimation::Crossbow),
        "minecraft:trident" => Some(UseAnimation::Trident),
        "minecraft:brush" => Some(UseAnimation::Brush),
        "minecraft:spyglass" => Some(UseAnimation::Spyglass),
        "minecraft:goat_horn" => Some(UseAnimation::TootHorn),
        _ if info.is_some_and(|i| i.bundle) => Some(UseAnimation::Bundle),
        _ => None,
    };
    let blocks_attacks = data.is_some_and(|d| d.other("minecraft:blocks_attacks").is_some())
        || (data.is_none_or(|d| d.other("!minecraft:blocks_attacks").is_none())
            && info.is_some_and(|i| i.blocks_attacks.is_some()));
    let animation = fixed
        .or_else(|| consumable.as_ref().map(|c| c.animation))
        .unwrap_or(if blocks_attacks {
            UseAnimation::Block
        } else if kinetic {
            UseAnimation::Spear
        } else {
            UseAnimation::None
        });
    let use_duration_ticks = match animation {
        UseAnimation::Eat | UseAnimation::Drink => {
            consumable.map_or(0, |c| (c.seconds * 20.0) as i32)
        }
        UseAnimation::Bow | UseAnimation::Trident | UseAnimation::Spear => 72000,
        _ => 0,
    };
    ItemSnapshot {
        id: id.clone(),
        count: stack.count as u32,
        use_animation: punchy_use_animation_name(animation).to_string(),
        use_duration_ticks,
        charged_crossbow: name == "crossbow" && data.is_some_and(|d| !d.charged.is_empty()),
        crossbow_charge_ticks: if name == "crossbow" { 25 } else { 0 },
        has_loyalty: stack.enchantment_level("minecraft:loyalty") > 0,
        has_riptide: stack.enchantment_level("minecraft:riptide") > 0,
        on_cooldown: false,
        kinetic_weapon: kinetic,
    }
}

/// Punchy's column-major Mat4 → glam (both are column-major; the
/// array is the columns verbatim).
fn punchy_to_glam(m: PunchyMat4) -> glam::Mat4 {
    glam::Mat4::from_cols_array(&m.m)
}

/// The player's main arm, from the vanilla main-hand setting.
fn punchy_main_arm(game: &crate::game::Game<'_>) -> Arm {
    if game.settings.main_hand_left {
        Arm::Left
    } else {
        Arm::Right
    }
}

impl<'a> crate::game::Game<'a> {
    /// native_tick: build the snapshot and tick the engine.
    pub(crate) fn punchy_tick(&mut self) {
        self.punchy_load_config();
        punchy_ensure_engine();
        let snapshot = self.punchy_snapshot();
        crate::game::punchy::engine_tick(&snapshot);
        // Stage 7: feed the API engine bridge from the engine, apply
        // the actions API callers recorded through it, refresh the
        // API facts, and (once) run the API/compat/platform init.
        crate::game::punchy::api_bridge_sync(&snapshot);
        self.punchy_api_actions();
        self.punchy_api_facts(&snapshot);
        if !PUNCHY_API_READY.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.punchy_api_init(&snapshot);
        }
        self.punchy_play_sounds();
    }

    /// Stage 6: register the bundled sound pack once (the same
    /// bundled-pack pattern Hold My Items uses): write the zip into
    /// the packs folder when it changed, enable it in the settings
    /// and reload the packs when it was not already live.
    fn punchy_ensure_sound_pack(&mut self) {
        let dir = crate::game::packs::packs_dir();
        let path = dir.join(PUNCHY_PACK_FILENAME);
        let needs_write = std::fs::metadata(&path)
            .map(|m| m.len() != PUNCHY_PACK.len() as u64)
            .unwrap_or(true);
        if needs_write && std::fs::write(&path, PUNCHY_PACK).is_err() {
            return;
        }
        let mut added = false;
        if !self
            .settings
            .resource_packs
            .iter()
            .any(|p| p == PUNCHY_PACK_ID)
        {
            self.settings.resource_packs.push(PUNCHY_PACK_ID.to_string());
            self.settings.save(&Self::options_path());
            added = true;
        }
        if needs_write || added {
            let live = horizon_client::packs::discover(&self.options.resources, &dir)
                .iter()
                .any(|p| p.id == PUNCHY_PACK_ID);
            if !live {
                self.reload_packs();
            }
        }
    }

    /// Stage 6/7: resolve and play one pending sound through the
    /// host's local-sound path (Java's `McClipSounds.play`): file
    /// sounds play the `punchy:animationssounds/<name>` events the
    /// bundled pack registers at the 0.25 base volume; event sounds
    /// play at base 1. Java checks the .ogg resource for a file
    /// sound; the bundled pack registers one event per shipped .ogg
    /// (the Stage 6 verification ties sounds.json to the .ogg set),
    /// so the event-defined check is the same fact here.
    fn punchy_play_pending(
        &mut self,
        pending: &crate::game::punchy::client::animation::punchy_animation_manager::PendingPlay,
        events: &[String],
    ) -> Option<crate::mod_api::SoundRef> {
        use crate::game::punchy::client::api::mc_clip_sounds;
        let resolved = mc_clip_sounds::resolve(
            &pending.play,
            pending.scale,
            |id| events.iter().any(|event| event.as_str() == id),
            |_| false,
        )?;
        let eye = self.eye_position().unwrap_or_default();
        let play = if resolved.positional {
            crate::mod_api::SoundPlay::at(
                &resolved.event_id,
                punchy_sound_source(resolved.category.as_deref()),
                eye,
            )
        } else {
            crate::mod_api::SoundPlay::ui(&resolved.event_id)
        }
        .with_volume(resolved.volume)
        .with_pitch(resolved.pitch);
        self.play_local_sound(&play, 0)
    }

    /// Stage 7: apply the actions API callers recorded through the
    /// engine bridge. Sounds play through the Stage 6 path; the
    /// clip/input actions target the engine's intent arbitration,
    /// which has no external-request entry point, so they are logged
    /// and dropped (see STAGE7_NOTES.md).
    fn punchy_api_actions(&mut self) {
        use crate::game::punchy::client::api::mc_engine_bridge::BridgeAction;
        let actions = crate::game::punchy::api_bridge_drain();
        if actions.is_empty() {
            return;
        }
        let events: Vec<String> = self
            .sound_events()
            .iter()
            .map(|id| id.to_string())
            .collect();
        for action in actions {
            match action {
                BridgeAction::PlaySound { play } => {
                    let pending = crate::game::punchy::client::animation::punchy_animation_manager::PendingPlay {
                        play,
                        scale: 1.0,
                    };
                    let _ = self.punchy_play_pending(&pending, &events);
                }
                other => {
                    log::debug!("[punchy] api bridge action not applied: {other:?}");
                }
            }
        }
    }

    /// Stage 7: per-tick API facts — the Moments game facts over
    /// this tick's snapshot, and the condition facts the gates
    /// evaluate (the snapshot's live fields; the rest ride at their
    /// neutral defaults).
    fn punchy_api_facts(&mut self, snapshot: &PlayerSnapshot) {
        use crate::game::punchy::client::api::{conditions, moments};
        use crate::game::punchy::client::state::{Arm, Hand};
        moments::set_game_facts(Some(std::rc::Rc::new(
            crate::game::punchy::client::api::mc_game_facts::McGameFacts::new(
                Some(snapshot.clone()),
                1,
                1,
            ),
        )));
        moments::set_condition_facts_hook(Some(std::rc::Rc::new(|| {
            conditions::facts()
        })));
        let mut facts = conditions::Facts::default();
        facts.using_hand = if snapshot.using_item {
            if snapshot.used_hand == Hand::Main {
                1
            } else {
                2
            }
        } else {
            0
        };
        facts.wet = snapshot.in_water;
        facts.left_handed = snapshot.main_arm == Arm::Left;
        facts.screen_open = snapshot.screen_open;
        facts.first_person = snapshot.first_person;
        conditions::set_facts(facts);
    }

    /// Stage 7: the one-time API/compat/platform wiring — the
    /// client lifecycle init, the platform services over the host's
    /// data dir and loaded-mod list, the compat registrar
    /// dispatching to the ported compat entries, and the
    /// condition-facts provider the API gates read.
    fn punchy_api_init(&mut self, snapshot: &PlayerSnapshot) {
        use crate::game::punchy::client::api::{conditions, gates, known_mods};
        use crate::game::punchy::platform::platform::fabric_client_platform::FabricClientPlatform;
        use crate::game::punchy::platform::platform::fabric_platform_helper::FabricPlatformHelper;
        use crate::game::punchy::platform::platform::service_registry;
        use crate::game::punchy::ID;
        crate::game::punchy::client::punchy_client::init();
        let loaded = crate::mod_api::__private::loaded_mods();
        let ids: Vec<String> = loaded.ids().map(str::to_string).collect();
        let names: std::collections::HashMap<String, String> = loaded
            .iter()
            .map(|info| (info.id().to_string(), info.name().to_string()))
            .collect();
        crate::game::punchy::compat::installed_mods::set_present(ids.iter().cloned());
        known_mods::set_loaded_mods(ids.iter().cloned().collect());
        let mut platform = FabricPlatformHelper::new(self.native_data_dir(ID));
        platform.loaded_mods = ids.iter().cloned().collect();
        platform.display_names = names;
        service_registry::install(platform, FabricClientPlatform::new());
        let registrar_snapshot = snapshot.clone();
        known_mods::set_registrar(Some(std::rc::Rc::new(move |id: &str| {
            use crate::game::punchy::client::api::mc_game_facts::McGameFacts;
            use crate::game::punchy::compat;
            match id {
                "punchy/camera" => compat::camera_hands::register(),
                "punchy/invisibility" => compat::invisible_arms::register(),
                "punchy/brush" => compat::brush_hands::register(std::rc::Rc::new(
                    McGameFacts::new(Some(registrar_snapshot.clone()), 1, 1),
                )),
                "punchy/create_backtank" => compat::create_backtank_arm::register(
                    std::rc::Rc::new(McGameFacts::new(
                        Some(registrar_snapshot.clone()),
                        1,
                        1,
                    )),
                ),
                "punchy/create_extendo_grip" => compat::create_extendo_grip::register(),
                _ => {}
            }
        })));
        known_mods::register();
        gates::set_facts_provider(Some(std::rc::Rc::new(|| conditions::facts())));
    }

    /// Stage 6: play what the engine's last tick decided. The scan's
    /// plays resolve against the client's resources (Java's
    /// `McClipSounds.play`): file sounds play the
    /// `punchy:animationssounds/<name>` events the bundled pack
    /// registers, at the 0.25 base volume; event sounds play at
    /// base 1. Plays Java tracks are kept by handle so the scan's
    /// stop request (a new playback, a cut-short clip) stops them;
    /// a natural finish only forgets the handles.
    fn punchy_play_sounds(&mut self) {
        let (tracked, untracked, (stop, forget)) =
            crate::game::punchy::engine_take_sound_plays();
        let mut glue = match SOUND_GLUE.lock() {
            Ok(glue) => glue,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !glue.pack_ensured {
            glue.pack_ensured = true;
            drop(glue);
            self.punchy_ensure_sound_pack();
            glue = match SOUND_GLUE.lock() {
                Ok(glue) => glue,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
        if stop {
            for sound in glue.active_sounds.drain(..) {
                self.sound_stop(sound);
            }
        } else if forget {
            glue.active_sounds.clear();
        }
        if tracked.is_empty() && untracked.is_empty() {
            return;
        }
        if glue.sound_events.is_none() {
            glue.sound_events = Some(
                self.sound_events()
                    .iter()
                    .map(|id| id.to_string())
                    .collect(),
            );
        }
        let events = glue.sound_events.clone().unwrap_or_default();
        let events: Vec<String> = events.iter().cloned().collect();
        for pending in &tracked {
            if let Some(started) = self.punchy_play_pending(pending, &events) {
                glue.active_sounds.push(started);
            }
        }
        for pending in &untracked {
            let _ = self.punchy_play_pending(pending, &events);
        }
    }

    /// native_frame: advance the engine's handlers and build the
    /// frame's posed arms + camera (Stage 3), stored for the frame's
    /// hand-render and camera-shake hooks.
    pub(crate) fn punchy_frame(&mut self, elapsed: std::time::Duration) {
        punchy_ensure_engine();
        let partial = self.clock.fraction() as f32;
        let main_arm = punchy_main_arm(self);
        let _ = crate::game::punchy::engine_frame_pose(
            elapsed.as_secs_f32(),
            partial,
            main_arm,
        );
    }

    /// item_activation_geometry HEAD (Stage 3): post-transform the
    /// vanilla hand pass's vertices by the frame's pose deltas.
    /// `out` holds the hand pass in camera-relative world space
    /// (hand_geometry converts view → world with the sway matrix);
    /// each vertex is taken back to view space, classified to a
    /// side (by view x against the ±0.64 arm anchors) and to arm
    /// vs item (the arm box around the anchor), transformed by
    /// that side's arm/grip view delta, and put back. An identity
    /// pose (no clip playing) leaves the buffer untouched, so the
    /// vanilla pass renders byte-identical — Punchy's safety
    /// property. The classification is a heuristic over the
    /// buffer (the pass carries no per-vertex part ids); see
    /// STAGE3_NOTES.md.
    pub(crate) fn punchy_render_hands(&self, partial: f32, out: &mut Vec<Vertex>) {
        if out.is_empty()
            || self.spectator()
            || self.ui.hide_gui
            || self.sleeping.is_some()
            || !self.camera_type.is_first_person()
            || self.scoping()
            || self.screen != Screen::Playing
            || self
                .player
                .as_ref()
                .is_none_or(|p| p.health.dead_or_dying())
        {
            return;
        }
        let Some(pose) = crate::game::punchy::last_frame_pose() else {
            return;
        };
        if !pose.any_posed() {
            return;
        }
        // The posed arm for the view's right side is the main hand's
        // when the main arm is right, the off hand's otherwise.
        let (right, left) = if punchy_main_arm(self) == Arm::Right {
            (&pose.main, &pose.off)
        } else {
            (&pose.off, &pose.main)
        };
        let deltas = [
            (punchy_to_glam(right.arm_delta_view), !is_identity_delta(right.arm_delta_view)),
            (punchy_to_glam(right.grip_delta_view), !is_identity_delta(right.grip_delta_view)),
            (punchy_to_glam(left.arm_delta_view), !is_identity_delta(left.arm_delta_view)),
            (punchy_to_glam(left.grip_delta_view), !is_identity_delta(left.grip_delta_view)),
        ];
        if deltas.iter().all(|(_, active)| !active) {
            return;
        }
        let to_world = self.sway.to_world(partial, &self.view);
        let to_view = to_world.inverse();
        for vertex in out.iter_mut() {
            let view_pos = to_view.transform_point3(glam::Vec3::from_array(vertex.pos));
            let (anchor, arm_delta, grip_delta) = if view_pos.x >= 0.0 {
                (0.64, deltas[0], deltas[1])
            } else {
                (-0.64, deltas[2], deltas[3])
            };
            // The vanilla arm hangs in a box around its anchor; the
            // held item reaches up and forward from the grip.
            let is_arm = (view_pos.x - anchor).abs() < 0.17
                && view_pos.y < -0.25
                && view_pos.z > -0.5;
            let (delta, active) = if is_arm { arm_delta } else { grip_delta };
            if !active {
                continue;
            }
            vertex.pos = to_world
                .transform_point3(delta.transform_point3(view_pos))
                .to_array();
            let normal = glam::Vec3::new(
                vertex.normal[0] as f32,
                vertex.normal[1] as f32,
                vertex.normal[2] as f32,
            ) / 127.0;
            if normal.length_squared() > 0.001 {
                let rotated = to_world
                    .transform_vector3(delta.transform_vector3(to_view.transform_vector3(normal)))
                    .normalize();
                vertex.normal = [
                    (rotated.x * 127.0).round().clamp(-127.0, 127.0) as i8,
                    (rotated.y * 127.0).round().clamp(-127.0, 127.0) as i8,
                    (rotated.z * 127.0).round().clamp(-127.0, 127.0) as i8,
                    vertex.normal[3],
                ];
            }
        }
    }

    /// native_camera_shake (Stage 3): add the camera bone's shake
    /// and offset for this frame (the pose the frame hook built).
    pub(crate) fn punchy_shake(
        &self,
        _partial: f32,
        shake: &mut crate::game::native_hooks::NativeShake,
    ) {
        if !self.native_playing() {
            return;
        }
        let Some(pose) = crate::game::punchy::last_frame_pose() else {
            return;
        };
        if !pose.camera.active {
            return;
        }
        let (pitch, yaw, roll) = pose.camera.shake_degrees();
        shake.pitch += pitch;
        shake.yaw += yaw;
        shake.roll += roll;
        shake.offset[0] += pose.camera.offset.x;
        shake.offset[1] += pose.camera.offset.y;
        shake.offset[2] += pose.camera.offset.z;
    }

    /// native_key: the inspect key, the menu key and — while the
    /// menu overlay is open — the overlay's keys and mouse clicks
    /// (mouse buttons reach this hook by name through the host's
    /// mouse forwarding, the path Hold My Items' overlay uses).
    ///
    /// Stage 5: the inspect and menu keys are real per-mod
    /// keybinds. They are declared in the mod's `NativeMod` entry
    /// (see list.rs), the player rebinds them in Options > Mods,
    /// and this hook reads the chosen key through `native_mod_key`
    /// — Java's defaults are GLFW_KEY_I (`key.punchy.inspect`) and
    /// GLFW_KEY_F8 (`key.punchy.open_config`). Pack-defined
    /// triggerables still resolve through the snapshot's pending
    /// slot: the host's keybind table is declared statically, so a
    /// pack's triggerable cannot register a new binding at
    /// runtime (see STAGE5_NOTES.md).
    pub(crate) fn punchy_key(&mut self, key: &str, pressed: bool) {
        use crate::game::punchy::ID;
        let lower = key.to_ascii_lowercase();
        let short = lower
            .strip_prefix("key.keyboard.")
            .unwrap_or(&lower)
            .to_string();
        let bound = |name: &str, default: &str| {
            let full = self.native_mod_key(ID, name, default);
            let full = full.to_ascii_lowercase();
            full.strip_prefix("key.keyboard.")
                .unwrap_or(&full)
                .to_string()
        };
        // The menu overlay consumes keys while it is open.
        if self.punchy_menu_open() {
            if pressed {
                self.punchy_menu_key(&short);
            }
            return;
        }
        if !pressed || !self.native_playing() {
            return;
        }
        if short == bound("open_menu", "key.keyboard.f8") {
            self.punchy_menu_set_open(true);
            return;
        }
        if short == bound("inspect", "key.keyboard.i")
            && let Ok(mut glue) = GLUE.lock()
        {
            glue.inspect_pending = true;
        }
    }

    /// Stage 5: load the config + tuning from the per-mod setting
    /// store, once. The config is the player's saved
    /// `punchy_config.json` (Java's defaults when absent); the
    /// tuning is the saved `punchy_tuning.json`, else the bundle's
    /// shipped template (Java's bundled defaults). The pair is
    /// applied to the engine through the crate's config store.
    pub(crate) fn punchy_load_config(&mut self) {
        use crate::game::punchy::config::punchy_config::{
            FILE_NAME as CONFIG_FILE, PunchyConfig,
        };
        use crate::game::punchy::config::punchy_tuning_config::{
            FILE_NAME as TUNING_FILE, TuningData,
        };
        use crate::game::punchy::ID;
        let already = GLUE.lock().map(|g| g.config_loaded).unwrap_or(false);
        if already {
            return;
        }
        let config = match self.native_setting(ID, CONFIG_FILE) {
            Some(text) => PunchyConfig::from_json(&text),
            None => PunchyConfig::default(),
        };
        let tuning = match self.native_setting(ID, TUNING_FILE) {
            Some(text) => TuningData::from_json(&text),
            None => {
                let template = crate::native_data!("punchy", "tuning_template.json");
                match std::str::from_utf8(template) {
                    Ok(text) => TuningData::from_json(text),
                    Err(_) => TuningData::default(),
                }
            }
        };
        crate::game::punchy::set_config(config, tuning);
        if let Ok(mut glue) = GLUE.lock() {
            glue.config_loaded = true;
        }
    }

    /// Stage 5: persist a config the settings page or the menu
    /// changed, and re-apply it to the engine.
    fn punchy_save_config(
        &mut self,
        config: crate::game::punchy::config::punchy_config::PunchyConfig,
    ) {
        use crate::game::punchy::config::punchy_config::FILE_NAME as CONFIG_FILE;
        use crate::game::punchy::ID;
        self.native_set_setting(ID, CONFIG_FILE, &config.to_json());
        crate::game::punchy::set_config_only(config);
    }

    /// native_settings: the Options > Mods > Punchy buttons — the
    /// fallback entry point (Java's LegacyConfigScreen role): an
    /// Open-Menu row, the five tab rows and the current tab's
    /// setting rows, all labelled from the mod's lang file.
    pub(crate) fn punchy_settings(&mut self) -> Vec<String> {
        use crate::game::punchy::client::config::legacy_config_screen::{
            PAGE_TABS, settings_labels,
        };
        self.punchy_load_config();
        let tab_index = GLUE.lock().map(|g| g.settings_tab).unwrap_or(0);
        let tab = PAGE_TABS[tab_index.min(PAGE_TABS.len() - 1)];
        settings_labels(
            punchy_lang(),
            &crate::game::punchy::current_config(),
            tab,
        )
    }

    /// native_settings_click: a click on the settings page.
    pub(crate) fn punchy_settings_click(&mut self, button: usize) {
        use crate::game::punchy::client::config::legacy_config_screen::{
            PAGE_TABS, SettingsEffect, settings_click,
        };
        self.punchy_load_config();
        let tab_index = GLUE.lock().map(|g| g.settings_tab).unwrap_or(0);
        let tab = PAGE_TABS[tab_index.min(PAGE_TABS.len() - 1)];
        match settings_click(&crate::game::punchy::current_config(), tab, button) {
            SettingsEffect::OpenMenu => self.punchy_menu_set_open(true),
            SettingsEffect::SwitchTab(tab) => {
                if let Some(index) = PAGE_TABS.iter().position(|t| *t == tab)
                    && let Ok(mut glue) = GLUE.lock()
                {
                    glue.settings_tab = index;
                }
            }
            SettingsEffect::Save(config) => self.punchy_save_config(config),
            SettingsEffect::None => {}
        }
    }

    /// Whether the menu overlay is open.
    pub(crate) fn punchy_menu_open(&self) -> bool {
        GLUE.lock().map(|g| g.menu_open).unwrap_or(false)
    }

    /// Open/close the menu overlay, releasing or capturing the
    /// pointer like Hold My Items' overlay does.
    fn punchy_menu_set_open(&mut self, open: bool) {
        if let Ok(mut glue) = GLUE.lock() {
            glue.menu_open = open;
            if open {
                glue.menu_cursor = 0;
            }
        }
        if self.screen == Screen::Playing {
            if open {
                self.capture(false);
            } else if self.focused && !self.pause {
                self.capture(true);
            }
        }
    }

    /// The menu overlay's current tab + rows (the settings table's
    /// rows for the tab, pinned row leading on General).
    fn punchy_menu_rows(
        &self,
    ) -> (
        crate::game::punchy::client::menu::punchy::setting::Tab,
        Vec<crate::game::punchy::client::menu::punchy::setting::Setting>,
    ) {
        use crate::game::punchy::client::config::legacy_config_screen::{
            PAGE_TABS, fallback_rows,
        };
        let tab_index = GLUE.lock().map(|g| g.menu_tab).unwrap_or(0);
        let tab = PAGE_TABS[tab_index.min(PAGE_TABS.len() - 1)];
        (tab, fallback_rows(tab))
    }

    /// One key press while the menu overlay is open: escape closes,
    /// tab cycles pages, arrows move/adjust, enter activates, and a
    /// left mouse press hit-tests the drawn panel (mouse buttons
    /// arrive here by name through the host's forwarding).
    fn punchy_menu_key(&mut self, short: &str) {
        use crate::game::punchy::client::config::legacy_config_screen::{
            PAGE_TABS, overlay_activate,
        };
        if short == "key.mouse.left" {
            self.punchy_menu_mouse();
            return;
        }
        let (_, rows) = self.punchy_menu_rows();
        let row_count = rows.len().max(1);
        let mut save: Option<crate::game::punchy::config::punchy_config::PunchyConfig> = None;
        let mut close = false;
        if let Ok(mut glue) = GLUE.lock() {
            match short {
                "escape" => close = true,
                "tab" => {
                    glue.menu_tab = (glue.menu_tab + 1) % PAGE_TABS.len();
                    glue.menu_cursor = 0;
                }
                "up" | "w" => {
                    glue.menu_cursor = (glue.menu_cursor + row_count - 1) % row_count;
                }
                "down" | "s" => {
                    glue.menu_cursor = (glue.menu_cursor + 1) % row_count;
                }
                "left" | "a" | "right" | "d" | "enter" | "keypad.enter" | "space" => {
                    let dir = if matches!(short, "left" | "a") { -1 } else { 1 };
                    if let Some(setting) = rows.get(glue.menu_cursor) {
                        let mut config = crate::game::punchy::current_config();
                        if overlay_activate(&mut config, setting, dir) {
                            save = Some(config);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(config) = save {
            self.punchy_save_config(config);
        }
        if close {
            self.punchy_menu_set_open(false);
        }
    }

    /// A left click while the menu overlay is open: hit-test the
    /// close box, the tab strip and the rows against the same
    /// layout `punchy_menu_draw` paints.
    fn punchy_menu_mouse(&mut self) {
        use crate::game::punchy::client::config::legacy_config_screen::{
            PAGE_TABS, overlay_activate,
        };
        let (ox, oy, ow, _oh, rows_y) = punchy_menu_layout(self.punchy_menu_rows().1.len());
        let [cx, cy] = self.cursor();
        if !punchy_point_in_rect(cx, cy, [ox, oy, ow, _oh]) {
            return;
        }
        let close_rect = [ox + ow - 22.0, oy + 3.0, 16.0, 13.0];
        if punchy_point_in_rect(cx, cy, close_rect) {
            self.punchy_menu_set_open(false);
            return;
        }
        let tab_y = oy + 33.0;
        for index in 0..PAGE_TABS.len() {
            let tr = [ox + 6.0 + (index as f32) * 66.0, tab_y, 63.0, 14.0];
            if punchy_point_in_rect(cx, cy, tr) {
                if let Ok(mut glue) = GLUE.lock() {
                    glue.menu_tab = index;
                    glue.menu_cursor = 0;
                }
                return;
            }
        }
        let (_, rows) = self.punchy_menu_rows();
        for (index, setting) in rows.iter().enumerate() {
            let rr = [ox + 6.0, rows_y + (index as f32) * 15.0, ow - 12.0, 14.0];
            if punchy_point_in_rect(cx, cy, rr) {
                // The row's left third steps a slider down (the
                // sibling overlay's convention); anything else
                // steps up / toggles.
                let dir = if cx < ox + ow / 3.0 { -1 } else { 1 };
                if let Ok(mut glue) = GLUE.lock() {
                    glue.menu_cursor = index;
                }
                let mut config = crate::game::punchy::current_config();
                if overlay_activate(&mut config, setting, dir) {
                    self.punchy_save_config(config);
                }
                return;
            }
        }
    }

    /// native_hud: draw the menu overlay while it is open — the
    /// panel, tab strip and rows of the current page, painted with
    /// the host's HUD batch helpers (the facilities Hold My Items'
    /// overlay uses). Text resolves through the mod's lang file;
    /// the host's HUD text draws with its default font (the menu's
    /// bitmap font providers have no per-draw selection at this
    /// hook — see STAGE5_NOTES.md).
    pub(crate) fn punchy_menu_draw(&mut self, batch: &mut horizon_client::hud::HudBatch) {
        use crate::game::punchy::client::config::legacy_config_screen::{
            PAGE_TABS, row_label, tab_label,
        };
        if !self.punchy_menu_open() {
            return;
        }
        self.punchy_load_config();
        let lang = punchy_lang();
        let config = crate::game::punchy::current_config();
        let (tab, rows) = self.punchy_menu_rows();
        let cursor = GLUE.lock().map(|g| g.menu_cursor).unwrap_or(0);
        let (ox, oy, ow, oh, rows_y) = punchy_menu_layout(rows.len());
        let [cx, cy] = self.cursor();

        let bg = 0xBB101014;
        let header_bg = 0xCC181820;
        let border = 0xFF8892A4;
        let accent = 0xFFF2B01E;
        let text_col = 0xFFFFFFFF;
        let muted = 0xFFB8C0CE;

        self.native_fill(batch, [ox, oy, ow, oh], bg);
        self.native_fill(batch, [ox, oy, ow, 18.0], header_bg);
        self.native_fill(batch, [ox, oy, ow, 1.0], border);
        self.native_fill(batch, [ox, oy + oh - 1.0, ow, 1.0], border);
        self.native_fill(batch, [ox, oy, 1.0, oh], border);
        self.native_fill(batch, [ox + ow - 1.0, oy, 1.0, oh], border);

        let title = crate::game::punchy::client::menu::api::text::Text::t(
            "punchy.menu.row.help.about",
            "Punchy",
        );
        self.native_text(
            batch,
            &lang.resolve(&title),
            [ox + 8.0, oy + 5.0],
            accent,
            true,
        );
        let close_rect = [ox + ow - 22.0, oy + 3.0, 16.0, 13.0];
        let close_hover = punchy_point_in_rect(cx, cy, close_rect);
        self.native_fill(
            batch,
            close_rect,
            if close_hover { 0xFFAA2E28 } else { 0xFF4A2024 },
        );
        self.native_text(
            batch,
            "X",
            [close_rect[0] + 5.0, close_rect[1] + 3.0],
            text_col,
            true,
        );

        // The tab strip.
        let tab_y = oy + 33.0;
        for (index, t) in PAGE_TABS.iter().enumerate() {
            let tr = [ox + 6.0 + (index as f32) * 66.0, tab_y, 63.0, 14.0];
            let active = *t == tab;
            let hover = punchy_point_in_rect(cx, cy, tr);
            self.native_fill(
                batch,
                tr,
                if active {
                    0xFF3A3F4A
                } else if hover {
                    0xFF2A2E36
                } else {
                    0xFF1C1F26
                },
            );
            self.native_text(
                batch,
                &tab_label(lang, *t),
                [tr[0] + 4.0, tr[1] + 3.0],
                if active { accent } else { muted },
                true,
            );
        }

        // The rows: the cursor row is highlighted; a row's value is
        // part of its label (the settings-row format).
        for (index, setting) in rows.iter().enumerate() {
            let ry = rows_y + (index as f32) * 15.0;
            let rr = [ox + 6.0, ry, ow - 12.0, 14.0];
            if index == cursor || punchy_point_in_rect(cx, cy, rr) {
                self.native_fill(batch, rr, 0x33FFFFFF);
            }
            self.native_text(
                batch,
                &row_label(lang, &config, setting),
                [ox + 10.0, ry + 3.0],
                text_col,
                true,
            );
        }
    }

    /// native_command: `/punchy` dumps the engine's current clip/state
    /// to chat (the mod's debug surface).
    pub(crate) fn punchy_command(&mut self, command: &str, ran: &mut bool) {
        let command = command.trim();
        if command != COMMAND_PUNCHY && !command.starts_with("punchy ") {
            return;
        }
        *ran = true;
        punchy_ensure_engine();
        if command != COMMAND_PUNCHY {
            // Stage 7: Java's full `/punchy` tree (debugposition /
            // pos / rot / scale) through the ported dispatch;
            // feedback renders through the mod's lang table, and a
            // config change persists like a menu save. Unhandled
            // input falls through to the debug dump below.
            let args = command.strip_prefix("punchy ").unwrap_or("");
            use crate::game::punchy::client::command::punchy_commands::{
                FeedbackArg, Outcome,
            };
            use crate::game::punchy::client::menu::api::text::Text;
            if let Outcome::Handled {
                feedback,
                config_changed,
            } = crate::game::punchy::client::command::punchy_commands::dispatch(args)
            {
                let lang = punchy_lang();
                let mut text = lang.resolve(&Text::t(feedback.key, feedback.key));
                for arg in &feedback.args {
                    let rendered = match arg {
                        FeedbackArg::Float(value) => format!("{value}"),
                        FeedbackArg::Key(key) => lang.resolve(&Text::t(key, key)),
                    };
                    text = text.replacen("{}", &rendered, 1);
                }
                self.native_chat(&format!("[Punchy] {text}"));
                if config_changed {
                    self.punchy_save_config(crate::game::punchy::current_config());
                }
                return;
            }
        }
        match crate::game::punchy::engine_debug_state() {
            Some(state) => self.native_chat(&format!("[Punchy] {state}")),
            None => self.native_chat("[Punchy] engine not started"),
        }
    }

    /// The tick's snapshot, from the reads the sibling mods already
    /// make at these hooks.
    fn punchy_snapshot(&self) -> PlayerSnapshot {
        let mut snap = PlayerSnapshot::default();
        let Some(p) = self.player.as_ref() else {
            return snap;
        };
        snap.in_world = true;
        snap.age_ticks = self.ticks as f32;
        snap.main_arm = punchy_main_arm(self);
        let items = self.res.items();
        snap.main_hand = punchy_item_snapshot(
            items,
            self.inventory.get(self.selected).and_then(|s| s.as_ref()),
        );
        snap.off_hand = punchy_item_snapshot(items, self.offhand.as_ref());

        let attack_held = self.left || self.pad.holds_action("key.attack");
        let use_held = self.right || self.pad.holds_action("key.use");
        snap.attack_held = attack_held;
        snap.use_held = use_held;
        snap.using_item = self.using.is_some();
        snap.used_hand = match self.used_hand() {
            Some(horizon_client::first_person::Hand::Off) => Hand::Off,
            _ => Hand::Main,
        };
        snap.mining = self.mining.is_some();

        let vx = p.velocity.x as f32;
        let vy = p.velocity.y as f32;
        let vz = p.velocity.z as f32;
        // World velocity into yaw-relative forward/strafe (yaw is the
        // game's own look yaw, as the gyro mod consumes it).
        let (sin, cos) = (self.yaw.sin(), self.yaw.cos());
        snap.forward_speed = -sin * vx - cos * vz;
        snap.strafe_speed = cos * vx - sin * vz;
        snap.vertical_speed = vy;
        snap.moving = (vx * vx + vz * vz).sqrt() > 0.01;
        snap.on_ground = p.ground.on_ground;
        snap.sneaking = p.shift_key_down || p.local_crouching;
        snap.swimming = p.swimming;
        snap.in_water = p.fluids.was_touching_water;
        snap.submerged = p.fluids.was_touching_water && p.swimming;
        snap.climbing = p.last_climbable.is_some();
        snap.crawling = p.pose == crate::pose::Pose::Swimming && !p.fluids.was_touching_water;
        snap.gliding = p.fall_flying;
        snap.riptide = p.auto_spin_attack_ticks > 0;
        snap.screen_open = self.pause;
        snap.first_person = self.camera_type.is_first_person();
        // Riding (Stage 4a): the host tracks the ridden vehicle's
        // entity id, and its vehicle lists expose the same surface
        // the Java machines read from the vehicle entity — the boat's
        // paddle state / rowing time / input keys, and any mount's
        // kind and speed. Everything the boat and riding machines
        // read is live from here; see STAGE4_NOTES.md.
        snap.riding = RideKind::None;
        if let Some(vehicle_id) = self.riding {
            if let Some(boat) = self.boats.iter().find(|b| b.id == vehicle_id) {
                snap.riding = RideKind::Boat;
                snap.boat_paddle_left = boat.paddle_state(0);
                snap.boat_paddle_right = boat.paddle_state(1);
                snap.boat_rowing_time = [boat.rowing_time(0, 1.0), boat.rowing_time(1, 1.0)];
                snap.boat_input = boat.input;
                snap.mount_speed =
                    (boat.velocity.x * boat.velocity.x + boat.velocity.z * boat.velocity.z)
                        .sqrt() as f32;
            } else if let Some(cart) = self.carts.iter().find(|c| c.id == vehicle_id) {
                snap.riding = RideKind::Minecart;
                snap.mount_speed =
                    (cart.velocity.x * cart.velocity.x + cart.velocity.z * cart.velocity.z)
                        .sqrt() as f32;
            } else if let Some(mob) = self.mobs.iter().find(|m| m.id == vehicle_id) {
                snap.riding = match mob.kind.id.as_str() {
                    "minecraft:horse"
                    | "minecraft:donkey"
                    | "minecraft:mule"
                    | "minecraft:skeleton_horse"
                    | "minecraft:zombie_horse"
                    | "minecraft:camel" => RideKind::Horse,
                    _ => RideKind::Other,
                };
                snap.mount_speed =
                    (mob.velocity.x * mob.velocity.x + mob.velocity.z * mob.velocity.z).sqrt()
                        as f32;
            }
        }

        if let Ok(mut glue) = GLUE.lock() {
            // Attack press edge -> the tick's swing/attack events.
            if attack_held && !glue.attack_held {
                snap.attack_event = true;
                snap.swing_event = Some(Hand::Main);
                snap.swing_critical = snap.is_falling();
            }
            glue.attack_held = attack_held;
            // Mining edges.
            snap.mine_started = self.mining.is_some() && !glue.mining;
            snap.mine_stopped = !self.mining.is_some() && glue.mining;
            glue.mining = self.mining.is_some();
            // Use duration counter.
            if snap.using_item {
                glue.using_ticks = glue.using_ticks.saturating_add(1);
            } else {
                glue.using_ticks = 0;
            }
            snap.use_ticks = glue.using_ticks;
            // Fall distance accumulation (the player record the mods
            // read has no fall-distance field at these hooks).
            if !snap.on_ground && vy < 0.0 {
                glue.fall_distance += -vy;
            } else if snap.on_ground {
                glue.fall_distance = 0.0;
            }
            snap.fall_distance = glue.fall_distance;
            // Key-injection edges (Stage 3): consumed once.
            snap.inspect_event = std::mem::take(&mut glue.inspect_pending);
            snap.triggerable_event = glue.triggerable_pending.take();
        }
        snap
    }
}

/// Loads `player.animation.json` and `player_3_p.animation.json` (the bundle's
/// `data/` folder, staged as `native-data/punchy/`) through the ported loaders,
/// once per process, and logs the clip/bone/keyframe counts of each file.
/// Lives in the glue module because a helper file must contain exactly one
/// private function (the list helper calls this).
pub fn punchy_load_builtin_once() {
    use crate::game::punchy::BuiltinAnimations;
    static LOADED: std::sync::OnceLock<Option<BuiltinAnimations>> = std::sync::OnceLock::new();
    LOADED.get_or_init(|| {
        let first = crate::native_data!("punchy", "player.animation.json");
        let third = crate::native_data!("punchy", "player_3_p.animation.json");
        let Ok(first) = std::str::from_utf8(first) else {
            log::warn!("[Punchy] bundled player.animation.json is not UTF-8");
            return None;
        };
        let Ok(third) = std::str::from_utf8(third) else {
            log::warn!("[Punchy] bundled player_3_p.animation.json is not UTF-8");
            return None;
        };
        let builtin = crate::game::punchy::parse_builtin(first, third);
        for (file, counts) in [
            ("player.animation.json", builtin.first_person_counts),
            ("player_3_p.animation.json", builtin.third_person_counts),
        ] {
            log::info!(
                "[Punchy] loaded {file}: {} clips, {} bone tracks, {} keyframes",
                counts.clips,
                counts.bone_tracks,
                counts.keyframes
            );
        }
        Some(builtin)
    });
}
