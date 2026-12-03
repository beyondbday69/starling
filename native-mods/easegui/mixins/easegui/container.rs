// Game::draw_inventory / draw_creative, HEAD: the panel is about to draw.
fn easegui_container_begin(batch: &mut crate::hud::HudBatch) {
    crate::ui::easegui::begin_container(
        batch.vertices.len(),
        "survival_inventory",
        (batch.width, batch.height),
    );
}
