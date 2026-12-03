//! `EaseGUIScreenRegistry.java`, `EaseGUIScreenType.java` and `EaseGUIScreenGroup.java`.
//!
//! The Java registry maps Minecraft `Screen` classes to ids. Starling reports screens
//! by id (`NativeScreenView.id`, plus the vanilla menu type of a container), so
//! [`from_view`] maps those onto the same ids the Java config uses, and a config
//! written by the Java mod keeps its per-screen settings.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenGroup {
    Basic,
    Editors,
    Worlds,
    Containers,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenType {
    pub id: &'static str,
    pub priority: i32,
    pub group: ScreenGroup,
    pub enabled_by_default: bool,
}

const fn t(id: &'static str, priority: i32, group: ScreenGroup) -> ScreenType {
    ScreenType {
        id,
        priority,
        group,
        enabled_by_default: true,
    }
}

/// Anything not registered.
pub const OTHER: ScreenType = ScreenType {
    id: "other",
    priority: i32::MIN,
    group: ScreenGroup::Other,
    enabled_by_default: false,
};

static REGISTERED: &[ScreenType] = &[
    // Vanilla UI screens
    t("title", 1000, ScreenGroup::Basic),
    t("options", 1000, ScreenGroup::Basic),
    t("options_sub", 1000, ScreenGroup::Basic),
    t("pack_selection", 1000, ScreenGroup::Basic),
    t("advancements", 1000, ScreenGroup::Basic),
    t("statistics", 1000, ScreenGroup::Basic),
    t("warning", 1000, ScreenGroup::Basic),
    t("pause", 1000, ScreenGroup::Basic),
    t("confirm_link", 1000, ScreenGroup::Basic),
    t("world_options", 1000, ScreenGroup::Basic),
    t("death", 1000, ScreenGroup::Basic),
    t("social_interactions", 1000, ScreenGroup::Basic),
    // Editors
    t("sign_edit", 1000, ScreenGroup::Editors),
    t("book_edit", 1000, ScreenGroup::Editors),
    t("book_sign", 1000, ScreenGroup::Editors),
    t("book_view", 1000, ScreenGroup::Editors),
    t("command_block_edit", 1000, ScreenGroup::Editors),
    t("structure_block_edit", 1000, ScreenGroup::Editors),
    t("jigsaw_block_edit", 1000, ScreenGroup::Editors),
    // World / multiplayer menus
    t("world_selection", 1000, ScreenGroup::Worlds),
    t("server_selection", 1000, ScreenGroup::Worlds),
    t("realms_main", 1000, ScreenGroup::Worlds),
    t("create_world", 1000, ScreenGroup::Worlds),
    t("create_flat_world", 1000, ScreenGroup::Worlds),
    t("direct_join_server", 1000, ScreenGroup::Worlds),
    t("edit_world", 1000, ScreenGroup::Worlds),
    t("edit_server", 1000, ScreenGroup::Worlds),
    t("edit_game_rules", 1000, ScreenGroup::Worlds),
    t("experiments", 1000, ScreenGroup::Worlds),
    t("connecting", 1000, ScreenGroup::Worlds),
    t("disconnected", 1000, ScreenGroup::Worlds),
    t("server_reconfig", 1000, ScreenGroup::Worlds),
    t("credits", 1000, ScreenGroup::Worlds),
    // Containers / inventories
    t("creative_inventory", 500, ScreenGroup::Containers),
    t("survival_inventory", 500, ScreenGroup::Containers),
    t("anvil", 500, ScreenGroup::Containers),
    t("enchanting_table", 500, ScreenGroup::Containers),
    t("container", 500, ScreenGroup::Containers),
    t("smithing", 500, ScreenGroup::Containers),
    t("dispenser", 500, ScreenGroup::Containers),
    t("beacon", 500, ScreenGroup::Containers),
    t("crafter", 500, ScreenGroup::Containers),
    t("crafting", 500, ScreenGroup::Containers),
    t("brewing_stand", 500, ScreenGroup::Containers),
    t("cartography_table", 500, ScreenGroup::Containers),
    t("furnace", 500, ScreenGroup::Containers),
    t("grindstone", 500, ScreenGroup::Containers),
    t("hopper", 500, ScreenGroup::Containers),
    t("horse_inventory", 500, ScreenGroup::Containers),
    t("lectern", 500, ScreenGroup::Containers),
    t("loom", 500, ScreenGroup::Containers),
    t("shulker_box", 500, ScreenGroup::Containers),
    t("stonecutter", 500, ScreenGroup::Containers),
    t("other_containers", 100, ScreenGroup::Containers),
    // The mod's own settings screens
    t("ease_gui_config", 100, ScreenGroup::Other),
];

