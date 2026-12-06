//! Port of `punchy.client.menu.punchy.PunchySettings`: the full
//! settings table (Java's `ALL` plus the rows its `forTab` adds:
//! the pinned enable row, the compat rows and the General page's
//! inspect-volume / empty-hand / both-hands rows) and the value
//! access over `PunchyConfig` the rows edit.
//!
//! Field notes: `enableSweat` has no row in Java (its getter is
//! documented in Java's own `unbound()` map as dead); the mix maps
//! and the blacklist are owned by their own pages, as in Java.

use super::setting::{Kind, Setting, SettingValue, Tab};
use crate::client::menu::api::format::Format;
use crate::config::punchy_config::PunchyConfig;

/// Every setting row, in Java's display order (the `ALL` list,
/// then the rows `forTab` adds: inspect volume, empty hand and
/// both hands on General, built-in mod support on Compat). Title
/// and description keys and fallbacks are Java's own, extracted
/// from `PunchySettings.java`.
pub fn all_settings() -> Vec<Setting> {
    vec![
        Setting::toggle(
            "pinned.enable_mod",
            "enableMod",
            Tab::Pinned,
            "",
            false,
            "punchy.config.option.enable_mod",
            "Enable Punchy",
            "punchy.menu.row.pinned.enable_mod.desc",
            "Turns every Punchy animation and effect on or off.",
        ),
        Setting::slider(
            "general.speed",
            "animationSpeed",
            Tab::General,
            "animation",
            (0.5, 7.0, 0.1, Format::OneDecimal),
            "punchy.config.option.animation_speed",
            "Animation Speed",
            "punchy.config.option.animation_speed.tooltip",
            "Controls Punchy animation speed.",
        ),
        Setting::toggle(
            "general.camera_animations",
            "enableCameraAnimations",
            Tab::General,
            "animation",
            false,
            "punchy.config.option.enable_camera_animations",
            "Enable Camera Animations",
            "punchy.config.option.enable_camera_animations.tooltip",
            "Enables camera movement and rotation authored in compat/animation.json and resource-pack animations. Disable to ignore these camera tracks.",
        ),
        Setting::toggle(
            "general.tuning",
            "enableTuning",
            Tab::General,
            "tools",
            false,
            "punchy.config.option.enable_tuning",
            "Enable Tuning",
            "punchy.menu.row.general.tuning.desc",
            "Shows tuning helpers for pack authors. Turns Punchy on.",
        ),
        Setting::slider(
            "general.inspect_volume",
            "inspectVolume",
            Tab::General,
            "animation",
            (0.0, 1.0, 0.05, Format::Percent),
            "punchy.menu.row.general.inspect_volume",
            "Inspect Volume",
            "punchy.menu.row.general.inspect_volume.desc",
            "How loud the sounds of inspect animations play.",
        ),
        Setting::toggle(
            "general.empty_hand_vanilla",
            "emptyHandVanilla",
            Tab::General,
            "animation",
            false,
            "punchy.menu.row.general.empty_hand_vanilla",
            "Vanilla Empty Hand",
            "punchy.menu.row.general.empty_hand_vanilla.desc",
            "With nothing in a hand, that hand is Minecraft's own: no Punchy arm, punches or idle for it.",
        ),
        Setting::toggle(
            "general.show_both_hands",
            "showEmptyOffhand",
            Tab::General,
            "animation",
            false,
            "punchy.menu.row.general.show_both_hands",
            "Show Both Hands",
            "punchy.menu.row.general.show_both_hands.desc",
            "With nothing in the off hand, Punchy still draws that arm, so both hands stay in view.",
        ),
        Setting::toggle(
            "movement.custom_walk",
            "enableCustomWalk",
            Tab::Movement,
            "walking",
            false,
            "punchy.config.option.enable_custom_walk",
            "Enable Custom Walk",
            "punchy.config.option.enable_custom_walk.tooltip",
            "Enables the custom walk sway and disables vanilla bobbing.",
        ),
        Setting::toggle(
            "movement.sprint_swing",
            "enableSprintArmSwing",
            Tab::Movement,
            "walking",
            false,
            "punchy.config.option.enable_sprint_arm_swing",
            "Enable Sprint Arm Swing",
            "punchy.config.option.enable_sprint_arm_swing.tooltip",
            "Enables the sprint arm swing animation.",
        ),
        Setting::slider(
            "movement.sprint_intensity",
            "sprintArmSwingIntensity",
            Tab::Movement,
            "walking",
            (-1.0, 1.0, 0.01, Format::Percent),
            "punchy.config.option.sprint_arm_swing_intensity",
            "Sprint Arm Swing Intensity",
            "punchy.menu.row.movement.sprint_intensity.desc",
            "How far the arms swing. Negative reverses it.",
        ),
        Setting::slider(
            "movement.sprint_speed",
            "sprintArmSwingSpeed",
            Tab::Movement,
            "walking",
            (-1.0, 1.0, 0.01, Format::Percent),
            "punchy.config.option.sprint_arm_swing_speed",
            "Sprint Arm Swing Speed",
            "punchy.menu.row.movement.sprint_speed.desc",
            "How fast the arms swing. Zero is the normal pace.",
        ),
        Setting::toggle(
            "movement.fall",
            "enableFallArmAnimation",
            Tab::Movement,
            "walking",
            false,
            "punchy.config.option.enable_fall_arm_animation",
            "Enable Fall Arm Animation",
            "punchy.config.option.enable_fall_arm_animation.tooltip",
            "Enables the procedural falling animation on the first-person arms.",
        ),
        Setting::toggle(
            "movement.crawl",
            "enableCrawlAnimation",
            Tab::Movement,
            "body",
            false,
            "punchy.config.option.enable_crawl_animation",
            "Enable Crawl Animation",
            "punchy.menu.row.movement.crawl.desc",
            "Plays an arm animation while you crawl.",
        ),
        Setting::toggle(
            "movement.climb",
            "enableClimbAnimation",
            Tab::Movement,
            "body",
            false,
            "punchy.config.option.enable_climb_animation",
            "Enable Climb Animation",
            "punchy.menu.row.movement.climb.desc",
            "Plays an arm animation while you climb.",
        ),
        Setting::toggle(
            "movement.swim",
            "enableSwimAnimation",
            Tab::Movement,
            "body",
            false,
            "punchy.config.option.enable_swim_animation",
            "Enable Swim Animation",
            "punchy.menu.row.movement.swim.desc",
            "Plays an arm animation while you swim.",
        ),
        Setting::toggle(
            "movement.elytra",
            "enableElytraFlightAnimation",
            Tab::Movement,
            "body",
            false,
            "punchy.config.option.enable_elytra_flight_animation",
            "Enable Elytra Flight Animation",
            "punchy.config.option.enable_elytra_flight_animation.tooltip",
            "Enables the first-person flight animation while gliding with elytra.",
        ),
        Setting::toggle(
            "movement.boat",
            "disableBoatFirstPersonAnimations",
            Tab::Movement,
            "body",
            true,
            "punchy.config.option.enable_boat_fp_animations",
            "Enable Boat/Raft FP Animations",
            "punchy.menu.row.movement.boat.desc",
            "Animates your arms while you sit in a boat or raft.",
        ),
        Setting::toggle(
            "movement.pack_moves",
            "disableNewKeyframeMoves",
            Tab::Movement,
            "pack",
            true,
            "punchy.menu.row.movement.pack_moves.title",
            "Resource Pack Movement",
            "punchy.menu.row.movement.pack_moves.desc",
            "Lets packs animate walk, sprint, jump, fall and landing with keyframes. Off uses Punchy's built-in movement.",
        ),
        Setting::toggle(
            "effects.particles",
            "enableParticles",
            Tab::Effects,
            "particles",
            false,
            "punchy.config.option.enable_particles",
            "Enable Particle System",
            "punchy.menu.row.effects.particles.desc",
            "Spawns the particles that item models and packs ask for.",
        ),
        Setting::toggle(
            "effects.parts_glow",
            "enableModelPartsGlow",
            Tab::Effects,
            "particles",
            false,
            "punchy.config.option.enable_model_parts_glow",
            "Enable Model Parts Glow",
            "punchy.config.option.enable_model_parts_glow.tooltip",
            "Toggles emissive glow and fullbright on model parts items and their particles without disabling the particles themselves.",
        ),
        Setting::toggle(
            "effects.blur_glow",
            "enableBlurGlowAtDark",
            Tab::Effects,
            "particles",
            false,
            "punchy.config.option.enable_blur_glow_at_dark",
            "Enable Blur Glow At Dark",
            "punchy.config.option.enable_blur_glow_at_dark.tooltip",
            "Shows or hides only particles that use blur_glow_at_dark.",
        ),
        Setting::toggle(
            "effects.armor_sleeves",
            "renderArmorArmsFP",
            Tab::Effects,
            "arms",
            false,
            "punchy.config.option.render_armor_arms_fp",
            "First-Person Armor Sleeves",
            "punchy.config.option.render_armor_arms_fp.tooltip",
            "Renders armor sleeves on first-person arms.",
        ),
        Setting::toggle(
            "effects.fire_arms",
            "disableEnhancedFireArmEffects",
            Tab::Effects,
            "arms",
            true,
            "punchy.config.option.enable_enhanced_fire_arm_effects",
            "Enable Enhanced Fire Arm Effects",
            "punchy.menu.row.effects.fire_arms.desc",
            "Shows flames and heat on your arms while you burn.",
        ),
        Setting::toggle(
            "effects.freeze_shake",
            "enableFreezeShake",
            Tab::Effects,
            "reactions",
            false,
            "punchy.config.option.freeze_shake",
            "Freeze shake",
            "punchy.menu.row.effects.freeze_shake.desc",
            "Shakes your arms while you freeze.",
        ),
        Setting::toggle(
            "effects.freeze_snow",
            "enableFreezeArmOverlay",
            Tab::Effects,
            "reactions",
            false,
            "punchy.config.option.freeze_arm_overlay",
            "Freeze arm snow",
            "punchy.menu.row.effects.freeze_snow.desc",
            "Covers your arms with snow while you freeze.",
        ),
        Setting::toggle(
            "effects.mud",
            "enableMud",
            Tab::Effects,
            "reactions",
            false,
            "punchy.config.option.enable_mud",
            "Mud on arms",
            "punchy.menu.row.effects.mud.desc",
            "Splashes mud on your arms when you mine it.",
        ),
        Setting::toggle(
            "effects.burn",
            "enableBurn",
            Tab::Effects,
            "reactions",
            false,
            "punchy.config.option.enable_burn",
            "Burn on hot items",
            "punchy.menu.row.effects.burn.desc",
            "Scorches your arms when you hold something hot, like lava.",
        ),
        Setting::toggle(
            "world.arm_physics",
            "disableArmPhysics",
            Tab::World,
            "physics",
            true,
            "punchy.config.option.enable_arm_physics",
            "Enable Arm Physics",
            "punchy.menu.row.world.arm_physics.desc",
            "Arms sway and lag as you turn and move.",
        ),
        Setting::toggle(
            "world.item_physics",
            "disableNativeItemPhysics",
            Tab::World,
            "physics",
            true,
            "punchy.config.option.enable_native_item_physics",
            "Enable Item Physics",
            "punchy.menu.row.world.item_physics.desc",
            "Held items swing and settle as you move.",
        ),
        Setting::toggle(
            "world.boat_models",
            "disableBoatMinecartRaftModels",
            Tab::World,
            "models",
            true,
            "punchy.config.option.enable_boat_minecart_models",
            "Enable Boat/Minecart/Raft Models",
            "punchy.menu.row.world.boat_models.desc",
            "Shows held boats, minecarts and rafts as models in your hand.",
        ),
        Setting::toggle(
            "world.piston_models",
            "disablePistonModels",
            Tab::World,
            "models",
            true,
            "punchy.config.option.enable_piston_models",
            "Enable Piston Effects",
            "punchy.menu.row.world.piston_models.desc",
            "Plays piston effects on held pistons.",
        ),
        Setting::toggle(
            "world.chest_models",
            "disableChestModels",
            Tab::World,
            "models",
            true,
            "punchy.config.option.enable_chest_models",
            "Enable Chest Effects",
            "punchy.menu.row.world.chest_models.desc",
            "Plays chest effects, like opening, on held chests.",
        ),
        Setting::toggle(
            "world.enchanting_models",
            "disableEnchantingTableModels",
            Tab::World,
            "models",
            true,
            "punchy.config.option.enable_enchanting_table_models",
            "Enable Enchanting Effects",
            "punchy.menu.row.world.enchanting_models.desc",
            "Plays enchanting table effects on held enchanting tables.",
        ),
        Setting::toggle(
            "world.rp_model_parts",
            "disableResourcePackModelParts",
            Tab::World,
            "packs",
            true,
            "punchy.menu.row.world.rp_model_parts.title",
            "Resource Pack Model Parts",
            "punchy.menu.row.world.rp_model_parts.desc",
            "Lets resource packs change how items look and move in your hand.",
        ),
        Setting::toggle(
            "compat.spatial_gui",
            "spatialGuiCompat",
            Tab::Compat,
            "",
            false,
            "punchy.config.option.spatial_gui_compat",
            "Spatial GUI Support",
            "punchy.config.option.spatial_gui_compat.tooltip",
            "Animates first-person inventory interactions. Turning this on enables Spatial GUI's inventory, container, and crosshair options once. You can change them afterward.",
        ),
        Setting::toggle(
            "compat.fpm_hide",
            "firstPersonModelHideEnabled",
            Tab::Compat,
            "",
            false,
            "punchy.config.option.firstperson_hide_enabled",
            "First Person Model Auto Hide",
            "punchy.menu.row.compat.fpm_hide.desc",
            "Hides the First Person Model body when you look down far enough.",
        ),
        Setting::slider(
            "compat.fpm_angle",
            "firstPersonModelHidePitch",
            Tab::Compat,
            "",
            (0.0, 90.0, 1.0, Format::Integer),
            "punchy.config.option.firstperson_hide_pitch",
            "FPM hide angle",
            "punchy.menu.row.compat.fpm_angle.desc",
            "How far down you look before the body hides. Above 85 it never hides.",
        ),
        Setting::toggle(
            "compat.better_combat",
            "bettercombatCompat",
            Tab::Compat,
            "",
            false,
            "punchy.config.option.bettercombat_compat",
            "Better Combat Support",
            "punchy.config.option.bettercombat_compat.tooltip",
            "Adjusts Punchy behavior when Better Combat is installed.",
        ),
        Setting::toggle(
            "compat.sword_blocking",
            "swordBlockingCompat",
            Tab::Compat,
            "",
            false,
            "punchy.config.option.swordblocking_compat",
            "Sword Blocking Mechanics Support",
            "punchy.config.option.swordblocking_compat.tooltip",
            "Uses Punchy animation for sword blocking and disables the mod's first-person render.",
        ),
        Setting::toggle(
            "compat.interactive_stuff",
            "interactiveStuffCompat",
            Tab::Compat,
            "",
            false,
            "punchy.config.option.interactive_stuff_compat",
            "Enable InteractiveStuff Compat",
            "punchy.menu.row.compat.interactive_stuff.desc",
            "Lets InteractiveStuff handle boats, chests and similar models instead of Punchy.",
        ),
        Setting::toggle(
            "compat.builtin_mod_support",
            "builtInModSupport",
            Tab::Compat,
            "",
            false,
            "punchy.menu.row.compat.builtin_mod_support",
            "Built-in Mod Support",
            "punchy.menu.row.compat.builtin_mod_support.desc",
            "Punchy's support for mods that draw their own hands, guns or spells, like Epic Fight and TaCZ.",
        ),
    ]
}

