//! Port of `punchy.client.menu.core.UiIcons`: small UI icon
//! textures (face/keycap/help family).

//! Icon texture by name.
pub fn icon_for(name: &str) -> Option<&'static str> {
    Some(match name {
        "face" => "punchy:textures/gui/menu/tabs/face.png",
        "keycap" => "punchy:textures/gui/menu/tabs/keycap.png",
        "help" => "punchy:textures/gui/menu/tabs/help.png",
        "hexagon" => "punchy:textures/gui/menu/tabs/hexagon.png",
        _ => return None,
    })
}
