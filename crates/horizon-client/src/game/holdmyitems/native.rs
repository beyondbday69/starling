#![allow(warnings)]
#![allow(clippy::all)]

// Hold My Items (HMI 5.2.0) adapter to `crate::game::Game<'_>`
// (Horizon Nightly c9d474dd9116e84c243f8992d75c11314df56f06, see horizon-mixin.toml).
// Injected as `crate::game::holdmyitems_native` (`file = "crates/horizon-client/src/game.rs"`).

use super::punchy;
use super::punchy_loader;
use super::runtime::{
    self as hmi, Config, HandEvaluation, HmiParticle, HmiState, ItemFlags, LoadedConfig, Mat4f,
    ModelPartAnimator, ParticleBlend, ParticleSpace, PlayerFrameInput, SettingsEffect, UseKind,
};
use crate::block_entity_render::{diffuse_lights, vertex_light};
use crate::first_person::{self, Hand};
use crate::game::maps;
use crate::game::native_hooks::{NativeColoredLight, NativeMod, NativeShake};
use crate::game::{Dim, Game, Screen};
use crate::hud::HudBatch;
use crate::item_render::{
    self, ItemQuad, ItemRenderState, ItemSink, LayerGeometry, WorldSink, transform_normal,
};
use crate::items::ItemStack;
use crate::mesher::Vertex;
use crate::spear::Kinetic;
use horizon_assets::item_model::{DisplayContext, FoilType};
use horizon_core::use_animation::UseAnimation;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const BUNDLED_RESOURCEPACK: &[u8] = crate::native_data!("holdmyitems", "holdmyitems-pack.zip");
const BUNDLED_PACK_FILENAME: &str = "holdmyitems-pack.zip";
const BUNDLED_PACK_ID: &str = "file/holdmyitems-pack.zip";
const BUNDLED_PUNCHY_ANIM: &[u8] = crate::native_data!("holdmyitems", "player.animation.json");
const BUNDLED_PUNCHY_GEO: &[u8] = crate::native_data!("holdmyitems", "player.geo.json");
const BUNDLED_TUNING_TEMPLATE: &[u8] = crate::native_data!("holdmyitems", "tuning_template.json");
const BUNDLED_CUSTOM_BINDINGS: &[u8] = crate::native_data!("holdmyitems", "custom_bindings.json");

