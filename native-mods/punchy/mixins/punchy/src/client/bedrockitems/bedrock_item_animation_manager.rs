//! Port of `punchy.client.bedrockitems.BedrockItemAnimationManager`:
//! the per-hand playback of Bedrock item clips — tracks the two
//! hands' item states, starts hand-in on equip, falls through to
//! idle when a one-shot ends, plays hand-out when the item leaves,
//! and samples the current clip over the item geometry's bones
//! (through the Stage 1/2 sampler the player engine uses: the
//! `PoseHandler` track sampling is clip-generic).

use super::bedrock_item_animation_loader::BedrockItemAnimationLoader;
use super::bedrock_item_definition::BedrockItemDefinition;
use super::item_states::{ItemPhase, ItemState};
use super::use_models::{ItemAction, clip_for_action, loops};
use crate::client::animation::data::animation_clip::AnimationClip;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::punchy_animation_manager::PunchyAnimationManager;
use crate::client::state::Hand;
use std::collections::HashMap;

/// Both hands' Bedrock item playback.
pub struct BedrockItemAnimationManager {
    states: [ItemState; 2],
    /// Stage 7: Java's per-arm sound-scan state (`SOUND_CLIPS` /
    /// `SOUND_TIMES`): the clip whose sounds were last scanned per
    /// arm and how far the scan reached.
    sound_clip: [Option<String>; 2],
    sound_time: [f32; 2],
}

impl Default for BedrockItemAnimationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl BedrockItemAnimationManager {
    pub fn new() -> Self {
        Self {
            states: [ItemState::new(Hand::Main), ItemState::new(Hand::Off)],
            sound_clip: [None, None],
            sound_time: [0.0, 0.0],
        }
    }

    pub fn state(&self, hand: Hand) -> &ItemState {
        &self.states[index(hand)]
    }

    /// The held item of a hand changed (equip, swap, empty): start
    /// the new item's hand-in (or the old one's hand-out when the
    /// hand emptied — Java plays hand-out on the departing item;
    /// with no item left to render, the state just resets).
    pub fn on_item_changed(
        &mut self,
        hand: Hand,
        item_id: &str,
        definition: Option<&BedrockItemDefinition>,
    ) {
        let state = &mut self.states[index(hand)];
        if item_id.is_empty() {
            state.reset_for("");
            return;
        }
        state.reset_for(item_id);
        if let Some(definition) = definition
            && let Some(clip) = clip_for_action(definition, ItemAction::EquipIn)
        {
            let clip = clip.to_string();
            state.play(ItemPhase::HandIn, Some(clip), false);
        } else {
            state.phase = ItemPhase::Idle;
        }
    }

    /// Begin an action (use / inspect) on a hand's item.
    pub fn start_action(
        &mut self,
        hand: Hand,
        definition: &BedrockItemDefinition,
        action: ItemAction,
    ) -> bool {
        let Some(clip) = clip_for_action(definition, action) else {
            return false;
        };
        let clip = clip.to_string();
        let looping = loops(action);
        self.states[index(hand)].play(ItemPhase::Action, Some(clip), looping);
        true
    }

    /// Advance both hands; a finished hand-in/action falls through
    /// to the definition's idle clip (Java's chain), a finished
    /// hand-out clears the item.
    pub fn tick(
        &mut self,
        dt_seconds: f32,
        loader: &BedrockItemAnimationLoader,
        definition: Option<&BedrockItemDefinition>,
    ) {
        for state in &mut self.states {
            let Some(clip_name) = state.clip.clone() else {
                continue;
            };
            let length = loader
                .clip_anywhere(&clip_name)
                .map_or(0.0, AnimationClip::length);
            if !state.advance(dt_seconds, length) {
                continue;
            }
            match state.phase {
                ItemPhase::HandIn | ItemPhase::Action => {
                    let idle = definition.and_then(|d| clip_for_action(d, ItemAction::Idle));
                    match idle {
                        Some(clip) => {
                            let clip = clip.to_string();
                            state.play(ItemPhase::Idle, Some(clip), true);
                        }
                        None => {
                            state.phase = ItemPhase::Idle;
                            state.clip = None;
                        }
                    }
                }
                ItemPhase::HandOut => state.reset_for(""),
                _ => {}
            }
        }
    }

    /// Stage 7: Java's `updateSoundEffects` — the per-arm sound scan.
    /// On a clip change the arm's sound clock resets and the sounds
    /// at time 0 play; each scan then plays the sounds between the
    /// last scanned time and the state's current time, restarting
    /// from 0 when the clock went backwards. Plays go through the FP
    /// manager's untracked queue, as in Java. (The bundled punchycake
    /// animations declare no `sound_effects`, so the scan is inert on
    /// shipped content.)
    pub fn update_sound_effects(
        &mut self,
        loader: &BedrockItemAnimationLoader,
        fp: &mut PunchyAnimationManager,
    ) {
        for i in 0..2 {
            let (name, time) = {
                let state = &self.states[i];
                (state.clip.clone(), state.clip_time)
            };
            let clip = name.as_ref().and_then(|name| loader.clip_anywhere(name));
            let Some((name, clip)) = name.zip(clip) else {
                self.sound_clip[i] = None;
                self.sound_time[i] = 0.0;
                continue;
            };
            if clip.sound_effects().is_empty() {
                self.sound_clip[i] = None;
                self.sound_time[i] = 0.0;
                continue;
            }
            if self.sound_clip[i].as_deref() != Some(name.as_str()) {
                self.sound_clip[i] = Some(name);
                self.sound_time[i] = 0.0;
                if let Some(set) = clip.sound_effects_at(0.0) {
                    for sound in set {
                        fp.play_model_part_sound(sound);
                    }
                }
            }
            let from = if time < self.sound_time[i] {
                0.0
            } else {
                self.sound_time[i]
            };
            for (_, set) in clip.sound_effects_between(from, time) {
                for sound in set {
                    fp.play_model_part_sound(sound);
                }
            }
            self.sound_time[i] = time;
        }
    }

    /// The current pose of one hand's item bones: the playing clip
    /// sampled at the state's clock (empty when nothing plays).
    pub fn pose(&self, hand: Hand, loader: &BedrockItemAnimationLoader) -> HashMap<String, Mat4> {
        let state = self.state(hand);
        let Some(clip_name) = &state.clip else {
            return HashMap::new();
        };
        let Some(clip) = loader.clip_anywhere(clip_name) else {
            return HashMap::new();
        };
        sample_clip(clip, state.clip_time)
    }
}

/// Sample a clip at a time into per-bone matrices, through the
/// engine's own track sampler (a throwaway handler keeps this
/// identical to the player pose path).
fn sample_clip(clip: &AnimationClip, time: f32) -> HashMap<String, Mat4> {
    let mut handler = crate::client::animation::pose_handler::PoseHandler::new();
    handler.play_at_time(std::rc::Rc::new(clip.clone()), 1.0, true, false, time);
    handler.pose_matrices(0.0)
}

fn index(hand: Hand) -> usize {
    match hand {
        Hand::Main => 0,
        Hand::Off => 1,
    }
}
