//! `PreviewState`: the pane's backdrop and its item. `PreviewState.of` decides
//! the size, the model context and the turn; `draw` paints the backdrop and
//! submits the item, which is Minecraft's picture-in-picture renderer's job in
//! the original: the item's model is posed by the pane's yaw and pitch and
//! drawn as the GUI's 3D quads, foil faces over the glint pipeline.

use horizon_client::hud::HudBatch;

use crate::game::Game;
use crate::game::jacaranda::core::ui::{Preview, PreviewBackdrop, View};

use super::gfx;

/// `PreviewState.of`: nothing smaller than eight pixels holds an item.
const SMALLEST: i32 = 8;
/// `PreviewState.of`'s size factor, and the ground view's own.
const SIZE_FACTOR: f32 = 0.58;
const GROUND_FACTOR: f32 = 1.6;
/// `GfxImpl.preview`'s icon is sixteen pixels and grows from `size / 32`.
const ICON: f32 = 16.0;
/// The icon's growth factor at a pane `size` pixels across.
const ICON_GROWTH: f32 = 32.0;

/// What the pane draws, as `PreviewState` carries it.
pub(super) struct PreviewState {
    /// The item model's pixels per unit.
    pub(super) scale: f32,
    pub(super) view: View,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
}

impl PreviewState {
    /// `PreviewState.of`, for a stack that is not empty: the pane is at least
    /// eight pixels each way, and the model's scale follows the pane, the
    /// zoom and the view.
    pub(super) fn of(preview: &Preview, rect: [i32; 4]) -> Option<Self> {
        let [x0, y0, x1, y1] = rect;
        if x1 - x0 < SMALLEST || y1 - y0 < SMALLEST {
            return None;
        }
        let size = (x1 - x0).min(y1 - y0) as f32;
        let ground = if preview.view == View::Ground {
            GROUND_FACTOR
        } else {
            1.0
        };
        Some(Self {
            scale: size * SIZE_FACTOR * preview.zoom * ground,
            view: preview.view,
            yaw: preview.yaw,
            pitch: preview.pitch,
        })
    }
}

/// The pane's item, turned as the pane says, over its backdrop.
pub(in crate::game) fn draw(
    game: &Game<'_>,
    batch: &mut HudBatch,
    preview: &Preview,
    rect: [i32; 4],
    _start: std::time::Instant,
) {
    let [x0, y0, x1, y1] = rect;
    let atlas = &game.gui.atlas;
    backdrop(batch, atlas, preview.backdrop, rect);
    if x1 - x0 < SMALLEST || y1 - y0 < SMALLEST {
        return;
    }
    let stack = gfx::item_stack(game, &preview.item, preview.enchanted);
    if &*stack.item == "minecraft:air" {
        return;
    }
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let Some(state) = PreviewState::of(preview, rect) else {
        return;
    };
    if preview.look.is_none() {
        // An item with no look to judge: the icon itself, `size / 32` larger
        // than the sixteen-pixel cell it is drawn at (`GfxImpl.preview`).
        let size = (x1 - x0).min(y1 - y0) as f32;
        let scale = (size / ICON_GROWTH).max(1.0);
        let at = batch.vertices.len();
        game.draw_item_model(batch, &stack, cx - ICON / 2.0, cy - ICON / 2.0);
        batch.scale_since(at, cx, cy, scale, scale);
        return;
    }
    let owner = game.player_owner(Some(&stack));
    let resolved = game.resolve_item(&stack, gfx::view_context(state.view), Some(&owner), 0);
    if resolved.is_empty() {
        return;
    }
    // `PictureInPictureRenderer`: `scale(1, -1, -1)` about the pane's centre,
    // then the item's yaw and pitch.
    let pose = glam::Mat4::from_translation(glam::Vec3::new(cx, cy, 0.0))
        * glam::Mat4::from_scale(glam::Vec3::new(state.scale, -state.scale, -state.scale))
        * glam::Mat4::from_rotation_x(state.pitch.to_radians())
        * glam::Mat4::from_rotation_y(state.yaw.to_radians());
    let mut verts = Vec::new();
    game.submit_item_unlit(&resolved, pose, gfx::PREVIEW_LIGHT, &mut verts);
    gfx::emit_posed(batch, verts, [x0 as f32, y0 as f32, x1 as f32, y1 as f32]);
}

/// The pane's backdrop (`GfxImpl.preview`'s three): a lit grid, a gradient or
/// the night sky with its stars.
fn backdrop(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    backdrop: PreviewBackdrop,
    [x0, y0, x1, y1]: [i32; 4],
) {
    // The batch's colour packing, from `0xAARRGGBB`.
    let colour = gfx::hud_color;
    match backdrop {
        PreviewBackdrop::Light => {
            let (fill, grid) = gfx::backdrop_color(PreviewBackdrop::Light);
            batch.fill(
                atlas,
                x0 as f32,
                y0 as f32,
                (x1 - x0) as f32,
                (y1 - y0) as f32,
                colour(fill),
            );
            let mut x = x0 + 8;
            while x < x1 {
                batch.fill(
                    atlas,
                    x as f32,
                    y0 as f32,
                    1.0,
                    (y1 - y0) as f32,
                    colour(grid),
                );
                x += 16;
            }
            let mut y = y0 + 8;
            while y < y1 {
                batch.fill(
                    atlas,
                    x0 as f32,
                    y as f32,
                    (x1 - x0) as f32,
                    1.0,
                    colour(grid),
                );
                y += 16;
            }
        }
        PreviewBackdrop::Dark => {
            let (top, bottom) = gfx::backdrop_color(PreviewBackdrop::Dark);
            batch.fill_gradient(
                atlas,
                (x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32),
                colour(top),
                colour(bottom),
            );
        }
        PreviewBackdrop::Night => {
            let (top, bottom) = gfx::backdrop_color(PreviewBackdrop::Night);
            batch.fill_gradient(
                atlas,
                (x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32),
                colour(top),
                colour(bottom),
            );
            // The same star field every time: an LCG seeded once, so the pane
            // does not flicker as it is redrawn.
            let mut seed: u64 = 1_234_567;
            let (width, height) = ((x1 - x0).max(1) as u64, (y1 - y0).max(1) as u64);
            for _ in 0..40 {
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let sx = x0 + ((seed >> 33) % width) as i32;
                let sy = y0 + ((seed >> 13) % height) as i32;
                let alpha = 64 + ((seed >> 7) & 127) as u32;
                batch.fill(
                    atlas,
                    sx as f32,
                    sy as f32,
                    1.0,
                    1.0,
                    colour(alpha << 24 | 0xFF_FFFF),
                );
            }
        }
    }
}