pub fn registered_types() -> &'static [ScreenType] {
    REGISTERED
}

pub fn by_id(id: &str) -> Option<&'static ScreenType> {
    REGISTERED.iter().find(|s| s.id == id)
}

/// The screen type of a Starling screen view: `id` is `NativeScreenView.id`, `menu` the
/// vanilla menu type of a server-opened container (`minecraft:anvil`, ...).
pub fn from_view(id: &str, menu: Option<&str>) -> &'static ScreenType {
    let resolved = match id {
        "world_select" => "world_selection",
        "world_create" | "world_create_buffet" => "create_world",
        "world_create_flat" => "create_flat_world",
        "world_edit" => "edit_world",
        "multiplayer" => "server_selection",
        "add_server" | "edit_server" => "edit_server",
        "direct_connect" => "direct_join_server",
        "paused" => "pause",
        "inventory" => match menu {
            Some(m) => container_for_menu(m),
            None => "survival_inventory",
        },
        other => other,
    };
    by_id(resolved).unwrap_or(&OTHER)
}

fn container_for_menu(menu: &str) -> &'static str {
    let name = menu.strip_prefix("minecraft:").unwrap_or(menu);
    match name {
        "anvil" => "anvil",
        "enchantment" => "enchanting_table",
        "smithing" => "smithing",
        "beacon" => "beacon",
        "crafter_3x3" => "crafter",
        "crafting" => "crafting",
        "brewing_stand" => "brewing_stand",
        "cartography_table" => "cartography_table",
        "furnace" | "blast_furnace" | "smoker" => "furnace",
        "grindstone" => "grindstone",
        "hopper" => "hopper",
        "lectern" => "lectern",
        "loom" => "loom",
        "shulker_box" => "shulker_box",
        "stonecutter" => "stonecutter",
        "generic_3x3" => "dispenser",
        n if n.starts_with("generic_9x") => "container",
        _ => "other_containers",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<&str> = REGISTERED.iter().map(|s| s.id).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn starling_ids_map_onto_the_java_ids() {
        assert_eq!(from_view("title", None).id, "title");
        assert_eq!(from_view("world_select", None).id, "world_selection");
        assert_eq!(from_view("multiplayer", None).id, "server_selection");
        assert_eq!(from_view("direct_connect", None).id, "direct_join_server");
        assert_eq!(from_view("world_create_buffet", None).id, "create_world");
        assert_eq!(from_view("book_edit", None).id, "book_edit");
    }

    #[test]
    fn containers_follow_the_menu_type() {
        assert_eq!(from_view("inventory", Some("minecraft:anvil")).id, "anvil");
        assert_eq!(
            from_view("inventory", Some("minecraft:generic_9x3")).id,
            "container"
        );
        assert_eq!(
            from_view("inventory", Some("minecraft:smoker")).id,
            "furnace"
        );
        assert_eq!(
            from_view("inventory", Some("minecraft:merchant")).id,
            "other_containers"
        );
        assert_eq!(from_view("inventory", None).id, "survival_inventory");
    }

    #[test]
    fn unknown_screens_are_other_and_disabled_by_default() {
        let s = from_view("some_future_screen", None);
        assert_eq!(s.id, "other");
        assert!(!s.enabled_by_default);
    }
}
