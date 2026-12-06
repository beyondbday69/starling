//! Port of `punchy.client.animation.AnimationSoundCursor`: tracks where
//! the previous frame's sound scan stopped, so each frame plays exactly
//! the sound effects in the newly entered span of the clip — handling a
//! new playback (restart at the entry time), a clip change, a loop wrap
//! (two ranges), and a lead-in clip whose sounds were already scanned
//! (start from zero instead of the entry time).
//!
//! Java identifies clips by object identity; the Rust port identifies them
//! by the clip's name plus the playback id, which is the same distinction
//! at every call site (a replayed clip is a new playback id).

/// One span of clip time to scan for sound effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub start: f32,
    pub end: f32,
    pub include_start: bool,
}

/// The result of advancing the cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub new_playback: bool,
    pub ranges: Vec<Range>,
}

#[derive(Clone, Debug, Default)]
pub struct AnimationSoundCursor {
    initialized: bool,
    last_clip: Option<String>,
    last_playback_id: i64,
    last_time: f32,
    lead_in_clip: Option<String>,
    lead_in_playback: i64,
}

impl AnimationSoundCursor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `includeLeadIn`: the next advance for this clip/playback
    /// starts scanning at 0 instead of the entry time.
    pub fn include_lead_in(&mut self, clip: &str, playback_id: i64) {
        self.lead_in_clip = Some(clip.to_string());
        self.lead_in_playback = playback_id;
    }

    /// Java's `advance`.
    pub fn advance(
        &mut self,
        clip: &str,
        playback_id: i64,
        entry_time: f32,
        current_time: f32,
        length: f32,
    ) -> Step {
        let new_playback = !self.initialized || playback_id != self.last_playback_id;
        let clip_changed = self.last_clip.as_deref() != Some(clip);
        let lead_in = new_playback
            && self.lead_in_clip.as_deref() == Some(clip)
            && playback_id == self.lead_in_playback;
        self.lead_in_clip = None;
        let from = if lead_in {
            0.0
        } else if !new_playback && !clip_changed {
            self.last_time
        } else {
            entry_time
        };
        let ranges = if current_time < from {
            // Wrapped (loop): the tail of the clip, then the head.
            vec![
                Range {
                    start: from,
                    end: length,
                    include_start: false,
                },
                Range {
                    start: 0.0,
                    end: current_time,
                    include_start: true,
                },
            ]
        } else {
            vec![Range {
                start: from,
                end: current_time,
                include_start: new_playback && from == 0.0,
            }]
        };
        self.initialized = true;
        self.last_clip = Some(clip.to_string());
        self.last_playback_id = playback_id;
        self.last_time = current_time;
        Step {
            new_playback,
            ranges,
        }
    }

    /// Java's `reset`.
    pub fn reset(&mut self) {
        self.initialized = false;
        self.last_clip = None;
        self.lead_in_clip = None;
        self.last_time = 0.0;
    }
}
