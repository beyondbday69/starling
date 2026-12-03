// RETURN of draw_inventory / draw_creative: ease what the panel drew.
fn easegui_container_end(batch: &mut crate::hud::HudBatch) {
    let size = (batch.width, batch.height);
    crate::ui::easegui::end_container(&mut batch.vertices, size);
}
