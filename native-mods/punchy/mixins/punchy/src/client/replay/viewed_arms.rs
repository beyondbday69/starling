//! `punchy.client.replay.ViewedArms` — **not ported; the Stage 4b
//! boundary.**
//!
//! Java's `ViewedArms.draw(handRenderer, player, hands, arms,
//! partialTicks, poseStack, collector)` is pure render submission:
//! it builds the first-person player rig (`geo/player.geo.json`
//! bones `body`, `right_arm`, `left_arm`, `item_right`, `item_left`,
//! `itemgrip_right`, `itemgrip_left`), creates an avatar render
//! state, poses the rig from the viewed hands' layers (via
//! `ViewedHands.pose`, whose data half is ported as
//! `ViewedHands::pose_matrices`), and submits arm + held-item draws
//! through the avatar renderer's layers (`PlayerArmModelLayer`,
//! `VanillaFirstPersonItemLayer`, the chest-in-hand renderer, skin
//! layer compat).
//!
//! None of that has a surface in the host today: there is no
//! render-pose hook that hands a mod a player rig and a submit
//! collector for the *viewed* player. What 4b needs is listed in
//! STAGE4_NOTES.md. Everything that feeds this class — the viewed
//! hands' layers, gait and item decisions — is ported in
//! `viewed_hands.rs` / `replay_hands.rs`.
