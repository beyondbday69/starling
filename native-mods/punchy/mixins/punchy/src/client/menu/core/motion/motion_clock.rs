//! Port of `punchy.client.menu.core.motion.MotionClock`: the
//! menu's animation clock (seconds, injectable for tests).

//! A clock over seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct MotionClock {
    pub now: f64,
}

impl MotionClock {
    pub fn advance(&mut self, dt: f64) {
        self.now += dt.max(0.0);
    }
}
