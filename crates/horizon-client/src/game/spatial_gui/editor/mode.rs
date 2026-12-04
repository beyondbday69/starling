//! Visual editor mode state (`EditorMode.java`).

/// Tracks whether the 3D Spatial GUI visual editor is active and its view/cursor toggles.
#[derive(Clone, Debug, Default)]
pub struct EditorMode {
    pub active: bool,
    pub cursor_free: bool,
    pub grid_enabled: bool,
    pub preview_mode: bool,
}

impl EditorMode {
    pub fn enter(&mut self) {
        self.active = true;
        self.cursor_free = true;
        self.preview_mode = false;
    }

    pub fn exit(&mut self) {
        self.active = false;
        self.cursor_free = false;
        self.preview_mode = false;
    }

    pub fn toggle_mouse_free(&mut self) {
        if self.active {
            self.cursor_free = !self.cursor_free;
        }
    }

    pub fn toggle_grid(&mut self) {
        self.grid_enabled = !self.grid_enabled;
    }

    pub fn toggle_preview(&mut self) {
        self.preview_mode = !self.preview_mode;
    }
}