/// The rows of one tab, in order.
pub fn settings_for_tab(tab: Tab) -> Vec<Setting> {
    all_settings()
        .into_iter()
        .filter(|s| s.tab == tab)
        .collect()
}

/// Find a setting by its row id.
pub fn setting_by_id(id: &str) -> Option<Setting> {
    all_settings().into_iter().find(|s| s.id == id)
}

/// Find a setting by its config field name.
pub fn setting_by_field(field: &str) -> Option<Setting> {
    all_settings().into_iter().find(|s| s.field == field)
}

/// A section's title lang key (`punchy.menu.section.<section>`).
pub fn section_title_key(section: &str) -> String {
    format!("punchy.menu.section.{section}")
}

/// Read a setting's live value from the config.
pub fn get(config: &PunchyConfig, setting: &Setting) -> SettingValue {
    match setting.kind {
        Kind::Slider => SettingValue::Number(get_number(config, setting.field)),
        Kind::Toggle => {
            let raw = get_bool(config, setting);
            SettingValue::Bool(if setting.inverted { !raw } else { raw })
        }
    }
}

/// Write a setting's value into the config (and normalise).
pub fn set(config: &mut PunchyConfig, setting: &Setting, value: SettingValue) {
    match (setting.kind, value) {
        (Kind::Slider, SettingValue::Number(v)) => set_number(config, setting.field, v),
        (Kind::Toggle, SettingValue::Bool(v)) => {
            let raw = if setting.inverted { !v } else { v };
            set_bool(config, setting, raw);
        }
        _ => {}
    }
    config.normalize();
}

