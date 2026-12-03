// Title::draw_with_items, RETURN: the last button's draw is over.
fn easegui_title_close(batch: &mut crate::hud::HudBatch) {
    crate::ui::easegui::close_pending(&mut batch.vertices);
}
