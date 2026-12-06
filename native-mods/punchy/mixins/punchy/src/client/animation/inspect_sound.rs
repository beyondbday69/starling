//! Port of `punchy.client.animation.InspectSound`: an inspect request is
//! remembered for one second; when the intent coordinator flushes in that
//! window, the playback that starts is marked as the inspect playback, so
//! the inspect sound (Stage 6) plays for exactly that playback.
//!
//! Java keeps this in statics with `System.nanoTime`; the Rust port keeps
//! the same state in the struct the manager owns, with an injected
//! monotonic clock (seconds) so tests drive it without sleeping.

/// How long a request stays pending, in seconds (Java: 1_000_000_000 ns).
pub const PENDING_SECONDS: f64 = 1.0;

#[derive(Clone, Debug, Default)]
pub struct InspectSound {
    pending_since: Option<f64>,
    playback: i64,
}

impl InspectSound {
    pub fn new() -> Self {
        Self {
            pending_since: None,
            playback: -1,
        }
    }

    /// Java's `requested`.
    pub fn requested(&mut self, now_seconds: f64) {
        self.pending_since = Some(now_seconds);
    }

    /// Java's `flushed(current)`: called by the coordinator's flush with
    /// the pose handler's current playback id.
    pub fn flushed(&mut self, now_seconds: f64, current_playback: i64) {
        if let Some(since) = self.pending_since.take() {
            if now_seconds - since <= PENDING_SECONDS {
                self.playback = current_playback;
            }
        }
    }

    /// Java's `playing(current)`.
    pub fn playing(&self, current_playback: i64) -> bool {
        self.playback >= 0 && self.playback == current_playback
    }
}
