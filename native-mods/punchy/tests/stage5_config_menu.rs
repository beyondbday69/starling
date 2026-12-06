//! Stage 5 verification: the config model's parity with the Java
//! defaults (enumerated from `PunchyConfig.java`'s `Data`), the
//! JSON round-trip, the tuning parse from the shipped template,
//! the settings table's parity with `PunchySettings.java`, the
//! menu model built from config, and the config's wiring into the
//! engine (animation speed, boat flags, the resolver's tuning
//! step, triggerable definitions, the replay's custom path).

use horizon_mod_punchy::client::animation::item_animation_manager::ItemAnimationManager;
use horizon_mod_punchy::client::animation::punchy_animation_manager::ClipRegistry;
use horizon_mod_punchy::client::config::legacy_config_screen::{
    SettingsEffect, row_label, settings_click, settings_labels,
};
use horizon_mod_punchy::client::engine::PunchyEngine;
use horizon_mod_punchy::client::menu::api::menu_context::MenuContext;
use horizon_mod_punchy::client::menu::api::menu_registry::MenuRegistry;
use horizon_mod_punchy::client::menu::api::text::{Lang, MapLang};
use horizon_mod_punchy::client::menu::punchy::punchy_settings::{
    all_settings, setting_by_id, settings_for_tab,
};
use horizon_mod_punchy::client::menu::punchy::setting::{Kind, Tab};
use horizon_mod_punchy::client::replay::viewed_clips;
use horizon_mod_punchy::client::state::custom_animation_resolver;
use horizon_mod_punchy::client::state::triggerable_keybinds::{
    find_triggerable, find_triggerable_in,
};
use horizon_mod_punchy::client::state::{Arm, EngineCtx, Hand, ItemSnapshot};
use horizon_mod_punchy::config::punchy_config::PunchyConfig;
use horizon_mod_punchy::config::punchy_tuning_config::TuningData;
use horizon_mod_punchy::parse_builtin;