fn get_bool(config: &PunchyConfig, setting: &Setting) -> bool {
    match setting.field {
        "enableMod" => config.enable_mod,
        "enableTuning" => config.enable_tuning,
        "enableCameraAnimations" => config.enable_camera_animations,
        "enableCustomWalk" => config.enable_custom_walk,
        "enableSprintArmSwing" => config.enable_sprint_arm_swing,
        "enableFallArmAnimation" => config.enable_fall_arm_animation,
        "enableCrawlAnimation" => config.enable_crawl_animation,
        "enableClimbAnimation" => config.enable_climb_animation,
        "enableSwimAnimation" => config.enable_swim_animation,
        "enableElytraFlightAnimation" => config.enable_elytra_flight_animation,
        "disableBoatFirstPersonAnimations" => config.disable_boat_first_person_animations,
        "disableNewKeyframeMoves" => config.disable_new_keyframe_moves,
        "enableParticles" => config.enable_particles,
        "enableModelPartsGlow" => config.enable_model_parts_glow,
        "enableBlurGlowAtDark" => config.enable_blur_glow_at_dark,
        "renderArmorArmsFP" => config.render_armor_arms_fp,
        "disableEnhancedFireArmEffects" => config.disable_enhanced_fire_arm_effects,
        "enableFreezeShake" => config.enable_freeze_shake,
        "enableFreezeArmOverlay" => config.enable_freeze_arm_overlay,
        "enableMud" => config.enable_mud,
        "enableBurn" => config.enable_burn,
        "disableArmPhysics" => config.disable_arm_physics,
        "disableNativeItemPhysics" => config.disable_native_item_physics,
        "disableBoatMinecartRaftModels" => config.disable_boat_minecart_raft_models,
        "disablePistonModels" => config.disable_piston_models,
        "disableChestModels" => config.disable_chest_models,
        "disableEnchantingTableModels" => config.disable_enchanting_table_models,
        "disableResourcePackModelParts" => config.disable_resource_pack_model_parts,
        "spatialGuiCompat" => config.spatial_gui_compat,
        "firstPersonModelHideEnabled" => config.first_person_model_hide_enabled,
        "builtInModSupport" => config.built_in_mod_support_effective(),
        "bettercombatCompat" => config.bettercombat_compat,
        "swordBlockingCompat" => config.sword_blocking_compat,
        "interactiveStuffCompat" => config.interactive_stuff_compat,
        // Derived rows (Java computes them too):
        "emptyHandVanilla" => config.empty_hand_vanilla(),
        "showEmptyOffhand" => config.show_empty_offhand_effective(),
        _ => false,
    }
}

