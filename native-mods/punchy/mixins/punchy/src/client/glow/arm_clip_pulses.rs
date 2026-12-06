//! Port of `punchy.client.glow.ArmClipPulses`: the pulse
//! channel between the animation engine and the glow/overlay
//! passes — clips drive named pulses (the cake's flame flicker,
//! an overlay's intensity) as `pulse:<channel>` entries in the
//! channel map the caller hands in each frame (fed from clip
//! channel data by the engine glue); the pulses are read by
//! name here and decay when no clip drives them.

use std::collections::HashMap;

/// The frame's clip pulses, by channel name.
#[derive(Clone, Debug, Default)]
pub struct ArmClipPulses {
    pulses: HashMap<String, f32>,
}

impl ArmClipPulses {
    pub fn new() -> Self {
        Self::default()
    }

    /// Read a channel (0 when undriven).
    pub fn get(&self, channel: &str) -> f32 {
        self.pulses.get(channel).copied().unwrap_or(0.0)
    }

    /// Take this frame's channels: entries named
    /// `pulse:<channel>`.
    pub fn update(&mut self, channels: &HashMap<String, f32>, dt_seconds: f32) {
        let mut driven: HashMap<String, f32> = HashMap::new();
        for (name, value) in channels {
            if let Some(channel) = name.strip_prefix("pulse:") {
                driven.insert(channel.to_string(), *value);
            }
        }
        // Undriven channels decay toward 0 (Java's pulse falloff).
        let decay = (1.0 - dt_seconds * 6.0).clamp(0.0, 1.0);
        self.pulses.retain(|_, value| {
            *value *= decay;
            *value > 0.001
        });
        self.pulses.extend(driven);
    }
}
