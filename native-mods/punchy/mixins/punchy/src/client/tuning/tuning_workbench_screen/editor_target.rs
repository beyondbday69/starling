//! Port of `TuningWorkbenchScreen$EditorTarget`: what the workbench
//! is editing.

//! The workbench's edit target.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorTarget {
    #[default]
    GlobalArm,
    GlobalItem,
    ItemGroup,
    ItemSpecific,
    EmptyHand,
}

impl EditorTarget {
    /// Cycle to the next target (Java's cycle-kind key).
    pub fn next(self) -> Self {
        match self {
            Self::GlobalArm => Self::GlobalItem,
            Self::GlobalItem => Self::ItemGroup,
            Self::ItemGroup => Self::ItemSpecific,
            Self::ItemSpecific => Self::EmptyHand,
            Self::EmptyHand => Self::GlobalArm,
        }
    }
}
