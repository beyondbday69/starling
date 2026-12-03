// Title::draw_with_items, before the main-menu button loop's `widgets::record`
// (ordinal 1; ordinal 0 is the "not affiliated" notice): a button is about to draw.
fn easegui_title_button(batch: &mut crate::hud::HudBatch, x: f32, y: f32, bw: f32, w: f32, h: f32) {
    crate::ui::easegui::begin_pending(&mut batch.vertices, [x, y, bw, 20.0], (w, h));
}
