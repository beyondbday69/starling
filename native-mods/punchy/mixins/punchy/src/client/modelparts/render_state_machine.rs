//! Port of `punchy.client.modelparts.RenderStateMachine`: the
//! render lifecycle of a model-parts set — resources load, the
//! set becomes renderable, and a reload tears it down; a set
//! renders only in the Ready state, so a half-loaded model
//! never draws.

/// The render state of a model-parts set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RenderState {
    #[default]
    Unloaded,
    Loading,
    Ready,
    Failed,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderStateMachine {
    pub state: RenderState,
}

impl RenderStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin_load(&mut self) {
        self.state = RenderState::Loading;
    }

    pub fn finish_load(&mut self, ok: bool) {
        self.state = if ok {
            RenderState::Ready
        } else {
            RenderState::Failed
        };
    }

    pub fn unload(&mut self) {
        self.state = RenderState::Unloaded;
    }

    pub fn renderable(&self) -> bool {
        self.state == RenderState::Ready
    }
}
