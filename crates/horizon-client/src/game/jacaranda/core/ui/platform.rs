//! What the screen asks of the game it runs in.

use std::path::{Path, PathBuf};

use super::super::{
    config::JacarandaConfig,
    rules::{ItemFacts, enchantments},
};
use super::names::plain;

/// Everything outside the portable core: the item registry, the config folder,
/// the clipboard and the game's own text.
pub trait Platform {
    fn item_ids(&self) -> Vec<String>;
    fn item_name(&self, id: &str) -> String;
    fn item_tags(&self) -> Vec<String>;
    fn tag_items(&self, tag: &str) -> Vec<String>;
    fn item_namespaces(&self) -> Vec<String>;
    fn mod_name(&self, namespace: &str) -> String;
    fn particle_ids(&self) -> Vec<String>;
    fn particle_usable(&self, id: &str) -> bool;
    fn particle_takes_color(&self, id: &str) -> bool;

    fn enchantment_ids(&self) -> Vec<String> {
        enchantments::VANILLA
            .iter()
            .map(|entry| entry.id.to_string())
            .collect()
    }

    fn enchantment_name(&self, id: &str) -> String {
        let (ns, path) = match id.split_once(':') {
            Some((ns, path)) => (ns, path),
            None => ("minecraft", id),
        };
        let made = enchantments::name_of(path);
        let name = plain(&self.text(&format!("enchantment.{ns}.{path}"), &made));
        if name.is_empty() { made } else { name }
    }

    fn facts(&self, item: &str, enchanted: bool) -> Box<dyn ItemFacts>;

    fn config_dir(&self) -> Option<PathBuf>;

    fn custom_images(&self, kind: &str) -> Vec<String>;
    fn mod_loaded(&self, id: &str) -> bool;
    fn shader_pack_on(&self) -> bool;
    fn set_clipboard(&self, text: &str);
    fn clipboard(&self) -> Option<String>;
    fn open_folder(&self, path: &Path);
    /// Hands the saved settings to the game.
    fn apply(&mut self, config: JacarandaConfig);
    fn close(&mut self);
    /// A translation of `key`, or `fallback` when the player's language has none.
    fn text(&self, key: &str, fallback: &str) -> String;
}
