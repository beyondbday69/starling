//! Port of `punchy.client.api.ItemDraws`: the `drawItem`
//! handlers — registered code that takes over drawing a held
//! item completely.
//!
//! RENDER-SUBMISSION BOUNDARY (Stage 4b): in Java a handler
//! receives the live `PoseStack`, the buffer sink, light and
//! overlay, and submits vertices itself. This port has no host
//! render hook for foreign draw submission (the same frozen
//! boundary Stage 3/4b document), so the pose stack and sink
//! are carried as the Stage 3 `TransformablePart`s the public
//! `ItemDraw` trait exposes, and a handler can only be invoked
//! by glue inside the host's render hook. This module ports
//! the registry walk and the decision faithfully — `any()` and
//! `draw()` answer exactly as Java's do — and nothing here
//! fakes rendering: a handler returning true means "the handler
//! claims this draw", and the integrator must only call `draw`
//! from a context where the parts are live.
//!
//! Java's single shared `Now` object (mutated per call, handed
//! to every handler) becomes a fresh `Now` value per `draw`
//! call — handlers cannot observe the reuse, and the values
//! are identical.

use crate::api::punchy_api::ItemDraw;
use crate::client::access::transformable_part::TransformablePart;
use crate::client::animation::data::mat4::Mat4;
use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};
use crate::config::punchy_config::PunchyConfig;

use super::kind;
use super::kinds;

/// Java's `ItemDraws.Now`: the `ItemDraw` one `draw` call
/// hands to its handlers.
#[derive(Clone)]
pub struct Now {
    pub stack: ItemSnapshot,
    pub player: PlayerSnapshot,
    pub left_arm: bool,
    pub partial_tick: f32,
    /// The pose-stack part (Stage 4b boundary, see the module
    /// doc); `None` when the glue has no live part.
    pub pose_stack: Option<TransformablePart>,
    /// The buffer-sink part; `None` likewise.
    pub sink: Option<TransformablePart>,
    pub light: i32,
    pub overlay: i32,
    pub display_context: String,
}

impl ItemDraw for Now {
    fn stack(&self) -> &ItemSnapshot {
        &self.stack
    }

    fn player(&self) -> &PlayerSnapshot {
        &self.player
    }

    fn left_arm(&self) -> bool {
        self.left_arm
    }

    fn partial_tick(&self) -> f32 {
        self.partial_tick
    }

    fn pose_stack(&self) -> Option<&TransformablePart> {
        self.pose_stack.as_ref()
    }

    fn sink(&self) -> Option<&TransformablePart> {
        self.sink.as_ref()
    }

    fn light(&self) -> i32 {
        self.light
    }

    fn overlay(&self) -> i32 {
        self.overlay
    }

    fn display_context(&self) -> String {
        self.display_context.clone()
    }

    /// Java's `matrix(dest)`: write the arm's current item
    /// matrix into `dest` and return it (Java's
    /// `ArmPoses.currentItemMatrix`). The arm-pose group's
    /// hook supplies the matrix; without one, `dest` is
    /// returned unchanged.
    fn matrix(&self, dest: Mat4) -> Mat4 {
        current_item_matrix(self.left_arm).unwrap_or(dest)
    }
}

/// The arm-pose hook behind `Now::matrix`, installed by the
/// integrator (the arm-poses group owns the current matrices).
static MATRIX_HOOK: std::sync::Mutex<Option<fn(bool) -> Option<Mat4>>> =
    std::sync::Mutex::new(None);

/// Install the `currentItemMatrix` hook.
pub fn set_matrix_hook(hook: fn(bool) -> Option<Mat4>) {
    *MATRIX_HOOK.lock().unwrap_or_else(|e| e.into_inner()) = Some(hook);
}

fn current_item_matrix(left_arm: bool) -> Option<Mat4> {
    let hook = *MATRIX_HOOK.lock().unwrap_or_else(|e| e.into_inner());
    hook.and_then(|hook| hook(left_arm))
}

/// Java's `ItemDraws.any()`: any draw handlers registered.
pub fn any() -> bool {
    !kinds::DRAW_ITEM.is_empty()
}

/// Java's `ItemDraws.draw(...)`: offer the draw to every
/// handler in registry order; true when one claims it (the
/// caller then skips its own draw).
#[allow(clippy::too_many_arguments)]
pub fn draw(
    stack: &ItemSnapshot,
    player: &PlayerSnapshot,
    left_arm: bool,
    partial_tick: f32,
    pose_stack: Option<TransformablePart>,
    sink: Option<TransformablePart>,
    light: i32,
    overlay: i32,
    display_context: &str,
    config: &PunchyConfig,
) -> bool {
    let now = Now {
        stack: stack.clone(),
        player: player.clone(),
        left_arm,
        partial_tick,
        pose_stack,
        sink,
        light,
        overlay,
        display_context: display_context.to_string(),
    };
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::DRAW_ITEM.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(true) = kind::call(&kinds::DRAW_ITEM, &reg, |handler| handler(&now)) {
            return true;
        }
    }
    false
}
