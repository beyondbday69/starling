//! Port of `punchy.client.menu.core.showcase.ClipClock`: the
//! showcase preview's clip clock.

//! A looping clip clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClipClock {
    pub time: f32,
    pub playing: bool,
}

impl ClipClock {
    pub fn advance(&mut self, dt: f32, length: f32, speed: f32) {
        if !self.playing || length <= 0.0 {
            return;
        }
        self.time = (self.time + dt * speed).rem_euclid(length);
    }
}
