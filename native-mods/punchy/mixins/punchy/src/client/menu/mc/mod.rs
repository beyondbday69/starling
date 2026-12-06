//! Mirrors the Java package `punchy.client.menu.mc` — the menu's
//! host implementations over the game. In the port these are the
//! model-side adapters the bundle glue drives (the glue itself is
//! bundle-only code in `mixins/punchy/`).

pub mod compat_notice_boot;
pub mod game_version;
pub mod gfx_impl;
pub mod hand_editor_screen;
pub mod hand_frame;
pub mod held_collector;
pub mod held_model_capture;
pub mod held_preview;
pub mod host_impl;
pub mod input_map;
pub mod item_catalog;
pub mod menu_boot;
pub mod menu_screen;
pub mod mod_versions;
pub mod notice_screen;
pub mod pack_notice_boot;
pub mod pack_notice_screen;
pub mod pages_wiring;
pub mod punchy_era_impl;
pub mod showcase_clips_impl;
pub mod text_inputs;
