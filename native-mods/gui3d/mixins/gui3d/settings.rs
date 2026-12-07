// 3D GUI's settings page: enable, panel distance, panel tilt.
fn gui3d_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::gui3d_glue as glue;
    if mod_id != glue::ID {
        return;
    }
    let game = &*game;
    let settings = glue::settings(|key| game.native_setting(glue::ID, key));
    buttons.extend(settings.labels());
}
