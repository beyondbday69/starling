//! Port of `punchy.client.fixes.OpenFolder`: the "open the
//! Punchy folder" action of the settings screen — the folder is
//! the game's `resourcepacks` sibling `punchy-packs` directory
//! where users drop Punchy packs. The port resolves the path;
//! opening it in the OS is the host's (Stage 5 wires the
//! button).

/// The user packs folder, relative to the game directory.
pub const PACKS_FOLDER: &str = "punchy-packs";

/// The absolute path of the packs folder under a game dir.
pub fn packs_folder_path(game_dir: &str) -> String {
    format!("{game_dir}/{PACKS_FOLDER}")
}