fn asset_text(path: &str) -> String {
    let full = format!("{}/assets/punchy/{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("read {full}: {e}"))
}

fn lang() -> MapLang {
    MapLang::from_json(&asset_text("lang/en_us.json"))
}

/// The Java defaults, enumerated from `PunchyConfig.Data`'s field
/// initializers plus its constructor (which turns the three compat
/// flags on after Gson runs it).
#[test]
fn config_defaults_match_java() {
    let c = PunchyConfig::default();
    // Booleans declared true.
    assert!(c.render_armor_arms_fp);
    assert!(c.spatial_gui_compat);
    assert!(c.enable_mod);
    assert!(c.enable_crawl_animation);
    assert!(c.enable_climb_animation);
    assert!(c.enable_swim_animation);
    assert!(c.enable_elytra_flight_animation);
    assert!(c.enable_camera_animations);
    assert!(c.enable_custom_walk);
    assert!(c.enable_sprint_arm_swing);
    assert!(c.enable_fall_arm_animation);
    assert!(c.enable_freeze_shake);
    assert!(c.enable_freeze_arm_overlay);
    assert!(c.enable_mud);
    assert!(c.enable_sweat);
    assert!(c.enable_burn);
    assert!(c.enable_particles);
    assert!(c.enable_model_parts_glow);
    assert!(c.enable_blur_glow_at_dark);
    assert!(c.first_person_model_hide_enabled);
    // The constructor's compat-on defaults (declared false, set
    // true by `p32$compatOn` in the Data constructor).
    assert!(c.interactive_stuff_compat);
    assert!(c.bettercombat_compat);
    assert!(c.sword_blocking_compat);
    // Declared false / the one disable* that defaults true.
    assert!(!c.enable_tuning);
    assert!(!c.disable_resource_pack_model_parts);
    assert!(!c.disable_arm_physics);
    assert!(!c.disable_native_item_physics);
    assert!(!c.disable_boat_minecart_raft_models);
    assert!(!c.disable_piston_models);
    assert!(!c.disable_chest_models);
    assert!(!c.disable_enchanting_table_models);
    assert!(!c.disable_boat_first_person_animations);
    assert!(!c.disable_enhanced_fire_arm_effects);
    assert!(c.disable_new_keyframe_moves);
    // Floats (Java's named constants).
    assert_eq!(c.animation_speed, 5.5);
    assert_eq!(c.first_person_model_hide_pitch, 60.0);
    assert_eq!(c.sprint_arm_swing_intensity, 1.0);
    assert_eq!(c.sprint_arm_swing_speed, 0.0);
    // Collections start empty; tri-states start unset.
    assert!(c.item_blacklist.is_empty());
    assert!(c.blacklist_apply_dual_handed.is_empty());
    assert!(c.animation_pack_selections.is_empty());
    assert!(c.animation_pack_type_selections.is_empty());
    assert!(c.mix_specific_force_override.is_empty());
    assert_eq!(c.inspect_volume, None);
    assert_eq!(c.show_empty_offhand, None);
    assert_eq!(c.built_in_mod_support, None);
    assert_eq!(c.birthday_animations, None);
    assert_eq!(c.compat_defaults, None);
    assert_eq!(c.api_disabled_ids, None);
    // Effective values of the unset tri-states.
    assert_eq!(c.inspect_volume_effective(), 1.0);
    assert!(!c.show_empty_offhand_effective());
    assert!(c.built_in_mod_support_effective());
    assert!(!c.birthday_animations_effective());
    assert!(!c.first_person_model_hide_never());
}

#[test]
fn config_json_round_trip() {
    // Defaults survive a save/load cycle identically.
    let default = PunchyConfig::default();
    assert_eq!(PunchyConfig::from_json(&default.to_json()), default);

    // A populated config too (every collection + tri-state set).
    let mut c = PunchyConfig::default();
    c.enable_mod = false;
    c.animation_speed = 3.25;
    c.sprint_arm_swing_intensity = -0.5;
    c.inspect_volume = Some(0.5);
    c.show_empty_offhand = Some(true);
    c.built_in_mod_support = Some(false);
    c.birthday_animations = Some(true);
    c.item_blacklist = vec!["minecraft:stick".into(), "minecraft:*".into()];
    c.blacklist_apply_dual_handed
        .insert("minecraft:stick".into(), true);
    c.animation_pack_selections
        .insert("SWORD".into(), "pack:example:swords".into());
    c.animation_pack_type_selections
        .insert("SWORD:attack".into(), "pack:example:swords".into());
    c.mix_specific_force_override.insert("SWORD".into(), true);
    c.api_disabled_ids = Some(vec!["some_api_mod".into()]);
    let back = PunchyConfig::from_json(&c.to_json());
    assert_eq!(back, c);

    // Java's alternate freeze keys load inverted.
    let alt = PunchyConfig::from_json(r#"{"disableFreezeShake": true}"#);
    assert!(!alt.enable_freeze_shake);
    let alt = PunchyConfig::from_json(r#"{"disableFreezeArmOverlay": false}"#);
    assert!(alt.enable_freeze_arm_overlay);
}

#[test]
fn tuning_parses_from_shipped_template() {
    let tuning = TuningData::from_json(&asset_text("compat/tuning_template.json"));
    // The template's shape (counted from the shipped file).
    assert_eq!(tuning.item.len(), 23);
    assert_eq!(tuning.item_specific.len(), 46);
    assert_eq!(tuning.default_animations.as_ref().map(Vec::len), Some(13));
    assert_eq!(tuning.custom_groups.as_ref().map(Vec::len), Some(5));
    assert!(!tuning.chest_proxy.is_empty());
    assert!(!tuning.paddle_proxy.is_empty());
    assert!(tuning.empty_hand.is_some());
    assert!(tuning.spatial_gui_compat.is_some());
    // The HORNS group resolves to the goat horn.
    assert_eq!(
        tuning.group_items("HORNS"),
        Some(&["minecraft:goat_horn".to_string()][..])
    );
    // A save/load round-trip of the parsed template is stable.
    let reparsed = TuningData::from_json(&tuning.to_json());
    assert_eq!(reparsed, tuning);
}

#[test]
fn settings_table_matches_java() {
    let all = all_settings();
    // Java's ALL (34) + the pinned row counted in ALL + forTab's
    // additions: the table holds 41 rows.
    assert_eq!(all.len(), 41);
    assert_eq!(settings_for_tab(Tab::General).len(), 6);
    assert_eq!(settings_for_tab(Tab::Movement).len(), 11);
    assert_eq!(settings_for_tab(Tab::Effects).len(), 9);
    assert_eq!(settings_for_tab(Tab::World).len(), 7);
    assert_eq!(settings_for_tab(Tab::Compat).len(), 7);
    assert_eq!(settings_for_tab(Tab::Pinned).len(), 1);
    // Ten rows are Java's inverted(...) toggles.
    assert_eq!(all.iter().filter(|s| s.inverted).count(), 10);
    // Slider ranges/steps/formats from PunchySettings.java.
    let speed = setting_by_id("general.speed").unwrap();
    assert_eq!(speed.kind, Kind::Slider);
    let (min, max, step, _) = speed.range.unwrap();
    assert_eq!((min, max, step), (0.5, 7.0, 0.1));
    let intensity = setting_by_id("movement.sprint_intensity").unwrap();
    let (min, max, step, _) = intensity.range.unwrap();
    assert_eq!((min, max, step), (-1.0, 1.0, 0.01));
    let volume = setting_by_id("general.inspect_volume").unwrap();
    let (min, max, step, _) = volume.range.unwrap();
    assert_eq!((min, max, step), (0.0, 1.0, 0.05));
    // Every row's title key resolves in the shipped lang file, or
    // the row carries Java's own fallback (the config-option keys
    // live in the lang file; both are checked against it).
    let lang = lang();
    for s in &all {
        assert!(
            lang.get(&s.title.key).is_some() || !s.title.fallback.is_empty(),
            "row {} has no title",
            s.id
        );
    }
}

#[test]
fn menu_model_builds_from_config() {
    let mut config = PunchyConfig::default();
    let mut tuning = TuningData::default();
    let mut ctx = MenuContext {
        config: &mut config,
        tuning: &mut tuning,
        advanced: false,
    };
    let model = MenuRegistry::with_punchy().build_model(&mut ctx);
    for tab in [
        "general",
        "movement",
        "effects",
        "world",
        "compat",
        "blacklist",
        "mix",
        "profiles",
    ] {
        assert!(model.tab(tab).is_some(), "missing tab {tab}");
    }
    // Rows per settings tab equal the settings table's rows.
    for (tab_id, tab) in [
        ("general", Tab::General),
        ("movement", Tab::Movement),
        ("effects", Tab::Effects),
        ("world", Tab::World),
        ("compat", Tab::Compat),
    ] {
        let spec = model.tab(tab_id).unwrap();
        assert_eq!(
            spec.rows().count(),
            settings_for_tab(tab).len(),
            "tab {tab_id} row count"
        );
    }
    // Search finds the animation-speed row by keyword and by title.
    let hits = model.search("speed");
    assert!(
        hits.contains(&("general".to_string(), "general.speed".to_string())),
        "search hits: {hits:?}"
    );
    assert!(model.search("zzzz").is_empty());
}

#[test]
fn settings_page_labels_and_clicks() {
    let lang = lang();
    let config = PunchyConfig::default();
    let labels = settings_labels(&lang, &config, Tab::General);
    // Open-Menu row + 5 tab rows + pinned row + 6 General rows.
    assert_eq!(labels.len(), 1 + 5 + 1 + 6);
    assert!(labels[0].contains("Open Punchy Menu"), "{}", labels[0]);
    // The speed row's label carries its formatted value.
    let speed = setting_by_id("general.speed").unwrap();
    let label = row_label(&lang, &config, &speed);
    assert!(label.contains("5.5"), "{label}");
    // Clicks: 0 opens the menu, 1..=5 switch tabs, rows act.
    assert_eq!(
        settings_click(&config, Tab::General, 0),
        SettingsEffect::OpenMenu
    );
    assert_eq!(
        settings_click(&config, Tab::General, 2),
        SettingsEffect::SwitchTab(Tab::Movement)
    );
    // Button 6 is the pinned enable row (fallback_rows leads with it).
    match settings_click(&config, Tab::General, 6) {
        SettingsEffect::Save(saved) => assert!(!saved.enable_mod),
        other => panic!("expected Save, got {other:?}"),
    }
    // Button 7 is the speed slider: one step up.
    match settings_click(&config, Tab::General, 7) {
        SettingsEffect::Save(saved) => {
            assert!((saved.animation_speed - 5.6).abs() < 1e-6)
        }
        other => panic!("expected Save, got {other:?}"),
    }
}

#[test]
fn apply_config_drives_engine_and_resolver() {
    let builtin = parse_builtin(
        &asset_text("animations/player.animation.json"),
        &asset_text("animations/player_3_p.animation.json"),
    );
    let mut engine =
        PunchyEngine::with_animations(builtin.first_person.clone(), builtin.third_person.clone());
    // A tuning file with a per-item inspect clip and a triggerable.
    let tuning = TuningData::from_json(
        r#"{
          "item": {"minecraft:stick": {"inspect": "tuned_inspect_clip"}},
          "default_animations": [
            {"key": "wave_key", "animation": "tuned_wave", "trigger_on_input": true,
             "items": ["minecraft:stick"]}
          ]
        }"#,
    );
    let mut config = PunchyConfig::default();
    config.animation_speed = 2.0;
    config.disable_boat_first_person_animations = true;
    engine.apply_config(config, tuning.clone());
    assert_eq!(engine.manager.animation_speed, 2.0);
    assert!(engine.boat.config_boat_animations_disabled);
    assert!(engine.boat.config_mod_enabled);
    assert_eq!(engine.tuning, tuning);

    // The resolver's tuning step: the stick's inspect resolves to
    // the tuned clip; another item does not get it.
    let registry = ClipRegistry::from_clips(builtin.first_person);
    let ctx = EngineCtx {
        registry: &registry,
        current_clip: None,
        current_arm: None,
        playing: false,
        secondary_clip: None,
        swim_clip: None,
        current_time: 0.0,
        animation_speed: 2.0,
        tuning: Some(&tuning),
    };
    let mut iam = ItemAnimationManager::new();
    let resolved = custom_animation_resolver::resolve_custom_clip(
        &ctx,
        &mut iam,
        "inspect",
        Hand::Main,
        Arm::Right,
        "minecraft:stick",
    );
    assert_eq!(resolved.as_deref(), Some("tuned_inspect_clip"));
    let mut iam = ItemAnimationManager::new();
    let other = custom_animation_resolver::resolve_custom_clip(
        &ctx,
        &mut iam,
        "inspect",
        Hand::Main,
        Arm::Right,
        "minecraft:apple",
    );
    assert_ne!(other.as_deref(), Some("tuned_inspect_clip"));

    // Triggerable definitions: built-in inspect plus the tuning one.
    assert!(find_triggerable("inspect").is_some());
    let def = find_triggerable_in("wave_key", Some(&tuning)).expect("tuning def");
    assert_eq!(def.name, "tuned_wave");
    assert!(find_triggerable_in("wave_key", None).is_none());
}

#[test]
fn viewed_clips_use_tuning_custom_entries() {
    let builtin = parse_builtin(
        &asset_text("animations/player.animation.json"),
        &asset_text("animations/player_3_p.animation.json"),
    );
    // Any real clip name from the shipped set as the tuned target.
    let target = builtin
        .first_person
        .keys()
        .next()
        .expect("clips loaded")
        .clone();
    let registry = ClipRegistry::from_clips(builtin.first_person);
    let tuning = TuningData::from_json(&format!(
        r#"{{"item": {{"minecraft:stick": {{"attack": "{target}"}}}}}}"#
    ));
    let stack = ItemSnapshot {
        id: "minecraft:stick".to_string(),
        ..Default::default()
    };
    let clip = viewed_clips::attack(&registry, &tuning, &stack, Hand::Main, Arm::Right, true)
        .expect("tuned attack clip");
    assert_eq!(clip.name(), target);
    // Without the tuning entry the same call takes the generic path
    // (a different result, or none — never the tuned clip by luck
    // unless the generic attack IS that clip).
    let empty = TuningData::default();
    let generic = viewed_clips::attack(&registry, &empty, &stack, Hand::Main, Arm::Right, true);
    assert!(generic.is_none() || generic.unwrap().name() != target || target == "attack");
}
