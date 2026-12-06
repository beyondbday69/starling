//! Port of `punchy.client.menu.core.ui.UndoStack`: undo/redo over
//! field patches.

use crate::client::menu::core::field_patch::FieldPatch;

/// An undo stack of patches (each entry knows its inverse).
#[derive(Clone, Debug, Default)]
pub struct UndoStack {
    undo: Vec<(FieldPatch, FieldPatch)>,
    redo: Vec<(FieldPatch, FieldPatch)>,
}

impl UndoStack {
    /// Record an applied patch with its inverse.
    pub fn push(&mut self, patch: FieldPatch, inverse: FieldPatch) {
        self.undo.push((patch, inverse));
        self.redo.clear();
    }

    /// Pop the patch to apply for an undo (its inverse).
    pub fn undo(&mut self) -> Option<FieldPatch> {
        let (patch, inverse) = self.undo.pop()?;
        self.redo.push((patch, inverse.clone()));
        Some(inverse)
    }

    /// Pop the patch to apply for a redo (the original).
    pub fn redo(&mut self) -> Option<FieldPatch> {
        let (patch, inverse) = self.redo.pop()?;
        self.undo.push((patch.clone(), inverse));
        Some(patch)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}
