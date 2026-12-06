//! Port of `punchy.client.api.PackNoticeReader`: reading the
//! pack notices out of the packs' compat files.
//!
//! Seam: Java walks a `ResourceManager` (packs in load order,
//! their `compat` resources in two namespaces) itself. The port
//! takes the same walk as abstract inputs — [`read`] receives
//! `(source pack id, file text)` pairs plus, from
//! [`read_with_order`], each pack's position in load order — and
//! folds every file into its pack's `PackNotices.Pack`, keeping
//! only packs that end up with something to say, sorted by pack
//! order. Java's special `mod_resources|<location>` pack id for
//! files bundled inside the mod is preserved verbatim.

use std::collections::HashMap;

use serde_json::Value;

use super::pack_notices::Pack;

/// Java's `MOD_PACK`.
pub const MOD_PACK: &str = "mod_resources";

/// Java's `PackNoticeReader.read`, over `(source pack id, file
/// text)` pairs in scan order; every pack's order is 0 (Java
/// defaults an unlisted pack to 0 too). Use
/// [`read_with_order`] when the glue knows the load order.
pub fn read(files: &[(String, String)]) -> Vec<Pack> {
    read_with_order(files, &HashMap::new())
}

/// [`read`] with the packs' load-order positions (pack id ->
/// index), Java's `listPacks` enumeration.
pub fn read_with_order(files: &[(String, String)], order: &HashMap<String, i32>) -> Vec<Pack> {
    // Insertion-ordered pack map, as Java's LinkedHashMap.
    let mut packs: Vec<Pack> = Vec::new();
    for (pack_id, text) in files {
        add(pack_id, None, text, order, &mut packs);
    }
    finish(packs)
}

/// One compat resource with its location (the resource's id
/// string), for the `mod_resources` id composition.
pub fn read_located(
    files: &[(String, Option<String>, String)],
    order: &HashMap<String, i32>,
) -> Vec<Pack> {
    let mut packs: Vec<Pack> = Vec::new();
    for (pack_id, location, text) in files {
        add(pack_id, location.as_deref(), text, order, &mut packs);
    }
    finish(packs)
}

fn finish(mut packs: Vec<Pack>) -> Vec<Pack> {
    packs.retain(|pack| pack.any());
    packs.sort_by_key(|pack| pack.order);
    packs
}

/// Java's `add`: fold one resource's JSON into its pack's entry.
/// Unreadable files are skipped silently, as in Java.
fn add(
    pack_id: &str,
    location: Option<&str>,
    text: &str,
    order: &HashMap<String, i32>,
    into: &mut Vec<Pack>,
) {
    let id = if pack_id == MOD_PACK {
        match location {
            Some(location) => format!("{MOD_PACK}|{location}"),
            None => pack_id.to_string(),
        }
    } else {
        pack_id.to_string()
    };
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(text) else {
        return;
    };
    let position = order.get(pack_id).copied().unwrap_or(0);
    let index = match into.iter().position(|pack| pack.id == id) {
        Some(index) => index,
        None => {
            into.push(Pack::new(id.clone(), position));
            into.len() - 1
        }
    };
    into[index].read(&object);
}

/// Java's `PackNoticeReader.fileOf`: for a `mod_resources|<path>`
/// pack id, the file's base name without `.json`; `None` for any
/// other pack.
pub fn file_of(pack_id: Option<&str>) -> Option<String> {
    let pack_id = pack_id?;
    let rest = pack_id.strip_prefix("mod_resources|")?;
    let base = rest.rsplit('/').next().unwrap_or(rest);
    Some(base.strip_suffix(".json").unwrap_or(base).to_string())
}
