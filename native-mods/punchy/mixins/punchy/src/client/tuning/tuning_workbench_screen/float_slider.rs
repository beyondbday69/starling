//! Port of `TuningWorkbenchScreen$FloatSlider`: a float slider with
//! a name, range and step, used by the workbench for pose values.

//! One workbench float slider.
#[derive(Clone, Debug, PartialEq)]
pub struct FloatSlider {
    pub name: String,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
}

impl FloatSlider {
    pub fn new(name: &str, value: f32, min: f32, max: f32) -> Self {
        Self {
            name: name.to_string(),
            value: value.clamp(min, max),
            min,
            max,
            step: (max - min) / 100.0,
        }
    }

    /// Set from a 0..=1 fraction of the range (the drag position).
    pub fn set_fraction(&mut self, fraction: f32) {
        self.value = self.min + (self.max - self.min) * fraction.clamp(0.0, 1.0);
    }

    pub fn fraction(&self) -> f32 {
        if self.max <= self.min {
            return 0.0;
        }
        (self.value - self.min) / (self.max - self.min)
    }

    /// Nudge by whole steps (the increase/decrease keys).
    pub fn nudge(&mut self, steps: i32) {
        self.value = (self.value + self.step * steps as f32).clamp(self.min, self.max);
    }
}
