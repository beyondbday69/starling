//! Port of `punchy.client.menu.core.showcase.ShowcaseCamera`: the
//! preview camera (orbit yaw/pitch + distance).

//! The showcase camera.
#[derive(Clone, Copy, Debug)]
pub struct ShowcaseCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl Default for ShowcaseCamera {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            distance: 3.0,
        }
    }
}

impl ShowcaseCamera {
    pub fn orbit(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw += dyaw;
        self.pitch = (self.pitch + dpitch).clamp(-89.0, 89.0);
    }

    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance + delta).clamp(0.5, 10.0);
    }
}
