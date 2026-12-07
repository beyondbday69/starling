// Aim-by-crosshair: the "aiming bot" cursor for the world panel.
//
// The panel floats in the world, so there is no free mouse cursor over
// it. Instead the player aims the crosshair at the panel - the slot
// under the crosshair is the active one, and a tap/click clicks that
// slot. All of it is the panel's inverse mapping evaluated at the
// centre of the screen, plus the vanilla inventory's slot layout.

use crate::panel::{Panel, Viewport, GUI_H, GUI_W};
use crate::vec3::{Basis, Vec3};

/// The GUI point currently under the crosshair, if the player is aiming
/// at the panel at all.
pub fn crosshair_gui(
    viewport: &Viewport,
    camera_pos: Vec3,
    camera: Basis,
    panel: &Panel,
) -> Option<(f32, f32)> {
    viewport.screen_to_gui(
        camera_pos,
        camera,
        panel,
        (viewport.width_px / 2.0, viewport.height_px / 2.0),
    )
}

/// One inventory slot, addressed the way the game addresses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotRef {
    /// Armour slots, head to boots.
    Armor(u8),
    /// The 2x2 crafting grid, row-major.
    CraftInput(u8),
    CraftResult,
    /// Main inventory: index 0..27 (row-major from the top row).
    Main(u8),
    /// Hotbar: index 0..9.
    Hotbar(u8),
    /// The offhand slot.
    Offhand,
}

/// Slot rectangles of the vanilla inventory panel, GUI units:
/// (SlotRef, x, y) of each slot's top-left corner; slots are 18px pitch,
/// 16px face. Kept as data so the creative tab can reuse the same shape.
fn slot_origins() -> [ (SlotRef, f32, f32); 46 ] {
    let mut out = [(SlotRef::Offhand, 0.0, 0.0); 46];
    let mut i = 0;
    let mut push = |s: SlotRef, x: f32, y: f32| {
        out[i] = (s, x, y);
        i += 1;
    };
    // Armour: x 8, y 8/26/44/62.
    for a in 0..4u8 {
        push(SlotRef::Armor(a), 8.0, 8.0 + 18.0 * a as f32);
    }
    // Offhand sits beside the armour column.
    push(SlotRef::Offhand, 77.0, 62.0);
    // Crafting 2x2 at x 98/116, y 18/36; result at 154, 28.
    for r in 0..2u8 {
        for c in 0..2u8 {
            push(
                SlotRef::CraftInput(r * 2 + c),
                98.0 + 18.0 * c as f32,
                18.0 + 18.0 * r as f32,
            );
        }
    }
    push(SlotRef::CraftResult, 154.0, 28.0);
    // Main inventory: 3 rows of 9 at y 84/102/120, x from 8.
    for r in 0..3u8 {
        for c in 0..9u8 {
            push(
                SlotRef::Main(r * 9 + c),
                8.0 + 18.0 * c as f32,
                84.0 + 18.0 * r as f32,
            );
        }
    }
    // Hotbar row at y 142.
    for c in 0..9u8 {
        push(SlotRef::Hotbar(c), 8.0 + 18.0 * c as f32, 142.0);
    }
    out
}

/// The slot under a GUI point, or `None` in the gaps between slots -
/// aiming at a gap selects nothing, exactly like hovering a gap with a
/// mouse.
pub fn slot_at(gui: (f32, f32)) -> Option<SlotRef> {
    if gui.0 < 0.0 || gui.0 > GUI_W || gui.1 < 0.0 || gui.1 > GUI_H {
        return None;
    }
    for (slot, x, y) in slot_origins() {
        if gui.0 >= x && gui.0 < x + 16.0 && gui.1 >= y && gui.1 < y + 16.0 {
            return Some(slot);
        }
    }
    None
}

/// The slot the crosshair is aiming at right now - the composition the
/// glue calls once per frame while the inventory is open.
pub fn aimed_slot(
    viewport: &Viewport,
    camera_pos: Vec3,
    camera: Basis,
    panel: &Panel,
) -> Option<SlotRef> {
    slot_at(crosshair_gui(viewport, camera_pos, camera, panel)?)
}

/// The menu-order index of a slot, as the game's container clicks
/// address them: 0 craft result, 1..5 crafting grid, 5..9 armour,
/// 9..36 main inventory, 36..45 hotbar, 45 offhand.
pub fn menu_slot_index(slot: SlotRef) -> usize {
    match slot {
        SlotRef::CraftResult => 0,
        SlotRef::CraftInput(i) => 1 + i as usize,
        SlotRef::Armor(i) => 5 + i as usize,
        SlotRef::Main(i) => 9 + i as usize,
        SlotRef::Hotbar(i) => 36 + i as usize,
        SlotRef::Offhand => 45,
    }
}

#[cfg(test)]
mod tests;