#[derive(Default)]
struct State {
    config: Option<LoadedConfig>,
    scripts_loaded: bool,
    punchy_loaded: bool,
    pack_ensured: bool,
    inspect_down: bool,
    overlay_closed_esc: bool,
    left_continued: bool,
    right_continued: bool,
    last_partial: f32,
    hmi: HmiState,
    punchy: punchy::PunchyEngine,
    punchy_catalog: punchy_loader::AnimationCatalog,
    /// Pre-baked local-space map vertices (`Mat4::IDENTITY`) for mainhand/offhand maps,
    /// refreshed each frame in `holdmyitems_frame(&mut self)` so `holdmyitems_render_hands(&self)`
    /// can pose and emit them without needing `&mut self`.
    cached_maps: [Option<(i32, Vec<Vertex>)>; 2],
    cached_prop_states: std::collections::HashMap<
        (u32, &'static str, &'static str),
        Option<horizon_world::registry::BlockStateId>,
    >,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn with_state<T>(run: impl FnOnce(&mut State) -> T) -> T {
    let mutex = STATE.get_or_init(|| Mutex::new(State::default()));
    let mut guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
    run(&mut guard)
}

pub(super) fn read_config(game: &Game<'_>) -> LoadedConfig {
    match game.native_setting(hmi::ID, hmi::CONFIG_FILE) {
        Some(text) => Config::from_json(&text).map_err(|e| format!("{}: {e}", hmi::CONFIG_FILE)),
        None => Ok(Config::default()),
    }
}

pub(super) fn apply_config(loaded: LoadedConfig) {
    if let Err(error) = &loaded {
        eprintln!("Hold My Items config error: {error}");
    }
    with_state(|s| s.config = Some(loaded));
}

pub(super) fn loaded_config(game: &Game<'_>) -> LoadedConfig {
    if let Some(loaded) = with_state(|s| s.config.clone()) {
        return loaded;
    }
    let read = read_config(game);
    with_state(|s| s.config.get_or_insert(read).clone())
}

fn active_config(game: &Game<'_>) -> Option<Config> {
    loaded_config(game).ok()
}

fn enabled(game: &Game<'_>) -> bool {
    game.native_window() && game.native_on(hmi::ID)
}

fn load_bundled_scripts(game: &Game<'_>, state: &mut State) {
    if state.scripts_loaded {
        return;
    }
    state.scripts_loaded = true;
    state.hmi.overrides = hmi::LuaOverrides::default();
    if let Some(built_dir) = game.native_built_data(hmi::ID) {
        for file in [
            "hand_pose.lua",
            "hand_relative_pose.lua",
            "item_pose.lua",
            "item_model.lua",
        ] {
            if let Ok(script) = std::fs::read_to_string(built_dir.join(file)) {
                state.hmi.overrides.parse_script(&script);
            }
        }
    }
    let data_dir = game.native_data_dir(hmi::ID);
    for file in [
        "hand_pose.lua",
        "hand_relative_pose.lua",
        "item_pose.lua",
        "item_model.lua",
    ] {
        if let Ok(script) = std::fs::read_to_string(data_dir.join(file)) {
            state.hmi.overrides.parse_script(&script);
        }
    }
}

fn collect_dir_files_recursive(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut sub: Vec<std::path::PathBuf> =
        entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    sub.sort();
    for path in sub {
        if path.is_dir() {
            collect_dir_files_recursive(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn ingest_pack_json_entry(
    state: &mut State,
    bindings: &mut punchy_loader::CustomBindings,
    rel_name: &str,
    text: &str,
) {
    let low = rel_name.replace('\\', "/").to_ascii_lowercase();
    let fname = low.rsplit('/').next().unwrap_or(&low);
    if fname == "custom_bindings.json" {
        if let Ok(parsed) = punchy_loader::parse_custom_bindings_json(text) {
            bindings.merge(parsed);
        }
        return;
    }
    if fname == "tuning_template.json"
        || low.contains("/compat/")
        || low.starts_with("compat/")
        || low.contains("/definitions/")
        || low.starts_with("definitions/")
    {
        let _ = state.punchy_catalog.tuning.ingest_json(text);
        let _ = state.punchy.ingest_tuning_json(text);
        return;
    }
    if fname.ends_with(".geo.json") {
        if let Ok(rig) = punchy::clip::GeoRig::parse_geo_json(text)
            && !rig.bones.is_empty()
        {
            state.punchy.geo_rig = rig;
        }
        return;
    }
    if fname.ends_with(".json") {
        if let Err(err) = state.punchy.merge_animation_json(text) {
            eprintln!("Custom animation load error ({rel_name}): {err}");
        } else {
            let _ = state
                .punchy_catalog
                .ingest_animation_json(rel_name, text, true);
        }
    }
}

fn ensure_punchy_loaded(game: &Game<'_>, state: &mut State) {
    if state.punchy_loaded {
        return;
    }
    state.punchy_loaded = true;
    state.punchy.reset_assets();
    state.punchy_catalog.clear();
    let built_dir = game.native_built_data(hmi::ID);
    let data_dir = game.native_data_dir(hmi::ID);

    let read_asset = |name: &str, embedded: &'static [u8]| -> Option<String> {
        if let Ok(text) = std::fs::read_to_string(data_dir.join(name)) {
            return Some(text);
        }
        if let Some(dir) = &built_dir
            && let Ok(text) = std::fs::read_to_string(dir.join(name))
        {
            return Some(text);
        }
        std::str::from_utf8(embedded).ok().map(str::to_owned)
    };

    if let (Some(anim), Some(geo)) = (
        read_asset("player.animation.json", BUNDLED_PUNCHY_ANIM),
        read_asset("player.geo.json", BUNDLED_PUNCHY_GEO),
    ) {
        if let Err(err) = state.punchy.load_assets(&anim, &geo) {
            eprintln!("Hold My Items Punchy asset load error: {err}");
        } else {
            let _ = state
                .punchy_catalog
                .ingest_animation_json("bundled:punchy", &anim, false);
        }
    }

    if let Some(tuning_src) = read_asset("tuning_template.json", BUNDLED_TUNING_TEMPLATE) {
        let _ = state.punchy_catalog.tuning.ingest_json(&tuning_src);
        let _ = state.punchy.ingest_tuning_json(&tuning_src);
    }

    let mut merged_bindings = punchy_loader::CustomBindings::default();
    if let Ok(bundled_bind) = std::str::from_utf8(BUNDLED_CUSTOM_BINDINGS)
        && let Ok(parsed) = punchy_loader::parse_custom_bindings_json(bundled_bind)
    {
        merged_bindings.merge(parsed);
    }
    if let Some(dir) = &built_dir
        && let Ok(t) = std::fs::read_to_string(dir.join("custom_bindings.json"))
        && let Ok(parsed) = punchy_loader::parse_custom_bindings_json(&t)
    {
        merged_bindings.merge(parsed);
    }

    // Recursively load custom animation packs, tuning/compat/definitions JSONs, and `.zip` packs
    let mut scan_dirs = vec![
        data_dir.join("animations"),
        data_dir.join("compat"),
        data_dir.join("definitions"),
        data_dir.join("packs"),
    ];
    if let Some(dir) = &built_dir {
        scan_dirs.push(dir.join("animations"));
        scan_dirs.push(dir.join("compat"));
        scan_dirs.push(dir.join("definitions"));
        scan_dirs.push(dir.join("packs"));
    }
    for dir in scan_dirs {
        let mut paths = Vec::new();
        collect_dir_files_recursive(&dir, &mut paths);
        let is_compat = dir.file_name().and_then(|s| s.to_str()) == Some("compat");
        let is_defs = dir.file_name().and_then(|s| s.to_str()) == Some("definitions");
        for path in paths {
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "zip" {
                if let Ok(bytes) = std::fs::read(&path)
                    && let Ok(entries) = punchy_loader::extract_json_files_from_zip(&bytes)
                {
                    for (entry_path, entry_text) in entries {
                        ingest_pack_json_entry(
                            state,
                            &mut merged_bindings,
                            &entry_path,
                            &entry_text,
                        );
                    }
                }
                continue;
            }
            if ext != "json" {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path) {
                let tag = if is_compat {
                    format!("compat/{fname}")
                } else if is_defs {
                    format!("definitions/{fname}")
                } else {
                    path.to_string_lossy().into_owned()
                };
                ingest_pack_json_entry(state, &mut merged_bindings, &tag, &text);
            }
        }
    }

    // Also load `.zip` packs dropped directly into `data_dir` (excluding HMI resourcepack zip)
    if let Ok(top_entries) = std::fs::read_dir(&data_dir) {
        let mut zips: Vec<std::path::PathBuf> = top_entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
                    && p.file_name().and_then(|s| s.to_str()) != Some(BUNDLED_PACK_FILENAME)
            })
            .collect();
        zips.sort();
        for zp in zips {
            if let Ok(bytes) = std::fs::read(&zp)
                && let Ok(entries) = punchy_loader::extract_json_files_from_zip(&bytes)
            {
                for (entry_path, entry_text) in entries {
                    ingest_pack_json_entry(state, &mut merged_bindings, &entry_path, &entry_text);
                }
            }
        }
    }

    if let Ok(custom_text) = std::fs::read_to_string(data_dir.join("custom_animations.json")) {
        if state.punchy.merge_animation_json(&custom_text).is_ok() {
            let _ = state.punchy_catalog.ingest_animation_json(
                "custom_animations.json",
                &custom_text,
                true,
            );
        }
    }

    for bind_path in [
        data_dir.join("custom_bindings.json"),
        data_dir.join("animations").join("custom_bindings.json"),
    ] {
        if let Ok(bind_text) = std::fs::read_to_string(&bind_path) {
            match punchy_loader::parse_custom_bindings_json(&bind_text) {
                Ok(bindings) => merged_bindings.merge(bindings),
                Err(err) => eprintln!("Custom bindings parse error: {err}"),
            }
        }
    }

    state.punchy_catalog.bindings = merged_bindings.clone();
    state.punchy.set_custom_bindings(
        merged_bindings.actions,
        merged_bindings.items,
        merged_bindings.speeds,
        merged_bindings.disabled.into_iter().collect(),
    );
}

fn to_punchy_use_kind(kind: UseKind) -> punchy::PunchyUseKind {
    match kind {
        UseKind::None => punchy::PunchyUseKind::None,
        UseKind::Eat => punchy::PunchyUseKind::Food,
        UseKind::Drink => punchy::PunchyUseKind::Drink,
        UseKind::Bow => punchy::PunchyUseKind::Bow,
        UseKind::Crossbow => punchy::PunchyUseKind::Crossbow,
        UseKind::Block => punchy::PunchyUseKind::Block,
        UseKind::Trident => punchy::PunchyUseKind::Trident,
        UseKind::Spear => punchy::PunchyUseKind::Spear,
        UseKind::Spyglass => punchy::PunchyUseKind::Spyglass,
        UseKind::TootHorn => punchy::PunchyUseKind::TootHorn,
        UseKind::Brush => punchy::PunchyUseKind::Brush,
    }
}

fn to_punchy_settings(cfg: &Config) -> punchy::PunchySettings {
    punchy::PunchySettings {
        animation_speed: cfg.punchy_anim_speed.clamp(0.5, 7.0),
        camera_animations: cfg.punchy_camera_animations && cfg.camera_shake,
        custom_walk: cfg.punchy_walk_bob,
        sprint_swing: cfg.punchy_sprint_swing,
        swim_animations: cfg.punchy_swim_anim,
        show_empty_offhand: cfg.punchy_show_empty_offhand,
        arm_physics: cfg.punchy_arm_physics,
        block_render_3d: cfg.block_render_3d,
        x_offset: cfg.x_offset,
        y_offset: cfg.y_offset,
        z_offset: cfg.z_offset,
    }
}

fn punchy_on_off_color(v: bool) -> (&'static str, u32) {
    if v {
        ("[ON]", 0x55FF55)
    } else {
        ("[OFF]", 0xC23B30)
    }
}

fn punchy_ui_rows(cfg: &Config, tab: usize) -> Vec<(&'static str, String, u32)> {
    match tab % 4 {
        0 => {
            let (m_lbl, m_col) = if cfg.punchy_mode {
                ("[PUNCHY!]", 0xF2B01E)
            } else {
                ("[HMI 5.2.1]", 0x55FFFF)
            };
            let (b_lbl, b_col) = punchy_on_off_color(cfg.block_render_3d);
            let (p_lbl, p_col) = punchy_on_off_color(cfg.hand_particles);
            let (l_lbl, l_col) = punchy_on_off_color(cfg.dynamic_lights);
            let (c_lbl, c_col) = punchy_on_off_color(cfg.camera_shake);
            let (s_lbl, s_col) = punchy_on_off_color(cfg.switch_sounds);
            let (e_lbl, e_col) = punchy_on_off_color(cfg.enchanted_outlines);
            vec![
                ("Animation Engine", m_lbl.to_owned(), m_col),
                ("3D Held Blocks", b_lbl.to_owned(), b_col),
                ("Hand Glow Particles", p_lbl.to_owned(), p_col),
                ("Dynamic Hand Light", l_lbl.to_owned(), l_col),
                ("Camera Shake/Motion", c_lbl.to_owned(), c_col),
                ("Switch & Bell Sounds", s_lbl.to_owned(), s_col),
                ("Enchanted Outlines", e_lbl.to_owned(), e_col),
            ]
        }
        1 => {
            let (m_lbl, m_col) = punchy_on_off_color(cfg.punchy_mode);
            let (cam_lbl, cam_col) = punchy_on_off_color(cfg.punchy_camera_animations);
            let (walk_lbl, walk_col) = punchy_on_off_color(cfg.punchy_walk_bob);
            let (spr_lbl, spr_col) = punchy_on_off_color(cfg.punchy_sprint_swing);
            let (off_lbl, off_col) = punchy_on_off_color(cfg.punchy_show_empty_offhand);
            let (ui_lbl, ui_col) = punchy_on_off_color(cfg.punchy_custom_ui);
            vec![
                ("Punchy! FPA Mode", m_lbl.to_owned(), m_col),
                (
                    "Anim Speed",
                    format!("< {:.2}x >", cfg.punchy_anim_speed),
                    0xFFE8A3,
                ),
                ("Camera Animations", cam_lbl.to_owned(), cam_col),
                ("Walk Bob & Lean", walk_lbl.to_owned(), walk_col),
                ("Sprint Swing Blend", spr_lbl.to_owned(), spr_col),
                ("Show Empty Offhand", off_lbl.to_owned(), off_col),
                ("Custom HUD Style", ui_lbl.to_owned(), ui_col),
            ]
        }
        2 => {
            let (phys_lbl, phys_col) = punchy_on_off_color(cfg.punchy_arm_physics);
            let (swim_lbl, swim_col) = punchy_on_off_color(cfg.punchy_swim_anim);
            let (cmb_lbl, cmb_col) = punchy_on_off_color(cfg.sword_counter_attack);
            vec![
                (
                    "Base Swing Ticks",
                    format!("< {}t >", cfg.swing_speed),
                    0xFFE8A3,
                ),
                ("Arm Physics Lag", phys_lbl.to_owned(), phys_col),
                ("Swim Animations", swim_lbl.to_owned(), swim_col),
                ("Sword Counter Combo", cmb_lbl.to_owned(), cmb_col),
                ("Offset X", format!("< {:+.2} >", cfg.x_offset), 0xD4D4D4),
                ("Offset Y", format!("< {:+.2} >", cfg.y_offset), 0xD4D4D4),
                ("Offset Z", format!("< {:+.2} >", cfg.z_offset), 0xD4D4D4),
            ]
        }
        _ => {
            let (b_lbl, b_col) = punchy_on_off_color(cfg.block_render_3d);
            let (e_lbl, e_col) = punchy_on_off_color(cfg.enchanted_outlines);
            let (l_lbl, l_col) = punchy_on_off_color(cfg.dynamic_lights);
            let (o_lbl, o_col) = punchy_on_off_color(cfg.punchy_show_empty_offhand);
            vec![
                ("3D Held Blocks", b_lbl.to_owned(), b_col),
                ("Enchanted Outlines", e_lbl.to_owned(), e_col),
                ("Dynamic Hand Light", l_lbl.to_owned(), l_col),
                ("Show Empty Offhand", o_lbl.to_owned(), o_col),
                ("Reset Defaults", "[RESET]".to_owned(), 0xC23B30),
            ]
        }
    }
}

fn punchy_ui_activate(cfg: &mut Config, tab: usize, cursor: usize, dir: i32) -> bool {
    let step = if dir < 0 { -1.0_f32 } else { 1.0_f32 };
    match tab % 4 {
        0 => match cursor {
            0 => cfg.punchy_mode = !cfg.punchy_mode,
            1 => cfg.block_render_3d = !cfg.block_render_3d,
            2 => cfg.hand_particles = !cfg.hand_particles,
            3 => cfg.dynamic_lights = !cfg.dynamic_lights,
            4 => cfg.camera_shake = !cfg.camera_shake,
            5 => cfg.switch_sounds = !cfg.switch_sounds,
            6 => cfg.enchanted_outlines = !cfg.enchanted_outlines,
            _ => return false,
        },
        1 => match cursor {
            0 => cfg.punchy_mode = !cfg.punchy_mode,
            1 => cfg.punchy_anim_speed = (cfg.punchy_anim_speed + step * 0.25).clamp(0.5, 7.0),
            2 => cfg.punchy_camera_animations = !cfg.punchy_camera_animations,
            3 => cfg.punchy_walk_bob = !cfg.punchy_walk_bob,
            4 => cfg.punchy_sprint_swing = !cfg.punchy_sprint_swing,
            5 => cfg.punchy_show_empty_offhand = !cfg.punchy_show_empty_offhand,
            6 => cfg.punchy_custom_ui = !cfg.punchy_custom_ui,
            _ => return false,
        },
        2 => match cursor {
            0 => {
                let next = (cfg.swing_speed as i32 + dir * 2).clamp(4, 24);
                cfg.swing_speed = next as u32;
            }
            1 => cfg.punchy_arm_physics = !cfg.punchy_arm_physics,
            2 => cfg.punchy_swim_anim = !cfg.punchy_swim_anim,
            3 => cfg.sword_counter_attack = !cfg.sword_counter_attack,
            4 => cfg.x_offset = (cfg.x_offset + step * 0.02).clamp(-0.5, 0.5),
            5 => cfg.y_offset = (cfg.y_offset + step * 0.02).clamp(-0.5, 0.5),
            6 => cfg.z_offset = (cfg.z_offset + step * 0.02).clamp(-0.5, 0.5),
            _ => return false,
        },
        _ => match cursor {
            0 => cfg.block_render_3d = !cfg.block_render_3d,
            1 => cfg.enchanted_outlines = !cfg.enchanted_outlines,
            2 => cfg.dynamic_lights = !cfg.dynamic_lights,
            3 => cfg.punchy_show_empty_offhand = !cfg.punchy_show_empty_offhand,
            4 => *cfg = Config::default(),
            _ => return false,
        },
    }
    true
}

#[inline]
fn to_glam(m: Mat4f) -> glam::Mat4 {
    glam::Mat4::from_cols_array(&m.0)
}

/// Custom `ItemSink` that applies `ModelPartAnimator` (`item_model.lua`) per-quad transforms
/// in local model space `[0..1]^3` before delegating to Horizon's `WorldSink`.
struct HmiAnimatedSink<'a, 'b> {
    world: WorldSink<'a>,
    animator: &'b ModelPartAnimator,
    layer_pose: glam::Mat4,
    layer_pose_inv: glam::Mat4,
    quad_index: usize,
}

impl ItemSink for HmiAnimatedSink<'_, '_> {
    fn quad(&mut self, mut quad: ItemQuad) {
        let idx = self.quad_index;
        self.quad_index += 1;
        if let Some(part_mat) = self.animator.matrix_for_quad(idx) {
            let world_delta = self.layer_pose * to_glam(part_mat) * self.layer_pose_inv;
            quad.pos = quad.pos.map(|p| world_delta.transform_point3(p));
            quad.normal = transform_normal(world_delta, quad.normal);
        }
        self.world.quad(quad);
    }
}

impl Game<'_> {
    fn ensure_bundled_hmi_pack(&mut self) {
        let packs_dir = crate::game::packs::packs_dir();
        let _ = std::fs::create_dir_all(&packs_dir);
        let pack_path = packs_dir.join(BUNDLED_PACK_FILENAME);
        let needs_write = std::fs::metadata(&pack_path)
            .map(|m| m.len() != BUNDLED_RESOURCEPACK.len() as u64)
            .unwrap_or(true);
        if needs_write {
            let _ = std::fs::write(&pack_path, BUNDLED_RESOURCEPACK);
        }
        let has_sprite = self.gui.atlas.sprites.contains_key("item/basket_3d")
            || self
                .gui
                .atlas
                .sprites
                .contains_key("minecraft:item/basket_3d");
        let mut added_to_settings = false;
        if !self
            .settings
            .resource_packs
            .iter()
            .any(|p| p == BUNDLED_PACK_ID)
        {
            self.settings
                .resource_packs
                .push(BUNDLED_PACK_ID.to_owned());
            self.settings.save(&Self::options_path());
            added_to_settings = true;
        }
        if !has_sprite && (needs_write || added_to_settings) {
            self.reload_packs();
        }
    }

    fn inspect_key_name(&self) -> String {
        self.native_mod_key(hmi::ID, hmi::INSPECT_KEY, hmi::INSPECT_KEY_DEFAULT)
    }

    fn punchy_menu_key_name(&self) -> String {
        self.native_mod_key(hmi::ID, hmi::PUNCHY_MENU_KEY, hmi::PUNCHY_MENU_KEY_DEFAULT)
    }

    fn to_punchy_snapshot(
        &self,
        input: &PlayerFrameInput,
        main_flags: &ItemFlags,
        off_flags: &ItemFlags,
    ) -> punchy::PunchySnapshot {
        let main_trident_loyalty = self
            .held()
            .is_some_and(|s| s.enchantment_level("minecraft:loyalty") > 0);
        let off_trident_loyalty = self
            .offhand
            .as_ref()
            .is_some_and(|s| s.enchantment_level("minecraft:loyalty") > 0);
        let use_swing = self.use_held() && !self.attack_held() && !input.block_breaking;
        punchy::PunchySnapshot {
            main_hand_right: !self.settings.main_hand_left,
            speed: input.speed,
            y_speed: input.y_speed,
            pitch: input.pitch,
            yaw: input.yaw,
            on_ground: input.on_ground,
            sneaking: input.sneaking,
            sprinting: self.player.as_ref().is_some_and(|p| p.sprinting),
            swimming: input.swimming,
            crawling: input.crawling,
            climbing: input.climbing,
            touching_water: input.touching_water,
            using_item: input.using_item,
            active_main_hand: input.active_main_hand,
            inspect_held: input.inspect_held,
            block_breaking: input.block_breaking,
            main_item_id: main_flags.id.clone(),
            off_item_id: off_flags.id.clone(),
            main_use_kind: to_punchy_use_kind(main_flags.use_kind),
            off_use_kind: to_punchy_use_kind(off_flags.use_kind),
            main_is_block: main_flags.is_block,
            off_is_block: off_flags.is_block,
            main_equip: input.main_equip_progress,
            off_equip: input.off_equip_progress,
            use_swing,
            fishing_hook_out: self.hook.is_some(),
            main_trident_loyalty,
            off_trident_loyalty,
            main_charged_crossbow: main_flags.is_charged_crossbow,
            off_charged_crossbow: off_flags.is_charged_crossbow,
            main_should_translate: false,
            off_should_translate: false,
            main_render_as_block: main_flags.is_block,
            off_render_as_block: off_flags.is_block,
            main_apply_block_rot: main_flags.is_block,
            off_apply_block_rot: off_flags.is_block,
        }
    }

    fn classify_stack(&self, stack: Option<&ItemStack>, partial: f32) -> ItemFlags {
        let Some(stack) = stack else {
            return ItemFlags::empty();
        };
        let id = stack.item.to_string();
        if id == "minecraft:air" || stack.count == 0 {
            return ItemFlags::empty();
        }
        let registry = self.pack.assets.registry;
        let is_block = registry.default_state(&id).is_some();
        let is_enchanted = stack.has_foil(Some(true)) || stack.has_any_enchantments();
        let view = item_render::stack_view(stack);
        let components = self.pack.item_renderer.models.components(&view);
        let is_charged_crossbow = stack.data().is_some_and(|d| !d.charged.is_empty());

        let short = id.strip_prefix("minecraft:").unwrap_or(&id);
        let use_kind =
            if Kinetic::of(&id).is_some() || components.get("minecraft:kinetic_weapon").is_some() {
                UseKind::Spear
            } else if short == "bow" {
                UseKind::Bow
            } else if short == "crossbow" {
                UseKind::Crossbow
            } else if short == "trident" {
                UseKind::Trident
            } else if short == "brush" {
                UseKind::Brush
            } else if short == "spyglass" {
                UseKind::Spyglass
            } else if short == "goat_horn" {
                UseKind::TootHorn
            } else if components.get("minecraft:blocks_attacks").is_some() || short == "shield" {
                UseKind::Block
            } else if let Some(consumable) = components.get("minecraft:consumable") {
                match first_person::consumable_animation(consumable) {
                    UseAnimation::Drink => UseKind::Drink,
                    UseAnimation::TootHorn => UseKind::TootHorn,
                    _ => UseKind::Eat,
                }
            } else {
                UseKind::None
            };

        let is_cooling_down = use_kind == UseKind::Block && self.shield_cooldown > 0;

        let mut spear_can_damage = true;
        let mut spear_can_dismount = true;
        let mut spear_can_knockback = true;
        let mut spear_hit_impact = false;
        if let Some(k) = Kinetic::of(&id) {
            if let Some((_, ticks_used)) = self.using {
                let t = ticks_used as i32;
                spear_can_damage = t <= k.delay_ticks + k.damage.max_duration_ticks;
                spear_can_dismount = t <= k.delay_ticks + k.dismount.max_duration_ticks;
                spear_can_knockback = t <= k.delay_ticks + k.knockback.max_duration_ticks;
            }
            spear_hit_impact = self.kinetic_hit_ticks(partial) < 10.0;
        }

        ItemFlags {
            id,
            is_empty: false,
            is_block,
            is_enchanted,
            use_kind,
            is_charged_crossbow,
            is_cooling_down,
            spear_can_damage,
            spear_can_dismount,
            spear_can_knockback,
            spear_hit_impact,
        }
    }

    fn build_frame_input(
        &self,
        partial: f32,
        inspect_down: bool,
        block_breaking: bool,
    ) -> PlayerFrameInput {
        let Some(p) = self.player.as_ref() else {
            return PlayerFrameInput::default();
        };
        let vx = p.velocity.x as f32;
        let vy = p.velocity.y as f32;
        let vz = p.velocity.z as f32;
        let speed = (vx * vx + vz * vz).sqrt();
        let crawling = p.pose == crate::pose::Pose::Swimming && !p.fluids.was_touching_water;
        let heights = self.heights.interpolated(partial);
        let vis = self.visible_hand_items();
        let main_scale = vis[0].as_ref().map_or(1.0, |s| {
            self.pack
                .item_renderer
                .models
                .swap_animation_scale(&item_render::stack_view(s))
        });
        let off_scale = vis[1].as_ref().map_or(1.0, |s| {
            self.pack
                .item_renderer
                .models
                .swap_animation_scale(&item_render::stack_view(s))
        });
        let main_equip = ((1.0 - heights[0]) * main_scale).clamp(0.0, 1.0);
        let off_equip = ((1.0 - heights[1]) * off_scale).clamp(0.0, 1.0);
        let actively_playing = self.is_hmi_actively_playing();

        PlayerFrameInput {
            pitch: self.pitch,
            yaw: self.yaw,
            speed,
            y_speed: vy,
            on_ground: p.ground.on_ground,
            sneaking: p.shift_key_down || p.local_crouching,
            swimming: p.swimming,
            crawling,
            climbing: p.last_climbable.is_some(),
            touching_water: p.fluids.was_touching_water,
            using_riptide: p.auto_spin_attack_ticks > 0,
            using_item: self.using.is_some(),
            active_main_hand: self.used_hand() != Some(Hand::Off),
            inspect_held: inspect_down && actively_playing,
            block_breaking,
            age_ticks: self.ticks as f32 + partial,
            main_equip_progress: main_equip,
            off_equip_progress: off_equip,
        }
    }

    #[inline]
    fn is_hmi_actively_playing(&self) -> bool {
        self.native_playing()
            && !self.pause
            && self.screen == Screen::Playing
            && !self.dialog_open()
    }

    #[inline]
    fn attack_held(&self) -> bool {
        self.left || self.pad.holds_action("key.attack")
    }

    #[inline]
    fn use_held(&self) -> bool {
        self.right || self.pad.holds_action("key.use")
    }

    #[inline]
    fn is_hmi_breaking_block(&self) -> bool {
        if !self.is_hmi_actively_playing() || self.using.is_some() {
            return false;
        }
        if self.creative && !self.res.items().can_destroy_block(self.held(), true) {
            return false;
        }
        let breaking = self.mining.is_some()
            || self.clicks.destroying.active
            || (self.attack_held()
                && self.pick().is_some_and(|h| {
                    !self
                        .res
                        .facts()
                        .is_air(self.world.block(h.pos[0], h.pos[1], h.pos[2]))
                }));
        // The block ray can hit the wall behind a mob. The actual entity hit takes precedence.
        breaking && !self.entity_targeted()
    }

    /// Sanitizes continuous animation hold state when screens, dialogs, or pause occur.
    /// Does not mutate game input or mining state so block breaking is never interrupted.
    fn sanitize_hmi_mouse_state(&mut self) {
        if !self.is_hmi_actively_playing() {
            with_state(|s| {
                s.left_continued = false;
                s.right_continued = false;
            });
        }
    }

    /// `horizon_client::game::hand::Game<'_>::swing_hand` HEAD hook.
    pub(crate) fn holdmyitems_swing_hand(&mut self, hand: Hand) {
        if !enabled(self) {
            return;
        }
        let Some(cfg) = active_config(self) else {
            return;
        };
        let stack = match hand {
            Hand::Main => self.held(),
            Hand::Off => self.offhand.as_ref(),
        };
        let flags = self.classify_stack(stack, 0.0);
        let main_flags = self.classify_stack(self.held(), 0.0);
        let off_flags = self.classify_stack(self.offhand.as_ref(), 0.0);
        let inspect_down = with_state(|s| s.inspect_down);
        let breaking = self.is_hmi_breaking_block();
        let frame_input = self.build_frame_input(0.0, inspect_down, breaking);
        let mut punchy_snap = self.to_punchy_snapshot(&frame_input, &main_flags, &off_flags);
        let is_main = hand == Hand::Main;
        if is_main && self.used_hand() == Some(Hand::Off) {
            punchy_snap.use_swing = false;
        }
        let left_now = self.attack_held() || breaking || (is_main && self.clicks.destroying.active);
        let right_now = self.use_held();
        with_state(|s| {
            ensure_punchy_loaded(self, s);
            let continuous_hold = if is_main {
                let cont = breaking || (left_now && s.left_continued);
                s.left_continued = left_now;
                cont
            } else {
                let cont = right_now && s.right_continued;
                s.right_continued = right_now;
                cont
            };
            if is_main {
                s.hmi.block_breaking = breaking;
            }
            if cfg.punchy_mode {
                s.punchy.on_swing(is_main, &punchy_snap, continuous_hold);
            } else {
                s.hmi.on_swing_ex(is_main, &flags, &cfg, continuous_hold);
            }
        });
    }

    /// `native_tick` (20 TPS): syncs haste/fatigue amplifiers and sanitizes input state.
    /// Swing progression itself is stepped in `holdmyitems_frame` via `dt` so it never
    /// desynchronizes or double-steps across threads.
    pub(crate) fn holdmyitems_tick(&mut self) {
        if !enabled(self) || self.player.is_none() {
            return;
        }
        self.sanitize_hmi_mouse_state();
        let breaking = self.is_hmi_breaking_block();
        let left_now = self.attack_held() || breaking || self.clicks.destroying.active;
        let right_now = self.use_held();
        let effects = &self.potions.effects;
        let haste = effects
            .amplifier("haste")
            .max(effects.amplifier("conduit_power"));
        let fatigue = effects.amplifier("mining_fatigue");
        with_state(|s| {
            if !left_now {
                s.left_continued = false;
            }
            if !right_now {
                s.right_continued = false;
            }
            s.hmi.block_breaking = breaking;
            s.hmi.last_haste = haste;
            s.hmi.last_fatigue = fatigue;
        });
    }

    /// `native_frame`: steps HMI spring-damper physics, plays switch/bell/flower sounds,
    /// and pre-caches local map vertices when a filled map is held.
    pub(crate) fn holdmyitems_frame(&mut self, elapsed: Duration) {
        if !enabled(self) {
            return;
        }
        let Some(cfg) = active_config(self) else {
            return;
        };
        let need_pack_check = with_state(|s| {
            load_bundled_scripts(self, s);
            ensure_punchy_loaded(self, s);
            let check = !s.pack_ensured;
            s.pack_ensured = true;
            check
        });
        if need_pack_check {
            self.ensure_bundled_hmi_pack();
        }
        if self.player.is_none() {
            with_state(|s| {
                s.inspect_down = false;
                s.left_continued = false;
                s.right_continued = false;
                s.hmi.clear_active_swings();
                s.hmi.particles.clear();
                s.cached_maps = [None, None];
            });
            return;
        }

        self.sanitize_hmi_mouse_state();

        let actively_playing = self.is_hmi_actively_playing();
        let breaking = self.is_hmi_breaking_block();
        let left_now = self.attack_held() || breaking || self.clicks.destroying.active;
        let right_now = self.use_held();
        let dt = if self.pause {
            0.0
        } else {
            elapsed.as_secs_f32().clamp(0.0, 0.05)
        };
        let partial = self.clock.fraction() as f32;
        let effects = &self.potions.effects;
        let haste = effects
            .amplifier("haste")
            .max(effects.amplifier("conduit_power"));
        let fatigue = effects.amplifier("mining_fatigue");
        let inspect_down = with_state(|s| {
            if !actively_playing {
                s.inspect_down = false;
            }
            if !left_now {
                s.left_continued = false;
            }
            if !right_now {
                s.right_continued = false;
            }
            s.last_partial = partial;
            s.hmi.last_haste = haste;
            s.hmi.last_fatigue = fatigue;
            s.inspect_down
        });
        let main_flags = self.classify_stack(self.held(), partial);
        let off_flags = self.classify_stack(self.offhand.as_ref(), partial);
        let input = self.build_frame_input(partial, inspect_down, breaking);
        let punchy_snap = self.to_punchy_snapshot(&input, &main_flags, &off_flags);
        let punchy_cfg = to_punchy_settings(&cfg);

        let sounds = with_state(|s| {
            if cfg.punchy_mode {
                s.punchy.step_frame(dt, partial, &punchy_snap, &punchy_cfg);
                s.hmi.particles.clear();
                Vec::new()
            } else {
                s.hmi
                    .step_frame(dt, partial, &main_flags, &off_flags, &input, &cfg)
            }
        });
        for snd in sounds {
            self.audio
                .play_unshared(snd.sound, None, snd.volume, snd.pitch);
        }

        // Pre-cache filled map geometry in local map space (`Mat4::IDENTITY`) while we have `&mut self`.
        let vis = self.visible_hand_items();
        with_state(|s| {
            for (slot_idx, maybe_stack) in vis.iter().enumerate() {
                if let Some(stack) = maybe_stack
                    && let Some(map_id) = maps::map_id(stack)
                {
                    if let Some((cached_id, verts)) = &mut s.cached_maps[slot_idx] {
                        if *cached_id == map_id {
                            verts.clear();
                            self.held_map(glam::Mat4::IDENTITY, map_id, 0xF0F0, verts);
                            continue;
                        }
                    }
                    let mut verts = Vec::with_capacity(32);
                    self.held_map(glam::Mat4::IDENTITY, map_id, 0xF0F0, &mut verts);
                    s.cached_maps[slot_idx] = Some((map_id, verts));
                } else {
                    s.cached_maps[slot_idx] = None;
                }
            }
        });
    }

    /// Replaces `out` (the first-person hand vertex buffer from `hand_geometry`) with
    /// the complete Hold My Items 5.2.0 first-person arms, 3D blocks, items, per-quad
    /// animations, maps, and first-person particles. Returns `true` when `out` was replaced.
    pub(in crate::game) fn holdmyitems_active(&self) -> bool {
        enabled(self) && active_config(self).is_some()
    }

    pub(crate) fn holdmyitems_render_hands(&self, partial: f32, out: &mut Vec<Vertex>) -> bool {
        if !enabled(self) {
            return false;
        }
        let Some(cfg) = active_config(self) else {
            return false;
        };
        if self.spectator()
            || self.ui.hide_gui
            || self.sleeping.is_some()
            || !self.camera_type.is_first_person()
            || self.scoping()
            || self.screen != Screen::Playing
            || self
                .player
                .as_ref()
                .is_none_or(|p| p.health.dead_or_dying())
            || self.screen == Screen::Dead
        {
            return false;
        }

        // Replace vanilla's `hand_geometry` vertices with HMI's first-person overhaul.
        out.clear();

        let to_world = self.sway.to_world(partial, &self.view);
        let eye = self.eye_position().unwrap_or_default();
        let raw_light = self.world.light(
            eye[0].floor() as i32,
            eye[1].floor() as i32,
            eye[2].floor() as i32,
        );
        let base_sky = u32::from(raw_light >> 4);
        let base_block = u32::from(raw_light & 15);

        let inspect_down = with_state(|s| s.inspect_down);
        let breaking = self.is_hmi_breaking_block();
        let input = self.build_frame_input(partial, inspect_down, breaking);
        let items = self.visible_hand_items();
        let main_flags = self.classify_stack(items[0].as_ref(), partial);
        let off_flags = self.classify_stack(items[1].as_ref(), partial);
        let mut punchy_snap = self.to_punchy_snapshot(&input, &main_flags, &off_flags);
        let punchy_cfg = to_punchy_settings(&cfg);
        let used_hand = self.used_hand();

        for (i, (hand, item_opt)) in Hand::BOTH.into_iter().zip(items.iter()).enumerate() {
            let main_hand = hand == Hand::Main;
            let left = self.settings.main_hand_left != (hand == Hand::Off);
            let right_arm = !left;
            let l = if right_arm { 1.0_f32 } else { -1.0_f32 };

            let (this_flags, other_flags) = if main_hand {
                (&main_flags, &off_flags)
            } else {
                (&off_flags, &main_flags)
            };

            let eval = with_state(|s| {
                if cfg.punchy_mode {
                    punchy_snap.main_should_translate =
                        main_flags.should_translate_item(&s.hmi.overrides);
                    punchy_snap.off_should_translate =
                        off_flags.should_translate_item(&s.hmi.overrides);
                    punchy_snap.main_render_as_block =
                        cfg.block_render_3d && main_flags.should_render_as_block(&s.hmi.overrides);
                    punchy_snap.off_render_as_block =
                        cfg.block_render_3d && off_flags.should_render_as_block(&s.hmi.overrides);
                    punchy_snap.main_apply_block_rot =
                        main_flags.should_apply_block_rotation(&s.hmi.overrides);
                    punchy_snap.off_apply_block_rot =
                        off_flags.should_apply_block_rotation(&s.hmi.overrides);
                    let p_out = s.punchy.evaluate_hand(
                        main_hand,
                        right_arm,
                        &this_flags.id,
                        to_punchy_use_kind(other_flags.use_kind),
                        partial,
                        &punchy_snap,
                        &punchy_cfg,
                    );
                    HandEvaluation {
                        arm_pose: Mat4f(p_out.arm_pose),
                        item_pose: Mat4f(p_out.item_pose),
                        render_as_3d_block: cfg.block_render_3d
                            && this_flags.should_render_as_block(&s.hmi.overrides),
                        render_arm: p_out.render_arm,
                        effective_empty: p_out.effective_empty,
                        animator: ModelPartAnimator::default(),
                    }
                } else {
                    s.hmi.evaluate_hand(
                        main_hand,
                        right_arm,
                        this_flags,
                        other_flags,
                        partial,
                        &input,
                        &cfg,
                    )
                }
            });

            // Combined block emission light (HeldItemRendererMixin line 482)
            let emission =
                if let Some(state_id) = self.pack.assets.registry.default_state(&this_flags.id) {
                    u32::from(self.res.facts().get(state_id).emission)
                } else if hmi::hand_light_for_item(&this_flags.id).is_some() {
                    14
                } else {
                    0
                };
            let eff_block = base_block.max(emission).min(15);
            let combined_raw = ((base_sky as u8) << 4) | (eff_block as u8);
            let packed_light = vertex_light(combined_raw);

            // 1. Render the player arm (`scenePoseMain` + `mainHandPose` + `player_arm_pose(left, 0, 0)`)
            // In HMI 5.1.1, the player arm is ALWAYS rendered gripping the held item (or empty hand),
            // unless the player has Invisibility active.
            if !self.own_invisible() && eval.render_arm {
                let arm_world = to_world
                    * to_glam(eval.arm_pose)
                    * first_person::player_arm_pose(left, 0.0, 0.0);
                self.first_person_arm(left, arm_world, packed_light, 0.0, out);
            }

            // 2. Render the held item, 3D block, or map if non-empty
            if eval.effective_empty {
                continue;
            }
            let Some(stack) = item_opt.as_ref() else {
                continue;
            };

            let item_view_mat = to_glam(eval.item_pose);

            if eval.render_as_3d_block
                && let Some(mut state_id) = self.pack.assets.registry.default_state(&stack.item)
            {
                // HeldItemRendererMixin lines 500-584: 3D Block in hand
                let mut block_mat = item_view_mat
                    * glam::Mat4::from_translation(glam::Vec3::new(0.22 * l, 0.25, 0.2));
                let s_name = this_flags.short_name();
                if s_name.contains("torch") || this_flags.is_lantern() || s_name == "frogspawn" {
                    block_mat = block_mat
                        * glam::Mat4::from_translation(glam::Vec3::new(-0.05 * l, 0.0, 0.0))
                        * glam::Mat4::from_scale(glam::Vec3::splat(1.75));
                } else {
                    block_mat = block_mat
                        * glam::Mat4::from_translation(glam::Vec3::new(-0.25 * l, -0.05, 0.0));
                }
                if !right_arm {
                    block_mat =
                        block_mat * glam::Mat4::from_translation(glam::Vec3::new(-0.3, 0.0, 0.0));
                }
                block_mat = block_mat
                    * glam::Mat4::from_scale(glam::Vec3::splat(0.3))
                    * glam::Mat4::from_translation(glam::Vec3::new(-0.9 * l, -0.45, -0.7));

                let world_block_mat = to_world * block_mat;

                // HeldItemRendererMixin lines 544-557: Bell renders bell block entity + SINGLE_WALL frame
                if this_flags.is_bell() {
                    if let Some(wall_id) =
                        self.state_with_prop_opt(state_id, "attachment", "single_wall")
                    {
                        state_id = wall_id;
                    }
                    self.special_block_model(state_id, world_block_mat, combined_raw, out);
                    self.block_model_vertices(
                        state_id,
                        42,
                        world_block_mat,
                        packed_light,
                        true,
                        out,
                    );
                } else {
                    // HeldItemRendererMixin lines 521-523: Stairs face north in HMI (`HORIZONTAL_FACING = NORTH`)
                    if s_name.ends_with("_stairs")
                        && let Some(north_id) =
                            self.state_with_prop_opt(state_id, "facing", "north")
                    {
                        state_id = north_id;
                    }

                    // HeldItemRendererMixin lines 559-572: Double-tall doors render upper half at +1.0 Y
                    if this_flags.is_door()
                        && let Some(upper_id) = self.state_with_prop_opt(state_id, "half", "upper")
                    {
                        let upper_mat = block_mat
                            * glam::Mat4::from_translation(glam::Vec3::new(0.0, 1.0, 0.0));
                        self.block_model_vertices(
                            upper_id,
                            42,
                            to_world * upper_mat,
                            packed_light,
                            true,
                            out,
                        );
                    }

                    let before_block_verts = out.len();
                    self.block_model_vertices(
                        state_id,
                        42,
                        world_block_mat,
                        packed_light,
                        true,
                        out,
                    );

                    // BlockRenderManagerMixin.java line 69:
                    // `LoadedBlockEntityModels.renderByBlock(blockState.getBlock(), ItemDisplayContext.NONE, poseStack, ...)`
                    // Renders 3D block-entity models (`chest`, `trapped_chest`, `ender_chest`, `copper_chest`,
                    // `shulker_box`, `conduit`, `decorated_pot`, etc.) directly in `[0, 1]^3` block space.
                    let owner = self.player_owner(Some(stack));
                    let special_state =
                        self.resolve_item(stack, DisplayContext::None, Some(&owner), 0);
                    let lights = diffuse_lights(self.dim == Dim::Nether);
                    for layer in &special_state.layers {
                        if let LayerGeometry::Special { model, argument } = &layer.geometry {
                            let mut sink = WorldSink {
                                out,
                                light: packed_light,
                                lights: Some(lights),
                                glint: self.glint(),
                                tier: 0,
                            };
                            self.pack.item_renderer.submit_special(
                                model,
                                argument,
                                layer.foil != FoilType::None,
                                world_block_mat,
                                &self.gui.atlas.sprites,
                                &self.item_host(),
                                &mut sink,
                            );
                        }
                    }

                    if out.len() == before_block_verts {
                        self.special_block_model(state_id, world_block_mat, combined_raw, out);
                    }
                }

                let mut particle_mat = block_mat;
                if !right_arm {
                    particle_mat =
                        particle_mat * glam::Mat4::from_translation(glam::Vec3::new(1.0, 0.0, 0.0));
                }
                self.emit_hmi_particles(
                    main_hand,
                    ParticleSpace::Item,
                    to_world,
                    particle_mat,
                    packed_light,
                    out,
                );
            } else if maps::map_id(stack).is_some() {
                // HeldItemRendererMixin lines 607-613: Filled Map in hand
                let map_mat = item_view_mat
                    * glam::Mat4::from_translation(glam::Vec3::new(-0.05 * l, 0.2, 0.1))
                    * glam::Mat4::from_rotation_y((-12.0 * l).to_radians());
                let world_map = to_world * map_mat;
                with_state(|s| {
                    if let Some((_, ref cached)) = s.cached_maps[i] {
                        for v in cached {
                            let mut tv = *v;
                            tv.pos = world_map
                                .transform_point3(glam::Vec3::from_array(v.pos))
                                .to_array();
                            tv.light = packed_light;
                            out.push(tv);
                        }
                    }
                });
            } else {
                // Standard / Special Item with HMI `item_model.lua` per-quad animations
                let mut owner = self.player_owner(Some(stack));
                owner.using_this_item &= used_hand == Some(hand);
                if hand == Hand::Off {
                    owner.is_selected = false;
                    owner.is_carried = false;
                }
                owner.fishing_cast_with_this_item =
                    self.main_hand_rod() && self.cast_rod() == Some(stack);

                // HeldItemRendererMixin.java lines 585 & 673-702:
                // For `UseAction.BLOCK` (shield), `UseAction.BRUSH` (brush), and `UseAction.SPEAR` (spear),
                // HMI passes a cloned `new ItemStack(...)` (`renderStack`) to `renderItem`, which causes
                // vanilla's `UsingItemProperty` (`entity.getActiveItem() == stack`) to evaluate to `false`
                // so `items/shield.json` keeps the base `minecraft:item/shield` model while HMI's own
                // `hand_pose.lua` (`shieldM` / `shieldO`) animates the blocking pose.
                if matches!(
                    this_flags.use_kind,
                    UseKind::Block | UseKind::Brush | UseKind::Spear
                ) {
                    owner.using_this_item = false;
                }

                // Override bow pull duration when HMI smooth bow pull is active
                // (`item_pose.lua` lines 968-974: `usingItem:put("minecraft:bow", bc >= 0.1)`
                // and `useDuration:put("minecraft:bow", Easings:cubicEase(bc) * 20)`).
                if this_flags.use_kind == UseKind::Bow {
                    let bc = if main_hand {
                        with_state(|s| hmi::easings::ease_out_back(s.hmi.bow_count_sec))
                    } else {
                        with_state(|s| hmi::easings::ease_out_back(s.hmi.bow_count_sec_o))
                    };
                    if bc < 0.1 {
                        owner.using_this_item = false;
                    } else {
                        owner.using_this_item = true;
                        let pull_ticks =
                            (hmi::easings::cubic_ease(bc).clamp(0.0, 1.0) * 20.0).round() as i32;
                        owner.use_duration = 72_000;
                        owner.use_item_remaining_ticks = 72_000 - pull_ticks;
                    }
                }

                // HeldItemRendererMixin.java lines 641 & 702:
                // `this.renderItem(player, renderStack, bl2 ? ItemDisplayContext.THIRD_PERSON_RIGHT_HAND : ItemDisplayContext.THIRD_PERSON_LEFT_HAND, ...)`
                // HMI renders all held items in third-person hand display contexts so items align
                // with the 3D player arm and HMI resourcepack 3D item models (buckets, flower baskets, bows, tools).
                let (context, seed) = if left {
                    (DisplayContext::ThirdPersonLeftHand, 1)
                } else {
                    (DisplayContext::ThirdPersonRightHand, 2)
                };
                let state = self.resolve_item(stack, context, Some(&owner), seed);
                let world_pose = to_world * item_view_mat;
                let jacaranda_styled = self.jacaranda_item(
                    stack,
                    &state,
                    world_pose,
                    packed_light,
                    crate::game::jacaranda::mc::item_hook::Placement::from_where(
                        crate::game::jacaranda::core::fx::Where::FirstPerson,
                    )
                    .with_seed(seed),
                );
                let before_item = out.len();
                self.submit_item_hmi(&state, world_pose, packed_light, &eval.animator, out);
                let after_item = out.len();

                if !jacaranda_styled
                    && this_flags.is_enchanted_tool()
                    && cfg.enchanted_outlines
                    && after_item > before_item
                {
                    let quad_count = (after_item - before_item) / 4;
                    out.reserve(after_item - before_item);
                    for q in 0..quad_count {
                        let base = before_item + q * 4;
                        let p0 = glam::Vec3::from_array(out[base].pos);
                        let p1 = glam::Vec3::from_array(out[base + 1].pos);
                        let p2 = glam::Vec3::from_array(out[base + 2].pos);
                        let p3 = glam::Vec3::from_array(out[base + 3].pos);
                        let center = (p0 + p1 + p2 + p3) * 0.25;
                        let normal = (p1 - p0).cross(p2 - p0).normalize_or_zero();
                        let outline_color = 0x90_FF_50_B8;
                        let outline_light = vertex_light(0xFF);
                        for idx in 0..4 {
                            let mut v = out[base + idx];
                            let p = glam::Vec3::from_array(v.pos);
                            let outward = p - center;
                            let dilated = p + outward * 0.06 + normal * 0.002;
                            v.pos = dilated.to_array();
                            v.color = outline_color;
                            v.light = outline_light;
                            v.layer = crate::gfx::TRANSLUCENT_ITEM_OVERLAY;
                            v.normal = [0, 0, 0, 0];
                            out.push(v);
                        }
                    }
                }

                self.emit_hmi_particles(
                    main_hand,
                    ParticleSpace::Item,
                    to_world,
                    item_view_mat,
                    packed_light,
                    out,
                );
            }

            // 3. Emit SCREEN-space particles (petal/firefly bursts) for this hand
            self.emit_hmi_particles(
                main_hand,
                ParticleSpace::Screen,
                to_world,
                glam::Mat4::IDENTITY,
                packed_light,
                out,
            );
        }
        true
    }

    fn state_with_prop_opt(
        &self,
        state: horizon_world::registry::BlockStateId,
        key: &'static str,
        val: &'static str,
    ) -> Option<horizon_world::registry::BlockStateId> {
        if let Some(cached) =
            with_state(|s| s.cached_prop_states.get(&(state.0, key, val)).copied())
        {
            return cached;
        }
        let reg = self.pack.assets.registry;
        let mut s = reg.state(state)?.clone();
        s.properties.insert(key.to_owned(), val.to_owned());
        let res = reg.id(&s);
        with_state(|st| {
            st.cached_prop_states.insert((state.0, key, val), res);
        });
        res
    }

    fn submit_item_hmi(
        &self,
        state: &ItemRenderState,
        pose: glam::Mat4,
        light: u32,
        animator: &ModelPartAnimator,
        out: &mut Vec<Vertex>,
    ) {
        if animator.is_empty() {
            self.submit_item_world(state, pose, light, out);
            return;
        }
        let lights = diffuse_lights(self.dim == Dim::Nether);
        let first_layer_mat = state
            .layers
            .first()
            .map_or(glam::Mat4::IDENTITY, |l| l.matrix);
        let layer_pose = pose * first_layer_mat;
        let layer_pose_inv = if layer_pose.determinant().abs() > 1e-6 {
            layer_pose.inverse()
        } else {
            glam::Mat4::IDENTITY
        };
        let mut sink = HmiAnimatedSink {
            world: WorldSink {
                out,
                light,
                lights: Some(lights),
                glint: self.glint(),
                tier: 0,
            },
            animator,
            layer_pose,
            layer_pose_inv,
            quad_index: 0,
        };
        state.submit(
            &self.pack.item_renderer,
            &self.gui.atlas.sprites,
            &self.item_host(),
            pose,
            &mut sink,
        );
    }

    fn emit_hmi_particles(
        &self,
        main_hand: bool,
        space: ParticleSpace,
        to_world: glam::Mat4,
        view_space_parent: glam::Mat4,
        packed_light: u32,
        out: &mut Vec<Vertex>,
    ) {
        let sprites = &self.gui.atlas.sprites;
        with_state(|s| {
            for p in &s.hmi.particles {
                if p.dead || p.main_hand != main_hand || p.space != space {
                    continue;
                }
                let Some(rect) = sprites.get(p.sprite).copied() else {
                    continue;
                };
                let local = view_space_parent
                    * glam::Mat4::from_translation(glam::Vec3::new(p.x, p.y, p.z))
                    * glam::Mat4::from_scale(glam::Vec3::splat(p.scale));
                let (scale_vec, _, center_view) = local.to_scale_rotation_translation();
                let half = match p.blend {
                    ParticleBlend::Additive => 0.12 * scale_vec.x.abs(),
                    ParticleBlend::Translucent => 0.14 * scale_vec.x.abs(),
                };
                let a_byte = match p.blend {
                    ParticleBlend::Additive => ((p.alpha * 0.35).clamp(0.0, 255.0) as u32) & 0xFF,
                    ParticleBlend::Translucent => (p.alpha.clamp(0.0, 255.0) as u32) & 0xFF,
                };
                let r = (p.tint_rgb >> 16) & 0xFF;
                let g = (p.tint_rgb >> 8) & 0xFF;
                let b = p.tint_rgb & 0xFF;
                let color = (a_byte << 24) | (b << 16) | (g << 8) | r;
                let light = if p.blend == ParticleBlend::Additive || p.sprite == "particle/firefly"
                {
                    vertex_light(0xFF)
                } else {
                    packed_light
                };
                let corners = [
                    ([half, half, 0.0], [rect.u1, rect.v0]),
                    ([-half, half, 0.0], [rect.u0, rect.v0]),
                    ([-half, -half, 0.0], [rect.u0, rect.v1]),
                    ([half, -half, 0.0], [rect.u1, rect.v1]),
                ];
                for (offset, uv) in corners {
                    let pos_view = center_view + glam::Vec3::from_array(offset);
                    let pos_world = to_world.transform_point3(pos_view).to_array();
                    out.push(Vertex {
                        normal: [0, 0, 127, 0],
                        pos: pos_world,
                        uv,
                        layer: crate::gfx::TRANSLUCENT_ITEM_OVERLAY,
                        color,
                        light,
                        glint_uv: [0.0, 0.0],
                    });
                }
            }
        });
    }

    /// `native_camera_shake`: applies HMI camera pitch/roll/offset feedback during eating, drinking, walking, and landing.
    pub(crate) fn holdmyitems_shake(&self, _partial: f32, shake: &mut NativeShake) {
        if !enabled(self) || !self.native_playing() {
            return;
        }
        let Some(cfg) = active_config(self) else {
            return;
        };
        let punchy_cfg = to_punchy_settings(&cfg);
        let (pitch, yaw, roll, offset) = with_state(|s| {
            if cfg.punchy_mode {
                s.punchy.camera_shake(&punchy_cfg)
            } else {
                s.hmi.camera_shake(&cfg)
            }
        });
        shake.pitch += pitch;
        shake.yaw += yaw;
        shake.roll += roll;
        shake.offset[0] += offset[0];
        shake.offset[1] += offset[1];
        shake.offset[2] += offset[2];
    }

    /// `native_visuals`: emits dynamic camera-local colored light when holding a light source.
    pub(crate) fn holdmyitems_visuals(&self, lights: &mut Vec<NativeColoredLight>) {
        if !enabled(self) {
            return;
        }
        let Some(_cfg) = active_config(self).filter(|c| c.dynamic_lights) else {
            return;
        };
        let Some(eye) = self.eye_position() else {
            return;
        };
        let main_light = self.held().and_then(|s| hmi::hand_light_for_item(&s.item));
        let off_light = self
            .offhand
            .as_ref()
            .and_then(|s| hmi::hand_light_for_item(&s.item));
        if let Some((rgb, radius, intensity)) = main_light.or(off_light) {
            lights.push(NativeColoredLight::new(eye, rgb, radius, intensity));
        }
    }

    #[inline]
    fn punchy_panel_box(row_count: usize) -> (f32, f32, f32, f32) {
        let x = 14.0_f32;
        let y = 14.0_f32;
        let w = 296.0_f32;
        let h = 58.0 + (row_count as f32) * 15.0 + 18.0;
        (x, y, w, h)
    }

    #[inline]
    fn point_in_rect(cx: f32, cy: f32, r: [f32; 4]) -> bool {
        cx >= r[0] && cx <= r[0] + r[2] && cy >= r[1] && cy <= r[1] + r[3]
    }

    #[inline]
    pub(crate) fn holdmyitems_overlay_open(&self) -> bool {
        enabled(self) && with_state(|s| s.punchy.ui_open)
    }

    pub(crate) fn holdmyitems_consume_escape(&mut self) -> bool {
        with_state(|s| std::mem::take(&mut s.overlay_closed_esc))
    }

    pub(crate) fn holdmyitems_options_key(&mut self, key: winit::keyboard::KeyCode) -> bool {
        if !enabled(self) {
            return false;
        }
        let Some(name) = horizon_client::keybinds::key_name(key) else {
            return false;
        };
        let menu_key = self.punchy_menu_key_name();
        let was_open = with_state(|s| s.punchy.ui_open);
        if name == menu_key {
            self.holdmyitems_key(name, true);
            return true;
        }
        if !was_open {
            return false;
        }
        let lower = name.to_ascii_lowercase();
        let short = lower.strip_prefix("key.keyboard.").unwrap_or(&lower);
        if matches!(
            short,
            "escape"
                | "tab"
                | "up"
                | "down"
                | "left"
                | "right"
                | "w"
                | "s"
                | "a"
                | "d"
                | "enter"
                | "keypad.enter"
                | "space"
        ) {
            self.holdmyitems_key(name, true);
            return true;
        }
        false
    }

    pub(crate) fn holdmyitems_overlay_mouse(
        &mut self,
        button: winit::event::MouseButton,
        pressed: bool,
    ) -> bool {
        if !pressed || button != winit::event::MouseButton::Left || !self.holdmyitems_overlay_open()
        {
            return false;
        }
        let Some(mut cfg) = active_config(self) else {
            return false;
        };
        let [cx, cy] = self.cursor();
        let (tab, row_count) = with_state(|s| {
            let tab = s.punchy.ui_tab.min(3);
            (tab, punchy_ui_rows(&cfg, tab).len())
        });
        let (ox, oy, ow, oh) = Self::punchy_panel_box(row_count);
        if !Self::point_in_rect(cx, cy, [ox, oy, ow, oh]) {
            return false;
        }

        let close_rect = [ox + ow - 22.0, oy + 3.0, 16.0, 13.0];
        if Self::point_in_rect(cx, cy, close_rect) {
            with_state(|s| {
                s.punchy.ui_open = false;
                s.overlay_closed_esc = false;
            });
            if self.screen == Screen::Playing && self.focused && !self.pause {
                self.capture(true);
            }
            return true;
        }

        let mut save_cfg = false;
        let tab_y = oy + 33.0;
        for idx in 0..hmi::PUNCHY_TAB_NAMES.len() {
            let tr = [ox + 6.0 + (idx as f32) * 71.0, tab_y, 68.0, 14.0];
            if Self::point_in_rect(cx, cy, tr) {
                with_state(|s| {
                    s.punchy.ui_tab = idx;
                    s.punchy.ui_cursor = 0;
                });
                cfg.punchy_ui_tab = idx;
                save_cfg = true;
                break;
            }
        }

        if !save_cfg {
            let rows = punchy_ui_rows(&cfg, tab);
            let rows_y = oy + 55.0;
            for (idx, (_label, pill, _col)) in rows.iter().enumerate() {
                let rr = [ox + 6.0, rows_y + (idx as f32) * 15.0, ow - 12.0, 14.0];
                if Self::point_in_rect(cx, cy, rr) {
                    let dir = if pill.contains('<') && cx < ox + 232.0 {
                        -1
                    } else {
                        1
                    };
                    with_state(|s| {
                        s.punchy.ui_cursor = idx;
                    });
                    save_cfg = punchy_ui_activate(&mut cfg, tab, idx, dir);
                    break;
                }
            }
        }

        if save_cfg {
            self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &cfg.to_json());
            apply_config(Ok(cfg));
        }
        true
    }

