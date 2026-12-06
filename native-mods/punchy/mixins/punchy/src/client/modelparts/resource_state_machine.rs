//! Port of `punchy.client.modelparts.ResourceStateMachine`:
//! the resource lifecycle behind the render state — a set's
//! files are discovered, parsed and linked (geometry →
//! animations → definitions); a failure at any step marks the
//! set failed with the step recorded, for the log line Java
//! prints on a bad pack file.

/// The resource step a set is at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResourceStep {
    #[default]
    Discovered,
    GeometryParsed,
    AnimationsParsed,
    Linked,
    Failed,
}

#[derive(Clone, Debug, Default)]
pub struct ResourceStateMachine {
    pub step: ResourceStep,
    pub failed_at: Option<ResourceStep>,
}

impl ResourceStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn advance(&mut self, ok: bool) {
        if !ok {
            self.failed_at = Some(self.step);
            self.step = ResourceStep::Failed;
            return;
        }
        self.step = match self.step {
            ResourceStep::Discovered => ResourceStep::GeometryParsed,
            ResourceStep::GeometryParsed => ResourceStep::AnimationsParsed,
            ResourceStep::AnimationsParsed => ResourceStep::Linked,
            other => other,
        };
    }

    pub fn linked(&self) -> bool {
        self.step == ResourceStep::Linked
    }
}
