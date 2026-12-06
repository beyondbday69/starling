//! Mirrors the Java package `punchy.client.render` (Stage 3):
//! the first-person render pipeline — the arm/item pose pass,
//! the in-hand proxy renderers (boat, chest, minecart, creature
//! buckets), the per-item physics, and the camera animation.

pub mod arm_capture;
pub mod arm_layers;
pub mod avatar_render_state_tracker;
pub mod axolotl_bucket_renderer;
pub mod axolotl_physics;
pub mod boat_in_hand_context;
pub mod boat_in_hand_renderer;
pub mod boat_lid_state;
pub mod boat_paddle_in_hand_renderer;
pub mod camera_animation_state;
pub mod chest_in_hand_context;
pub mod chest_in_hand_renderer;
pub mod chest_proxy_tuning;
pub mod creature_bucket_animator;
pub mod custom_item_model_renderer;
pub mod enchant_particle_proxy_tuning;
pub mod fishing_line_attachment;
pub mod fishing_line_projection;
pub mod fishing_line_proxy_tuning;
pub mod flame_looks;
pub mod fluid_proxy_tuning;
pub mod hand_render_bob_context;
pub mod held_contexts;
pub mod in_hand_block_entity_renderer;
pub mod in_hand_fall_physics;
pub mod in_hand_lid_physics;
pub mod mace_physics;
pub mod map_pose;
pub mod minecart_in_hand_context;
pub mod minecart_in_hand_renderer;
pub mod minecart_light_state;
pub mod minecraft_hands;
pub mod outline_pack_bypass_cache;
pub mod paddle_proxy_tuning;
pub mod pendulum_physics;
pub mod punchy_arm_renderer;
pub mod punchy_player_renderer;
pub mod punchy_third_person_animator;
pub mod render_pipelines_bridge;
pub mod shield_impact_physics;
pub mod slime_in_hand_physics;
pub mod tool_kind_resolver;
pub mod tool_tuning;
pub mod use_animation_suppressor;
pub mod vanilla_hand;
