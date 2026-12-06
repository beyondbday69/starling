//! Port of `punchy.client.debug.PunchyDebug` (68 lines): the debug-
//! position state — Java's mutable statics become one struct, held in
//! a thread-local so the command, keybind and tuning-IO ports share
//! the same instance the way Java's statics are shared. Field order
//! and defaults are Java's (positions/rotations/pivots 0, scales 1).

use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq)]
pub struct PunchyDebugState {
    pub debug_position_enabled: bool,
    pub debug_offhand_flow: bool,
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub rot_x: f32,
    pub rot_y: f32,
    pub rot_z: f32,
    pub scale: f32,
    pub arm_r_pos: [f32; 3],
    pub arm_r_rot: [f32; 3],
    pub arm_l_pos: [f32; 3],
    pub arm_l_rot: [f32; 3],
    pub arm_l_scale: [f32; 3],
    pub arm_r_scale: [f32; 3],
    pub item_r_pos: [f32; 3],
    pub item_r_rot: [f32; 3],
    pub item_r_scale: [f32; 3],
    pub item_l_pos: [f32; 3],
    pub item_l_rot: [f32; 3],
    pub item_l_scale: [f32; 3],
    pub item_r_pivot: [f32; 3],
    pub item_l_pivot: [f32; 3],
    pub show_grip_pivot: bool,
}

impl Default for PunchyDebugState {
    fn default() -> Self {
        Self {
            debug_position_enabled: false,
            debug_offhand_flow: false,
            pos_x: 0.0,
            pos_y: 0.0,
            pos_z: 0.0,
            rot_x: 0.0,
            rot_y: 0.0,
            rot_z: 0.0,
            scale: 1.0,
            arm_r_pos: [0.0; 3],
            arm_r_rot: [0.0; 3],
            arm_l_pos: [0.0; 3],
            arm_l_rot: [0.0; 3],
            arm_l_scale: [1.0; 3],
            arm_r_scale: [1.0; 3],
            item_r_pos: [0.0; 3],
            item_r_rot: [0.0; 3],
            item_r_scale: [1.0; 3],
            item_l_pos: [0.0; 3],
            item_l_rot: [0.0; 3],
            item_l_scale: [1.0; 3],
            item_r_pivot: [0.0; 3],
            item_l_pivot: [0.0; 3],
            show_grip_pivot: false,
        }
    }
}

impl PunchyDebugState {
    /// Java's `POS_X/Y/Z` as one triple (the `/punchy pos` target).
    pub fn pos(&self) -> [f32; 3] {
        [self.pos_x, self.pos_y, self.pos_z]
    }
    pub fn set_pos(&mut self, pos: [f32; 3]) {
        self.pos_x = pos[0];
        self.pos_y = pos[1];
        self.pos_z = pos[2];
    }
    /// Java's `ROT_X/Y/Z` as one triple (the `/punchy rot` target).
    pub fn rot(&self) -> [f32; 3] {
        [self.rot_x, self.rot_y, self.rot_z]
    }
    pub fn set_rot(&mut self, rot: [f32; 3]) {
        self.rot_x = rot[0];
        self.rot_y = rot[1];
        self.rot_z = rot[2];
    }
    /// Java's `setDebugPositionEnabled`: disabling also hides the
    /// grip pivot.
    pub fn set_debug_position_enabled(&mut self, enabled: bool) {
        self.debug_position_enabled = enabled;
        if !enabled {
            self.show_grip_pivot = false;
        }
    }
    /// Java's `toggleDebugPosition`.
    pub fn toggle_debug_position(&mut self) -> bool {
        self.set_debug_position_enabled(!self.debug_position_enabled);
        self.debug_position_enabled
    }
}

thread_local! {
    static STATE: RefCell<PunchyDebugState> = RefCell::new(PunchyDebugState::default());
}

/// Access the shared debug state (Java's statics).
pub fn with_state<R>(f: impl FnOnce(&mut PunchyDebugState) -> R) -> R {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

/// A clone of the shared state.
pub fn snapshot_state() -> PunchyDebugState {
    STATE.with(|state| state.borrow().clone())
}

/// Replace the shared state.
pub fn set_state(state: PunchyDebugState) {
    STATE.with(|slot| *slot.borrow_mut() = state);
}

/// Java's `PunchyDebug.toggleDebugPosition()` on the shared state.
pub fn toggle_debug_position() -> bool {
    with_state(|state| state.toggle_debug_position())
}

/// Java's `PunchyDebug.setDebugPositionEnabled(..)` on the shared state.
pub fn set_debug_position_enabled(enabled: bool) {
    with_state(|state| state.set_debug_position_enabled(enabled));
}
