//! Port of `punchy.compat.EmfEtfCemCompat`: when a resource
//! pack replaces a block entity's model with a CEM model (or
//! its textures with ETF random/emissive variants), Punchy's
//! in-hand proxy physics for that block entity must stand
//! down — the pack's model is not the proxy's shape.
//!
//! Java scans the pack resource list on every reload for
//! `.jem`/`.jpm` files under the CEM folders (and, when ETF is
//! loaded, `.properties`/`.png` under the ETF folders) and
//! records which proxy targets the file names claim. The scan
//! and the name matching are pure logic over resource paths,
//! ported as-is; the integrator supplies the loaded packs'
//! resource paths. Presence is the usual mod check — in this
//! client CEM is built in (the client's OptiFine CEM entity
//! models), so the integrator marks `cem` present in
//! [`super::installed_mods`] when its CEM support is active,
//! and the scan then runs on the packs actually loaded.

use super::installed_mods;
use std::collections::HashSet;

const EMF_IDS: &[&str] = &["entity_model_features", "emf"];
const ETF_IDS: &[&str] = &["entity_texture_features", "etf"];
const CEM_IDS: &[&str] = &["cem"];
const CEM_PATHS: &[&str] = &["emf/cem", "optifine/cem", "cem"];
const ETF_PATHS: &[&str] = &["etf", "optifine/random/entity", "optifine/emissive"];

/// Java's `EmfEtfCemCompat.ProxyPhysicsTarget`: the in-hand
/// proxy-physics subjects a pack model can claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProxyPhysicsTarget {
    EnchantingTable,
    Piston,
    Chest,
    TrappedChest,
    EnderChest,
}

/// The chest family of a block, as the caller classifies it
/// (Java tests the block class: ender chest, trapped chest,
/// any other chest block).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestKind {
    EnderChest,
    TrappedChest,
    Chest,
    Other,
}

/// Java's `EmfEtfCemCompat.resolveChestTarget`.
pub fn resolve_chest_target(kind: ChestKind) -> Option<ProxyPhysicsTarget> {
    match kind {
        ChestKind::EnderChest => Some(ProxyPhysicsTarget::EnderChest),
        ChestKind::TrappedChest => Some(ProxyPhysicsTarget::TrappedChest),
        ChestKind::Chest => Some(ProxyPhysicsTarget::Chest),
        ChestKind::Other => None,
    }
}

/// The scan state (Java's statics): rebuilt on every resource
/// reload.
#[derive(Clone, Debug, Default)]
pub struct EmfEtfCemCompat {
    active: bool,
    disabled: HashSet<ProxyPhysicsTarget>,
}

impl EmfEtfCemCompat {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `EmfEtfCemCompat.onResourceReload`:
    /// `resource_paths` is every resource path in the loaded
    /// packs (Java's `ResourceManager.listResources` over the
    /// CEM/ETF folders; paths outside those folders are
    /// ignored, as there).
    pub fn on_resource_reload<'a>(&mut self, resource_paths: impl IntoIterator<Item = &'a str>) {
        self.disabled.clear();
        self.active = is_any_mod_loaded();
        if !self.active {
            return;
        }
        let etf = is_etf_loaded();
        for path in resource_paths {
            let lower = path.to_lowercase();
            if under_any(&lower, CEM_PATHS) && matches_extension(&lower, true) {
                self.register_match(&lower);
            }
            if etf && under_any(&lower, ETF_PATHS) && matches_extension(&lower, false) {
                self.register_match(&lower);
            }
        }
    }

    /// Java's `EmfEtfCemCompat.disableProxyPhysics`: the
    /// target's proxy physics stand down.
    pub fn disable_proxy_physics(&self, target: ProxyPhysicsTarget) -> bool {
        self.active && self.disabled.contains(&target)
    }

    /// Java's `registerMatch`: the file's base name claims the
    /// targets whose tokens it contains.
    fn register_match(&mut self, path: &str) {
        let name = strip_extension(file_name(path));
        if name.is_empty() {
            return;
        }
        if contains_any(name, &["ender_chest"]) {
            self.disabled.insert(ProxyPhysicsTarget::EnderChest);
        }
        if contains_any(
            name,
            &["trapped_chest", "trapped_chest_left", "trapped_chest_right"],
        ) {
            self.disabled.insert(ProxyPhysicsTarget::TrappedChest);
        }
        if contains_any(name, &["chest", "chest_left", "chest_right"]) {
            self.disabled.insert(ProxyPhysicsTarget::Chest);
        }
        if contains_any(name, &["enchanting_table", "enchantment_table"]) {
            self.disabled.insert(ProxyPhysicsTarget::EnchantingTable);
        }
        if contains_any(name, &["piston", "sticky_piston"]) {
            self.disabled.insert(ProxyPhysicsTarget::Piston);
        }
    }
}

fn is_any_mod_loaded() -> bool {
    is_emf_loaded() || is_etf_loaded() || is_cem_loaded()
}

fn is_emf_loaded() -> bool {
    is_any_loaded(EMF_IDS)
}

fn is_etf_loaded() -> bool {
    is_any_loaded(ETF_IDS)
}

fn is_cem_loaded() -> bool {
    is_any_loaded(CEM_IDS)
}

fn is_any_loaded(ids: &[&str]) -> bool {
    ids.iter()
        .any(|id| !id.trim().is_empty() && installed_mods::is_installed(id))
}

/// Java's scan prefix test: the resource sits under one of
/// the scanned folders.
fn under_any(path: &str, folders: &[&str]) -> bool {
    folders.iter().any(|folder| {
        path.len() > folder.len()
            && path.starts_with(folder)
            && path.as_bytes()[folder.len()] == b'/'
    })
}

/// Java's `matchesExtension`.
fn matches_extension(path: &str, model_files_only: bool) -> bool {
    if path.ends_with(".jem") || path.ends_with(".jpm") {
        true
    } else {
        !model_files_only && (path.ends_with(".properties") || path.ends_with(".png"))
    }
}

fn contains_any(name: &str, tokens: &[&str]) -> bool {
    tokens
        .iter()
        .any(|token| !token.trim().is_empty() && name.contains(token))
}

fn file_name(path: &str) -> &str {
    match path.rfind('/') {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

fn strip_extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) => &name[..i],
        None => name,
    }
}
