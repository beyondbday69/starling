//! Port of `punchy.client.api.Features`: the fixed set of feature
//! names the public API can be asked about (`supports`), so a mod
//! can tell what this Punchy build implements.
//!
//! Java additionally asks the game facts whether the running game
//! *lacks* a feature. The port's game facts are host data, so that
//! half is an installable hook ([`set_lacks_hook`]); with no hook
//! installed nothing lacks anything, which is Java's behaviour
//! when its facts fail to load.

use std::cell::RefCell;
use std::rc::Rc;

/// Java's `Features.BUILT`, in order.
pub const BUILT: &[&str] = &[
    "version_flags",
    "priority",
    "diagnostics",
    "budget",
    "player_switch",
    "hand_owner",
    "state",
    "clip_catalog",
    "item_answers",
    "settings_read",
    "clip_events",
    "moments",
    "markers",
    "tick_phases",
    "reload_events",
    "settings_events",
    "play_clip",
    "drive_clip",
    "fire_moment",
    "punchy_moments",
    "camera",
    "item_rig",
    "moment_particles",
    "third_person_clip",
    "item_pose",
    "movement_states",
    "off_arm",
    "item_kind",
    "item_roles",
    "equip_rules",
    "attack_rules",
    "clip_filters",
    "clip_speed",
    "conditions",
    "item_conditions",
    "rules_from_code",
    "pack_options",
    "rule_ids",
    "gated_rules",
    "entry_conditions",
    "pack_conditions",
    "moment_bindings",
    "variables",
    "queries",
    "expressions",
    "clip_remaps",
    "clip_sounds",
    "clip_file_keys",
    "clip_namespaces",
    "held_item_look",
    "held_keys",
    "mix_labels",
    "played_moments",
    "spear_stages",
    "equip_data",
    "item_rig_types",
    "compat_from_code",
    "selector_groups",
    "stack_selectors",
    "hide_layers",
    "per_arm_bridge",
    "hide_hands",
    "movement_scale",
    "pose_variations",
    "item_display",
    "keep_use_visuals",
    "setting_restrictions",
    "menu_rows",
    "editor_targets",
    "pack_presets",
    "arm_texture",
    "arm_overlays",
    "arm_flames",
    "draw_on_arm",
    "draw_item",
    "hand_points",
    "arm_pose",
    "external_arm_pose",
    "arm_claims",
    "matrices",
    "frame_phases",
    "particle_scripts",
    "arm_states",
    "hot_items",
    "pack_notices",
];

thread_local! {
    static LACKS_HOOK: RefCell<Option<Rc<dyn Fn(&str) -> bool>>> = const { RefCell::new(None) };
}

/// Install the game-facts "lacks this feature" hook (Java's
/// `GameFacts.lacks`); the glue supplies it from the port's game
/// facts when they exist.
pub fn set_lacks_hook(hook: Option<Rc<dyn Fn(&str) -> bool>>) {
    LACKS_HOOK.with(|slot| *slot.borrow_mut() = hook);
}

/// Java's `Features.supports`.
pub fn supports(feature: &str) -> bool {
    if !BUILT.contains(&feature) {
        return false;
    }
    let lacks = LACKS_HOOK.with(|slot| slot.borrow().as_ref().map(|hook| hook(feature)));
    lacks != Some(true)
}

/// Java's `Features.built`.
pub fn built() -> &'static [&'static str] {
    BUILT
}
