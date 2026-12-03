// ui::slider, HEAD: remember where this slider's vertices start.
fn easegui_slider_begin(batch: &mut crate::hud::HudBatch, x: f32, y: f32, w: f32) {
    crate::ui::easegui::begin(
        batch.vertices.len(),
        crate::ui::easegui_core::category::WidgetCategory::ButtonLike,
        [x, y, w, 20.0],
        (batch.width / batch.scale, batch.height / batch.scale),
    );
}
