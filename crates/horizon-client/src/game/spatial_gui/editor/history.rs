//! 100-step undo/redo history for the Spatial GUI visual editor (`EditorHistory.java`).

use crate::game::spatial_gui::config::SpatialGuiConfig;
use crate::game::spatial_gui::profiles::Profile;

const MAX_HISTORY: usize = 100;

/// Undo/redo stack of `Profile` snapshots.
#[derive(Clone, Debug, Default)]
pub struct EditorHistory {
    undo_stack: Vec<Profile>,
    redo_stack: Vec<Profile>,
}

impl EditorHistory {
    pub fn reset(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn checkpoint(&mut self, cfg: &SpatialGuiConfig) {
        let snap = Profile::from_config(cfg);
        if self.undo_stack.last() == Some(&snap) {
            return;
        }
        if self.undo_stack.len() >= MAX_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, cfg: &mut SpatialGuiConfig) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(Profile::from_config(cfg));
        prev.apply_to(cfg);
        true
    }

    pub fn redo(&mut self, cfg: &mut SpatialGuiConfig) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(Profile::from_config(cfg));
        next.apply_to(cfg);
        true
    }
}
