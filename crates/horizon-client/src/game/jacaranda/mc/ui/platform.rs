//! `PlatformImpl`: what the portable screen asks the game. The app owns this,
//! so it holds what it reads (the item registry, the language's names, the
//! mods list, a clipboard handle) rather than borrowing the game, and the two
//! writes it makes — keeping a new configuration and closing the screen — are
//! left in cells for the game to take after the frame.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

use horizon_client::{clipboard::SystemClipboard, creative::Names, items::ItemStack};

use crate::game::Resources;
use crate::game::jacaranda::core::{config::JacarandaConfig, rules::ItemFacts, ui::Platform};
use crate::game::jacaranda::stack_facts::OwnedFacts;

use super::super::vanilla_particles;

/// A new configuration the screen saved, waiting for the game to keep it.
pub(in crate::game) type ApplyRequest = Rc<RefCell<Option<JacarandaConfig>>>;

/// The screen asked to close.
pub(in crate::game) type CloseRequest = Rc<Cell<bool>>;

pub(in crate::game) struct PlatformImpl {
    res: Arc<Resources>,
    /// The language's item, block and key names (`HoverName`'s source).
    names: Arc<Names>,
    /// Options > Mods' installed mods: their ids and the titles it shows.
    mods: Vec<(String, String)>,
    /// Whether a shader pack was on when the screen opened.
    shader_pack_on: bool,
    clipboard: SystemClipboard,
    apply: ApplyRequest,
    close: CloseRequest,
}

impl PlatformImpl {
    pub(in crate::game) fn new(
        res: Arc<Resources>,
        names: Arc<Names>,
        mods: Vec<(String, String)>,
        shader_pack_on: bool,
        apply: ApplyRequest,
        close: CloseRequest,
    ) -> Self {
        Self {
            res,
            names,
            mods,
            shader_pack_on,
            clipboard: SystemClipboard::default(),
            apply,
            close,
        }
    }
}

impl Platform for PlatformImpl {
    /// `BuiltInRegistries.ITEM` in registry order, without air — the order the
    /// picker lists them in.
    fn item_ids(&self) -> Vec<String> {
        self.res
            .items()
            .registry_order
            .iter()
            .filter(|id| &***id != "minecraft:air")
            .map(|id| id.to_string())
            .collect()
    }

    /// `ItemStack.getHoverName` of a stack of `id` with no components: the
    /// language's `item.`/`block.` entry, else the id's own name.
    fn item_name(&self, id: &str) -> String {
        if self.res.items().get(id).is_none() {
            return id.to_owned();
        }
        self.names.display_item(id)
    }

    /// The `enchantment` registry's ids, in name order; the built-in list when
    /// the registry is empty, as `Enchantments.VANILLA` stands in.
    fn enchantment_ids(&self) -> Vec<String> {
        let loaded: BTreeSet<String> = self
            .res
            .items()
            .enchantments
            .list
            .iter()
            .map(|enchantment| enchantment.id.to_string())
            .collect();
        if loaded.is_empty() {
            return crate::game::jacaranda::core::rules::enchantments::VANILLA
                .iter()
                .map(|entry| entry.id.to_string())
                .collect();
        }
        loaded.into_iter().collect()
    }

    fn item_tags(&self) -> Vec<String> {
        let tags: BTreeSet<String> = self.res.items().item_tags.keys().cloned().collect();
        tags.into_iter().collect()
    }

    /// The first 24 members of `tag`, in the order the tag file lists them.
    fn tag_items(&self, tag: &str) -> Vec<String> {
        let items = self.res.items();
        let members: Vec<String> = match items.item_tag_order.get(tag) {
            Some(order) => order.clone(),
            None => match items.item_tags.get(tag) {
                Some(set) => set
                    .iter()
                    .cloned()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
                None => return Vec::new(),
            },
        };
        members.into_iter().take(24).collect()
    }

    /// Every namespace an item comes from, `minecraft` first.
    fn item_namespaces(&self) -> Vec<String> {
        let mut set: BTreeSet<String> = self
            .item_ids()
            .iter()
            .filter_map(|id| {
                id.split_once(':')
                    .map(|(namespace, _)| namespace.to_owned())
            })
            .collect();
        let mut out = Vec::with_capacity(set.len());
        if set.remove("minecraft") {
            out.push("minecraft".to_owned());
        }
        out.extend(set);
        out
    }

    /// The name Options > Mods gives `namespace`, else the namespace itself.
    fn mod_name(&self, namespace: &str) -> String {
        if namespace == "minecraft" {
            return "Minecraft".to_owned();
        }
        self.mods
            .iter()
            .find(|(id, _)| id == namespace)
            .map_or_else(|| namespace.to_owned(), |(_, title)| title.clone())
    }

    fn particle_ids(&self) -> Vec<String> {
        let types: BTreeSet<String> = crate::particles::ParticleType::ALL
            .iter()
            .map(|ty| format!("minecraft:{}", ty.name()))
            .collect();
        types.into_iter().collect()
    }

    fn particle_usable(&self, id: &str) -> bool {
        vanilla_particles::usable(id)
    }

    fn particle_takes_color(&self, id: &str) -> bool {
        crate::particles::ParticleType::from_name(id).is_some_and(vanilla_particles::takes_color)
    }

    /// The facts of a stack of `id`, enchantment glint forced when `enchanted`:
    /// the value owns both the stack and the registry, since the screen keeps
    /// it for as long as it reads it.
    fn facts(&self, item: &str, enchanted: bool) -> Box<dyn ItemFacts> {
        let stack: ItemStack = super::gfx::item_stack_in(&self.res, item, enchanted);
        Box::new(OwnedFacts::new(stack, self.res.clone(), enchanted))
    }

    fn config_dir(&self) -> Option<PathBuf> {
        Some(crate::game::jacaranda::config_dir())
    }

    fn custom_images(&self, folder: &str) -> Vec<String> {
        let dir = crate::game::jacaranda::config_dir().join(folder);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut out: Vec<String> = entries
            .flatten()
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .filter(|name| name.to_lowercase().ends_with(".png"))
            .map(|name| name[..name.len() - 4].to_owned())
            .collect();
        out.sort();
        out
    }

    fn mod_loaded(&self, id: &str) -> bool {
        self.mods.iter().any(|(installed, _)| installed == id)
    }

    fn shader_pack_on(&self) -> bool {
        self.shader_pack_on
    }

    fn set_clipboard(&self, text: &str) {
        self.clipboard.set_text(text);
    }

    fn clipboard(&self) -> Option<String> {
        Some(self.clipboard.text())
    }

    fn open_folder(&self, path: &Path) {
        let _ = std::fs::create_dir_all(path);
        let _ = crate::desktop::open_path(path);
    }

    fn apply(&mut self, config: JacarandaConfig) {
        *self.apply.borrow_mut() = Some(config);
    }

    fn close(&mut self) {
        self.close.set(true);
    }

    /// `I18n.get` when the language has `key`, else the English `fallback`.
    fn text(&self, key: &str, fallback: &str) -> String {
        if horizon_client::lang::has(key) {
            horizon_client::lang::get(key)
        } else {
            fallback.to_owned()
        }
    }
}
