// totem::Game::item_activation_geometry HEAD (pinned): post-transforms the
// vanilla hand pass's vertices with Punchy's frame pose deltas. Runs
// immediately after `hand_geometry` fills `out` and before any Totem of
// Undying pop animation draws on top — the same point Hold My Items uses.
fn punchy_on_hand_render(
    game: &crate::game::Game<'_>,
    partial: f32,
    out: &mut Vec<horizon_client::mesher::Vertex>,
) {
    game.punchy_render_hands(partial, out);
}
