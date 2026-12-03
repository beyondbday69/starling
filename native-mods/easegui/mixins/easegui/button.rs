// ui::button, HEAD: remember where this button's vertices start.
fn easegui_button_begin(batch: &mut crate::hud::HudBatch, x: f32, y: f32, w: f32, h: f32) {
    crate::ui::easegui::begin(
        batch.vertices.len(),
        crate::ui::easegui_core::category::WidgetCategory::ButtonLike,
        [x, y, w, h],
        (batch.width / batch.scale, batch.height / batch.scale),
    );
}
