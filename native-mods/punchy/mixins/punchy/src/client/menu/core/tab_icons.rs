//! Port of `punchy.client.menu.core.TabIcons`: the tab icons — one
//! texture per menu tab, from `textures/gui/menu/tabs/`.

//! The icon texture for a tab id.
pub fn icon_for(tab_id: &str) -> Option<&'static str> {
    Some(match tab_id {
        "general" => "punchy:textures/gui/menu/tabs/sliders.png",
        "movement" => "punchy:textures/gui/menu/tabs/chevrons.png",
        "effects" => "punchy:textures/gui/menu/tabs/spark.png",
        "world" => "punchy:textures/gui/menu/tabs/cube.png",
        "compat" => "punchy:textures/gui/menu/tabs/link.png",
        "blacklist" => "punchy:textures/gui/menu/tabs/ban.png",
        "mix" => "punchy:textures/gui/menu/tabs/layers.png",
        "custom" => "punchy:textures/gui/menu/tabs/grid.png",
        "profiles" => "punchy:textures/gui/menu/tabs/stack.png",
        "tuning" => "punchy:textures/gui/menu/tabs/toggles.png",
        _ => return None,
    })
}
