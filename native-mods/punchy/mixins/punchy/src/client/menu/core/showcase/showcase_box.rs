//! Port of `punchy.client.menu.core.showcase.ShowcaseBox`: the
//! preview's bounding box.

//! An axis-aligned box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowcaseBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl ShowcaseBox {
    pub fn around(center: [f32; 3], size: f32) -> Self {
        let half = size / 2.0;
        Self {
            min: [center[0] - half, center[1] - half, center[2] - half],
            max: [center[0] + half, center[1] + half, center[2] + half],
        }
    }

    pub fn contains(&self, p: [f32; 3]) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] && p[i] <= self.max[i])
    }
}
