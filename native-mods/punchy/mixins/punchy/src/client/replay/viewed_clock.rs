//! Port of `punchy.client.replay.ViewedClock`: the frame clock that
//! decides how many ticks the viewed player's hands must catch up
//! when a new frame draws them — the same frame drawn twice does
//! nothing, a new player (or a long gap, or a backwards tick) starts
//! over, and a normal frame advances by the tick delta, capped.
//!
//! Java keys the clock by weak references to the player object and
//! the frame's pose-stack object; the port keys by caller-supplied
//! ids (the render boundary assigns them — e.g. entity id and a frame
//! counter).

/// Returned when the same frame is drawn again (`SAME_FRAME`).
pub const SAME_FRAME: i32 = -2;
/// Returned when the viewed hands must start over (`START_OVER`).
pub const START_OVER: i32 = -1;
/// The most ticks one frame may catch up (`MAX_CATCH_UP`).
pub const MAX_CATCH_UP: i32 = 6;
/// The longest real-time gap (ns) that still counts as continuous
/// (`GAP_NANOS`).
pub const GAP_NANOS: i64 = 1_000_000_000;

#[derive(Clone, Debug, Default)]
pub struct ViewedClock {
    player: Option<u64>,
    frame: Option<u64>,
    tick: i32,
    drawn_at: i64,
}

impl ViewedClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `frame(viewed, tickCount, frameKey, nowNanos)`: how
    /// many ticks to advance the viewed hands for this draw
    /// ([`SAME_FRAME`], [`START_OVER`], or 0..=[`MAX_CATCH_UP`]).
    pub fn frame(
        &mut self,
        viewed: Option<u64>,
        tick_count: i32,
        frame_key: Option<u64>,
        now_nanos: i64,
    ) -> i32 {
        match (viewed, frame_key) {
            (Some(viewed), Some(frame_key)) => {
                if self.frame == Some(frame_key) && self.player == Some(viewed) {
                    return SAME_FRAME;
                }
                let same_player = self.player == Some(viewed);
                let gap = now_nanos - self.drawn_at;
                let delta = tick_count - self.tick;
                self.frame = Some(frame_key);
                self.drawn_at = now_nanos;
                self.tick = tick_count;
                if !same_player {
                    self.player = Some(viewed);
                    START_OVER
                } else if (0..=GAP_NANOS).contains(&gap) && (0..=MAX_CATCH_UP).contains(&delta) {
                    delta
                } else {
                    START_OVER
                }
            }
            _ => START_OVER,
        }
    }

    /// Java's `forget()`: drop both keys (the next frame starts over).
    pub fn forget(&mut self) {
        self.player = None;
        self.frame = None;
    }
}
