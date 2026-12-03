// title::draw_logo, HEAD (cancellable): the logo draws letter by letter. When the logo
// is not animated the game's own draw runs.
fn easegui_logo(
    atlas: &crate::hud::HudAtlas,
    batch: &mut crate::hud::HudBatch,
    w: f32,
) -> core::ops::ControlFlow<()> {
    if crate::ui::easegui::draw_logo(batch, atlas, w) {
        core::ops::ControlFlow::Break(())
    } else {
        core::ops::ControlFlow::Continue(())
    }
}
