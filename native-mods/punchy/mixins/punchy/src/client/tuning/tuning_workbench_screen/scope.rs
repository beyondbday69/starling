//! Port of `TuningWorkbenchScreen$Scope`: how broadly a workbench
//! edit applies.

//! The scope of a tuning edit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    /// Only the exact item.
    Specific,
    /// The item's group.
    #[default]
    Group,
    /// Every item of the type.
    Type,
    /// Global.
    Global,
}

impl Scope {
    pub fn next(self) -> Self {
        match self {
            Self::Specific => Self::Group,
            Self::Group => Self::Type,
            Self::Type => Self::Global,
            Self::Global => Self::Specific,
        }
    }
}
