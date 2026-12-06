//! Port of `punchy.client.menu.core.motion.Spring`: a damped
//! spring toward a target (the menu's panel/row motion).

//! A scalar spring.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            stiffness: 170.0,
            damping: 22.0,
        }
    }

    pub fn step(&mut self, dt: f32) {
        let force = (self.target - self.value) * self.stiffness - self.velocity * self.damping;
        self.velocity += force * dt;
        self.value += self.velocity * dt;
    }

    pub fn settled(&self) -> bool {
        (self.target - self.value).abs() < 0.001 && self.velocity.abs() < 0.001
    }
}
