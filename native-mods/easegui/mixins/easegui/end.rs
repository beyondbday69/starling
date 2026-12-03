// RETURN of ui::button / ui::slider: ease what the draw added.
fn easegui_end(batch: &mut crate::hud::HudBatch) {
    crate::ui::easegui::end(&mut batch.vertices);
}