fn set_bool(config: &mut PunchyConfig, setting: &Setting, value: bool) {
    match setting.field {
        "enableMod" => config.enable_mod = value,
        "enableTuning" => config.enable_tuning = value,
        "enableCameraAnimations" => config.enable_camera_animations = value,
        "enableCustomWalk" => config.enable_custom_walk = value,
        "enableSprintArmSwing" => config.enable_sprint_arm_swing = value,
        "enableFallArmAnimation" => config.enable_fall_arm_animation = value,
        "enableCrawlAnimation" => config.enable_crawl_animation = value,
        "enableClimbAnimation" => config.enable_climb_animation = value,
        "enableSwimAnimation" => config.enable_swim_animation = value,
        "enableElytraFlightAnimation" => config.enable_elytra_flight_animation = value,
        "disableBoatFirstPersonAnimations" => config.disable_boat_first_person_animations = value,
        "disableNewKeyframeMoves" => config.disable_new_keyframe_moves = value,
        "enableParticles" => config.enable_particles = value,
        "enableModelPartsGlow" => config.enable_model_parts_glow = value,
        "enableBlurGlowAtDark" => config.enable_blur_glow_at_dark = value,
        "renderArmorArmsFP" => config.render_armor_arms_fp = value,
        "disableEnhancedFireArmEffects" => config.disable_enhanced_fire_arm_effects = value,
        "enableFreezeShake" => config.enable_freeze_shake = value,
        "enableFreezeArmOverlay" => config.enable_freeze_arm_overlay = value,
        "enableMud" => config.enable_mud = value,
        "enableBurn" => config.enable_burn = value,
        "disableArmPhysics" => config.disable_arm_physics = value,
        "disableNativeItemPhysics" => config.disable_native_item_physics = value,
        "disableBoatMinecartRaftModels" => config.disable_boat_minecart_raft_models = value,
        "disablePistonModels" => config.disable_piston_models = value,
        "disableChestModels" => config.disable_chest_models = value,
        "disableEnchantingTableModels" => config.disable_enchanting_table_models = value,
        "disableResourcePackModelParts" => config.disable_resource_pack_model_parts = value,
        "spatialGuiCompat" => config.spatial_gui_compat = value,
        "firstPersonModelHideEnabled" => config.first_person_model_hide_enabled = value,
        // Java's tri-state: only `false` persists.
        "builtInModSupport" => {
            config.built_in_mod_support = if value { None } else { Some(false) };
        }
        "bettercombatCompat" => config.bettercombat_compat = value,
        "swordBlockingCompat" => config.sword_blocking_compat = value,
        "interactiveStuffCompat" => config.interactive_stuff_compat = value,
        "emptyHandVanilla" => {
            // Java's row adds/removes the air entry of the blacklist.
            let entry = "minecraft:air".to_string();
            if value {
                if !config.item_blacklist.contains(&entry) {
                    config.item_blacklist.push(entry);
                }
            } else {
                config.item_blacklist.retain(|e| e != &entry);
            }
        }
        "showEmptyOffhand" => {
            config.show_empty_offhand = if value { Some(true) } else { None };
        }
        _ => {}
    }
}

fn get_number(config: &PunchyConfig, field: &str) -> f64 {
    match field {
        "animationSpeed" => config.animation_speed as f64,
        "sprintArmSwingIntensity" => config.sprint_arm_swing_intensity as f64,
        "sprintArmSwingSpeed" => config.sprint_arm_swing_speed as f64,
        "firstPersonModelHidePitch" => config.first_person_model_hide_pitch as f64,
        "inspectVolume" => config.inspect_volume_effective() as f64,
        _ => 0.0,
    }
}

fn set_number(config: &mut PunchyConfig, field: &str, value: f64) {
    match field {
        "animationSpeed" => config.animation_speed = value as f32,
        "sprintArmSwingIntensity" => config.sprint_arm_swing_intensity = value as f32,
        "sprintArmSwingSpeed" => config.sprint_arm_swing_speed = value as f32,
        "firstPersonModelHidePitch" => config.first_person_model_hide_pitch = value as f32,
        "inspectVolume" => config.inspect_volume = Some(value as f32),
        _ => {}
    }
}
