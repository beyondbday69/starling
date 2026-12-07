// A click on 3D GUI's settings page: change the setting and keep it.
fn gui3d_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::gui3d_glue as glue;
    if mod_id != glue::ID {
        return;
    }
    let mut settings = glue::settings(|key| game.native_setting(glue::ID, key));
    settings.click(button);
    for (key, value) in settings.stored() {
        game.native_set_setting(glue::ID, key, &value);
    }
}
