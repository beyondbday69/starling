//! `punchy.client.replay.HeldItem` — **not ported; the Stage 4b
//! boundary.**
//!
//! Java's whole class is one call: hand a stack to the vanilla
//! `ItemInHandRenderer.renderItem` with a third-person display
//! context, a pose stack and a submit collector, for the viewed
//! player's arm (called from `ViewedArms.draw`). It is render
//! submission with no state or logic of its own; the host hook it
//! needs (draw a held item for the viewed player in a posed rig) is
//! part of the Stage 4b render-pose surface in STAGE4_NOTES.md.
