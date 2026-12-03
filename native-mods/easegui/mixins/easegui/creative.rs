// Game::draw_creative, HEAD: the panel is about to draw.
fn easegui_creative_begin(batch: &mut crate::hud::HudBatch) {
    crate::ui::easegui::begin_container(
        batch.vertices.len(),
        "creative_inventory",
        (batch.width, batch.height),
    );
}