    /// `native_key`: tracks Inspect (`key.holdmyitems.inspect`, C) and Punchy! Custom UI (`P`, arrows, Tab, Enter).
    pub(crate) fn holdmyitems_key(&mut self, key: &str, pressed: bool) {
        if !enabled(self) {
            with_state(|s| {
                s.inspect_down = false;
                s.punchy.ui_open = false;
                s.overlay_closed_esc = false;
            });
            return;
        }
        if key == self.inspect_key_name() {
            with_state(|s| s.inspect_down = pressed && self.native_playing());
        }
        if !pressed {
            return;
        }
        if key == self.punchy_menu_key_name() {
            let now_open = with_state(|s| {
                ensure_punchy_loaded(self, s);
                s.punchy.ui_open = !s.punchy.ui_open;
                s.overlay_closed_esc = false;
                s.punchy.ui_open
            });
            if self.screen == Screen::Playing {
                if now_open {
                    self.capture(false);
                } else if self.focused && !self.pause {
                    self.capture(true);
                }
            }
            return;
        }
        let ui_open = with_state(|s| s.punchy.ui_open);
        if !ui_open {
            return;
        }
        let lower = key.to_ascii_lowercase();
        let short = lower.strip_prefix("key.keyboard.").unwrap_or(&lower);
        let Some(mut cfg) = active_config(self) else {
            return;
        };
        let mut save_cfg = false;
        let mut closed_via_esc = false;
        with_state(|s| {
            let tab = s.punchy.ui_tab.min(3);
            let row_count = punchy_ui_rows(&cfg, tab).len().max(1);
            match short {
                "escape" => {
                    s.punchy.ui_open = false;
                    s.overlay_closed_esc = true;
                    closed_via_esc = true;
                }
                "tab" => {
                    let next_tab = (tab + 1) % 4;
                    s.punchy.ui_tab = next_tab;
                    s.punchy.ui_cursor = 0;
                    cfg.punchy_ui_tab = next_tab;
                    save_cfg = true;
                }
                "up" | "w" => {
                    s.punchy.ui_cursor = if s.punchy.ui_cursor == 0 {
                        row_count - 1
                    } else {
                        s.punchy.ui_cursor - 1
                    };
                }
                "down" | "s" => {
                    s.punchy.ui_cursor = (s.punchy.ui_cursor + 1) % row_count;
                }
                "left" | "a" => {
                    save_cfg = punchy_ui_activate(&mut cfg, tab, s.punchy.ui_cursor, -1);
                }
                "right" | "d" | "enter" | "keypad.enter" | "space" => {
                    save_cfg = punchy_ui_activate(&mut cfg, tab, s.punchy.ui_cursor, 1);
                }
                _ => {}
            }
        });
        if closed_via_esc && self.screen == Screen::Playing && self.focused && !self.pause {
            self.capture(true);
        }
        if save_cfg {
            self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &cfg.to_json());
            apply_config(Ok(cfg));
        }
    }

    /// `native_hud`: draws queued HMI debug lines during in-game HUD pass.
    pub(crate) fn holdmyitems_hud(&mut self, batch: &mut HudBatch) {
        if !enabled(self) {
            return;
        }
        let lines = with_state(|s| std::mem::take(&mut s.hmi.debug_lines));
        let mut y = 10.0_f32;
        for line in &lines {
            self.native_text(batch, line, [10.0, y], 0xFFFFFF, true);
            y += 10.0;
        }
    }

    /// Draws the Punchy! x Hold My Items overlay over any active screen (`Playing`, `Options`, `Paused`)
    /// with clickable tabs, row toggles/steppers, and `[X]` close button.
    pub(crate) fn holdmyitems_overlay_draw(&mut self, batch: &mut HudBatch) {
        if !self.holdmyitems_overlay_open() {
            return;
        }
        let Some(cfg) = active_config(self) else {
            return;
        };
        let (tab, cursor, clip_label, clip_count) = with_state(|s| {
            ensure_punchy_loaded(self, s);
            (
                s.punchy.ui_tab.min(3),
                s.punchy.ui_cursor,
                s.punchy.active_clip_label(),
                s.punchy.clips.len(),
            )
        });
        let rows = punchy_ui_rows(&cfg, tab);
        let (ox, oy, ow, oh) = Self::punchy_panel_box(rows.len());
        let [cx, cy] = self.cursor();

        let bg = if cfg.punchy_custom_ui {
            0xDD11141C
        } else {
            0xBB101014
        };
        let header_bg = if cfg.punchy_custom_ui {
            0xEE1D2230
        } else {
            0xCC181820
        };
        let border = if cfg.punchy_custom_ui {
            0xFFF2B01E
        } else {
            0xFF8892A4
        };
        let gold = 0xFFF2B01E_u32;
        let gold_soft = 0xFFFFE8A3_u32;
        let muted = 0xFFB8C0CE_u32;

        // Backdrop & 1px frame
        self.native_fill(batch, [ox, oy, ow, oh], bg);
        self.native_fill(batch, [ox, oy, ow, 18.0], header_bg);
        self.native_fill(batch, [ox, oy, ow, 1.0], border);
        self.native_fill(batch, [ox, oy + oh - 1.0, ow, 1.0], border);
        self.native_fill(batch, [ox, oy, 1.0, oh], border);
        self.native_fill(batch, [ox + ow - 1.0, oy, 1.0, oh], border);

        self.native_text(
            batch,
            "PUNCHY! x HOLD MY ITEMS",
            [ox + 8.0, oy + 5.0],
            gold,
            true,
        );
        let close_rect = [ox + ow - 22.0, oy + 3.0, 16.0, 13.0];
        let close_hover = Self::point_in_rect(cx, cy, close_rect);
        self.native_fill(
            batch,
            close_rect,
            if close_hover { 0xFFAA2E28 } else { 0xFF4A2024 },
        );
        self.native_text(
            batch,
            "X",
            [close_rect[0] + 5.0, close_rect[1] + 3.0],
            0xFFFFFFFF,
            true,
        );

        let mode_text = if cfg.punchy_mode {
            format!("Engine: PUNCHY! FPA ({clip_count} clips)  |  {clip_label}")
        } else {
            "Engine: HOLD MY ITEMS 5.2.3 (Classic)".to_owned()
        };
        self.native_text(
            batch,
            &mode_text,
            [ox + 8.0, oy + 21.0],
            if cfg.punchy_mode {
                gold_soft
            } else {
                0xFF55FFFF
            },
            true,
        );

        let tab_y = oy + 33.0;
        for (idx, name) in hmi::PUNCHY_TAB_NAMES.iter().enumerate() {
            let tr = [ox + 6.0 + (idx as f32) * 71.0, tab_y, 68.0, 14.0];
            let active = idx == tab;
            let hovered = Self::point_in_rect(cx, cy, tr);
            let tbg = if active {
                0xEE4A3918
            } else if hovered {
                0xEE2B3142
            } else {
                0xEE1B1E28
            };
            self.native_fill(batch, tr, tbg);
            if active {
                self.native_fill(batch, [tr[0], tr[1] + tr[3] - 1.0, tr[2], 1.0], gold);
            }
            self.native_text(
                batch,
                name,
                [tr[0] + 8.0, tr[1] + 3.0],
                if active { gold } else { 0xFFD8DEE9 },
                true,
            );
        }

        self.native_fill(batch, [ox + 6.0, oy + 50.0, ow - 12.0, 1.0], 0x66FFFFFF);

        let active_cursor = cursor.min(rows.len().saturating_sub(1));
        let rows_y = oy + 55.0;
        for (idx, (label, pill, pill_color)) in rows.iter().enumerate() {
            let rr = [ox + 6.0, rows_y + (idx as f32) * 15.0, ow - 12.0, 14.0];
            let hovered = Self::point_in_rect(cx, cy, rr);
            let selected = idx == active_cursor || hovered;
            if selected {
                self.native_fill(batch, rr, if hovered { 0xBB343B4E } else { 0x88262B38 });
            }
            self.native_text(
                batch,
                label,
                [rr[0] + 4.0, rr[1] + 3.0],
                if selected { gold_soft } else { 0xFFFFFFFF },
                true,
            );
            self.native_text(
                batch,
                pill,
                [ox + 202.0, rr[1] + 3.0],
                0xFF000000 | *pill_color,
                true,
            );
        }

        let footer_y = rows_y + (rows.len() as f32) * 15.0 + 4.0;
        self.native_fill(
            batch,
            [ox + 6.0, footer_y - 2.0, ow - 12.0, 1.0],
            0x44FFFFFF,
        );
        self.native_text(
            batch,
            "Click/Tap or Tab/Arrows  |  P / Esc / X: Close",
            [ox + 8.0, footer_y + 2.0],
            muted,
            true,
        );
    }

    /// `native_command`: handles `/hmi` and `/holdmyitems` commands.
    pub(crate) fn holdmyitems_command(&mut self, command: &str, ran: &mut bool) {
        if *ran {
            return;
        }
        let mut parts = command.split_whitespace();
        let Some(cmd) = parts.next() else {
            return;
        };
        if cmd != hmi::COMMAND_HMI && cmd != hmi::COMMAND_HOLDMYITEMS {
            return;
        }
        *ran = true;
        let sub = parts.next().unwrap_or("status");
        match sub {
            "reload" => {
                with_state(|s| {
                    s.scripts_loaded = false;
                    s.punchy_loaded = false;
                    s.punchy.reset_assets();
                    s.punchy_catalog.clear();
                });
                let fresh = read_config(self);
                apply_config(fresh);
                self.native_chat(
                    "§a[Hold My Items] Reloaded config.json, Lua overrides, and Punchy! assets.",
                );
            }
            "punchy" => {
                let mut cfg = active_config(self).unwrap_or_default();
                match parts.next() {
                    Some("on" | "true" | "1") => cfg.punchy_mode = true,
                    Some("off" | "false" | "0") => cfg.punchy_mode = false,
                    Some("speed") => {
                        if let Some(spd) = parts.next().and_then(|v| v.parse::<f32>().ok()) {
                            cfg.punchy_anim_speed = spd.clamp(0.5, 7.0);
                        } else {
                            self.native_chat("§cUsage: /hmi punchy speed <0.5..7.0>");
                            return;
                        }
                    }
                    _ => cfg.punchy_mode = !cfg.punchy_mode,
                }
                self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &cfg.to_json());
                apply_config(Ok(cfg.clone()));
                let clip_count = with_state(|s| {
                    ensure_punchy_loaded(self, s);
                    s.punchy.clips.len()
                });
                self.native_chat(&format!(
                    "§6[Hold My Items] Punchy! FPA Mode toggled {} §7(speed {:.2}x, {} clips loaded).",
                    if cfg.punchy_mode { "ON" } else { "OFF" },
                    cfg.punchy_anim_speed,
                    clip_count,
                ));
            }
            "ui" => {
                let open = with_state(|s| {
                    ensure_punchy_loaded(self, s);
                    s.punchy.ui_open = !s.punchy.ui_open;
                    s.overlay_closed_esc = false;
                    s.punchy.ui_open
                });
                if self.screen == Screen::Playing {
                    if open {
                        self.capture(false);
                    } else if self.focused && !self.pause {
                        self.capture(true);
                    }
                }
                self.native_chat(&format!(
                    "§6[Punchy! UI] Custom HUD overlay toggled {}.",
                    if open { "ON" } else { "OFF" }
                ));
            }
            "config" | "screen" | "settings" => {
                let parent = if self.player.is_some() {
                    Screen::Playing
                } else {
                    self.screen
                };
                self.open_holdmyitems(parent);
            }
            "anim" => {
                let sub2 = parts.next().unwrap_or("stats");
                let main_hand_right = !self.settings.main_hand_left;
                match sub2 {
                    "list" => {
                        let filter = parts.next().unwrap_or("").to_ascii_lowercase();
                        let matches: Vec<String> = with_state(|s| {
                            ensure_punchy_loaded(self, s);
                            s.punchy_catalog
                                .clips
                                .keys()
                                .filter(|k| {
                                    filter.is_empty() || k.to_ascii_lowercase().contains(&filter)
                                })
                                .take(15)
                                .cloned()
                                .collect()
                        });
                        if matches.is_empty() {
                            self.native_chat(
                                "§c[Punchy Loader] No animations matched that filter.",
                            );
                        } else {
                            self.native_chat(&format!(
                                "§6[Punchy Loader] Clips: §f{}",
                                matches.join(", ")
                            ));
                        }
                    }
                    "info" => {
                        let Some(clip_name) = parts.next() else {
                            self.native_chat("§cUsage: /hmi anim info <clip_name>");
                            return;
                        };
                        let desc = with_state(|s| {
                            ensure_punchy_loaded(self, s);
                            s.punchy_catalog.describe_clip(clip_name)
                        });
                        match desc {
                            Some(txt) => self.native_chat(&format!("§6[Punchy Loader] §f{txt}")),
                            None => self.native_chat(&format!(
                                "§c[Punchy Loader] Unknown clip '{clip_name}'."
                            )),
                        }
                    }
                    "play" => {
                        let Some(clip_name) = parts.next() else {
                            self.native_chat(
                                "§cUsage: /hmi anim play <clip_name> [main|off] [loop]",
                            );
                            return;
                        };
                        let arg2 = parts.next().unwrap_or("main");
                        let arg3 = parts.next().unwrap_or("");
                        let is_off =
                            arg2.eq_ignore_ascii_case("off") || arg3.eq_ignore_ascii_case("off");
                        let looping =
                            arg2.eq_ignore_ascii_case("loop") || arg3.eq_ignore_ascii_case("loop");
                        let ok = with_state(|s| {
                            ensure_punchy_loaded(self, s);
                            s.punchy
                                .play_clip_by_name(clip_name, !is_off, main_hand_right, looping)
                        });
                        if ok {
                            self.native_chat(&format!(
                                "§a[Punchy Loader] Playing '{clip_name}' on {} hand{}.",
                                if is_off { "OFF" } else { "MAIN" },
                                if looping { " (loop)" } else { "" }
                            ));
                        } else {
                            self.native_chat(&format!(
                                "§c[Punchy Loader] Clip '{clip_name}' not found."
                            ));
                        }
                    }
                    "stop" => {
                        with_state(|s| s.punchy.stop_all_clips(0.0));
                        self.native_chat("§e[Punchy Loader] Stopped all active clips.");
                    }
                    _ => {
                        let sum = with_state(|s| {
                            ensure_punchy_loaded(self, s);
                            s.punchy_catalog.summary()
                        });
                        self.native_chat(&format!(
                            "§6[Punchy Loader] §f{} clips §7| SplitHands: {} | DualHanded: {} | RightOnly: {} | LeftOnly: {} | CustomOverrides: {} | Sources: {} | Cmds: /hmi anim list [q], info <clip>, play <clip> [main|off] [loop], stop",
                            sum.total_clips,
                            sum.split_hands,
                            sum.dual_handed,
                            sum.right_only,
                            sum.left_only,
                            sum.custom_override_count,
                            sum.sources.join(", "),
                        ));
                    }
                }
            }
            "inspect" => {
                let now = with_state(|s| {
                    s.inspect_down = !s.inspect_down;
                    s.inspect_down
                });
                self.native_chat(&format!(
                    "§e[Hold My Items] Weapon inspection toggled {}.",
                    if now { "ON" } else { "OFF" }
                ));
            }
            "reset" => {
                let def = Config::default();
                self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &def.to_json());
                apply_config(Ok(def));
                self.native_chat("§a[Hold My Items] Reset settings to defaults.");
            }
            "speed" => {
                if let Some(ticks) = parts.next().and_then(|v| v.parse::<u32>().ok()) {
                    let mut cfg = active_config(self).unwrap_or_default();
                    cfg.swing_speed = ticks.clamp(4, 24);
                    self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &cfg.to_json());
                    apply_config(Ok(cfg.clone()));
                    self.native_chat(&format!(
                        "§a[Hold My Items] Set base swing speed to {} ticks.",
                        cfg.swing_speed
                    ));
                } else {
                    self.native_chat("§cUsage: /hmi speed <4..24>");
                }
            }
            "outline" => {
                let mut cfg = active_config(self).unwrap_or_default();
                cfg.enchanted_outlines = !cfg.enchanted_outlines;
                self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &cfg.to_json());
                apply_config(Ok(cfg.clone()));
                self.native_chat(&format!(
                    "§e[Hold My Items] Enchanted tool outlines toggled {}.",
                    if cfg.enchanted_outlines { "ON" } else { "OFF" }
                ));
            }
            "offset" => {
                let x = parts.next().and_then(|v| v.parse::<f32>().ok());
                let y = parts.next().and_then(|v| v.parse::<f32>().ok());
                let z = parts.next().and_then(|v| v.parse::<f32>().ok());
                if let (Some(x), Some(y), Some(z)) = (x, y, z) {
                    let mut cfg = active_config(self).unwrap_or_default();
                    cfg.x_offset = x.clamp(-0.5, 0.5);
                    cfg.y_offset = y.clamp(-0.5, 0.5);
                    cfg.z_offset = z.clamp(-0.5, 0.5);
                    self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &cfg.to_json());
                    apply_config(Ok(cfg.clone()));
                    self.native_chat(&format!(
                        "§a[Hold My Items] Set offset to X {:+.2} Y {:+.2} Z {:+.2}.",
                        cfg.x_offset, cfg.y_offset, cfg.z_offset
                    ));
                } else {
                    self.native_chat("§cUsage: /hmi offset <x> <y> <z>");
                }
            }
            _ => {
                let cfg = active_config(self).unwrap_or_default();
                self.native_chat(&format!(
                    "§b[Hold My Items 5.2.3] §6Mode: {} ({:.2}x) §7| 3D Blocks: {} | Lights: {} | Speed: {}t | Commands: /hmi punchy [on|off|speed], /hmi ui, /hmi anim [list|info|play|stop], /hmi reload, /hmi inspect, /hmi outline, /hmi speed <ticks>, /hmi offset <x> <y> <z>, /hmi reset",
                    if cfg.punchy_mode { "Punchy! FPA" } else { "HMI 5.2.3" },
                    cfg.punchy_anim_speed,
                    if cfg.block_render_3d { "ON" } else { "OFF" },
                    if cfg.dynamic_lights { "ON" } else { "OFF" },
                    cfg.swing_speed,
                ));
            }
        }
    }

    /// `native_mods`: lists Hold My Items 5.2.1 + Punchy! in `Options > Mods`.
    pub(crate) fn holdmyitems_mod_entry() -> NativeMod {
        NativeMod {
            id: hmi::ID.to_owned(),
            title: hmi::TITLE.to_owned(),
            description: hmi::DESCRIPTION.to_owned(),
            keys: vec![
                [
                    hmi::INSPECT_KEY.to_owned(),
                    hmi::INSPECT_KEY_LABEL.to_owned(),
                    hmi::INSPECT_KEY_DEFAULT.to_owned(),
                ],
                [
                    hmi::PUNCHY_MENU_KEY.to_owned(),
                    hmi::PUNCHY_MENU_KEY_LABEL.to_owned(),
                    hmi::PUNCHY_MENU_KEY_DEFAULT.to_owned(),
                ],
            ],
        }
    }

    /// Opens the in-world Punchy! HUD overlay, closing into `Screen::Playing` if in a world.
    pub(super) fn open_punchy_overlay(&mut self) {
        with_state(|s| {
            ensure_punchy_loaded(self, s);
            s.punchy.ui_open = true;
            s.overlay_closed_esc = false;
        });
        if self.player.is_some() {
            self.settings.save(&Self::options_path());
            self.pause = false;
            self.dragging = false;
            self.set_screen(Screen::Playing);
            self.capture(false);
        }
    }

    /// `native_settings`: returns button labels for `Options > Mods > Hold My Items`.
    #[allow(dead_code)]
    pub(crate) fn holdmyitems_settings(&self) -> Vec<String> {
        hmi::settings_labels(&loaded_config(self))
    }

    /// `native_settings_click`: toggles settings and writes `config.json`.
    #[allow(dead_code)]
    pub(crate) fn holdmyitems_settings_click(&mut self, button: usize) {
        match hmi::settings_click(&loaded_config(self), button) {
            Some(SettingsEffect::Save(cfg)) => {
                self.native_set_setting(hmi::ID, hmi::CONFIG_FILE, &cfg.to_json());
                with_state(|s| s.punchy.ui_tab = cfg.punchy_ui_tab.min(3));
                apply_config(Ok(cfg));
            }
            Some(SettingsEffect::Reload) => apply_config(read_config(self)),
            Some(SettingsEffect::ToggleUi) => self.open_punchy_overlay(),
            None => {}
        }
    }
}
