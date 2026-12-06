//! Port of `punchy.client.tuning.TuningWorkbenchScreen`: the tuning
//! workbench's model — scope (what is being tuned), the selected
//! editor target, and its float sliders. Java's class is mostly the
//! screen shell over these; the inner classes are the submodules.

pub mod editor_target;
pub mod float_slider;
pub mod scope;

pub use editor_target::EditorTarget;
pub use float_slider::FloatSlider;
pub use scope::Scope;

/// The workbench's state.
#[derive(Clone, Debug, Default)]
pub struct Workbench {
    pub scope: Scope,
    pub target: EditorTarget,
    pub sliders: Vec<FloatSlider>,
}

impl Workbench {
    /// The standard slider set for a pose value (Java's workbench
    /// builds one slider per editable float).
    pub fn for_values(values: &[(String, f32, f32, f32)]) -> Self {
        Self {
            scope: Scope::default(),
            target: EditorTarget::default(),
            sliders: values
                .iter()
                .map(|(name, v, min, max)| FloatSlider::new(name, *v, *min, *max))
                .collect(),
        }
    }
}
