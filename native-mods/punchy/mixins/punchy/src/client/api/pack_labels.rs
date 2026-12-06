//! Port of `punchy.client.api.PackLabels`: the Mix Pack labels
//! the packs' compat files declare (`mixLabel`, or `mixLabelKey`
//! for a translation key), keyed by the pack's mix option id.
//!
//! Seam: Java's `read(ResourceManager)` walks the packs'
//! `compat` resources itself and, as a side effect, installs the
//! pack notices (`PackNotices.install(PackNoticeReader.read(..))`).
//! The port takes the same resources as abstract inputs —
//! [`install`] receives `(source pack id, file text)` pairs in
//! scan order and returns the notices install for the caller to
//! apply through `pack_notice_reader` / `pack_notices`, keeping
//! the resource walk in the glue. Java's `I18n.get` for
//! `key:`-prefixed labels becomes the `translate` parameter of
//! [`label_for`]; [`label_for_raw`] keeps the stored form.

use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::Value;

use crate::client::animation::io::punchy_animation_loader::option_id_from_pack_id;

thread_local! {
    static LABELS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// Java's `PackLabels.read`, over abstract inputs: rebuild the
/// label map from `(source pack id, compat file text)` pairs.
/// Returns the pack-notice packs read from the same resources
/// (Java installs them inside `read`); the caller installs them
/// with `pack_notices::install`.
pub fn install(files: &[(String, String)]) -> Vec<super::pack_notices::Pack> {
    let mut map: HashMap<String, String> = HashMap::new();
    for (pack_id, text) in files {
        add(pack_id, text, &mut map);
    }
    LABELS.with(|labels| *labels.borrow_mut() = map);
    super::pack_notice_reader::read(files)
}

/// Java's `add`: one compat file's `mixLabel` (preferred) or
/// `mixLabelKey` (stored as `key:<key>`), under the pack's option
/// id. Unreadable files contribute nothing, as in Java.
fn add(pack_id: &str, text: &str, into: &mut HashMap<String, String>) {
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(text) else {
        return;
    };
    let label = match text_of(object.get("mixLabel")) {
        Some(label) => Some(label),
        None => text_of(object.get("mixLabelKey")).map(|key| format!("key:{key}")),
    };
    if let Some(label) = label {
        into.insert(option_id_from_pack_id(Some(pack_id)), label);
    }
}

/// Java's `text`: a primitive's trimmed string, when non-blank.
fn text_of(element: Option<&Value>) -> Option<String> {
    match element {
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.trim().to_string()),
        Some(Value::Number(number)) => Some(number.to_string()),
        Some(Value::Bool(flag)) => Some(flag.to_string()),
        _ => None,
    }
}

/// Java's `PackLabels.labelFor`, with the translation lookup
/// passed in: the label for `option_id` (trimmed, lower-cased),
/// resolving a stored `key:` label through `translate`.
pub fn label_for(option_id: Option<&str>, translate: &dyn Fn(&str) -> String) -> Option<String> {
    let raw = label_for_raw(option_id)?;
    match raw.strip_prefix("key:") {
        Some(key) => Some(translate(key)),
        None => Some(raw),
    }
}

/// The stored label, unresolved: either literal text or
/// `key:<translation key>`.
pub fn label_for_raw(option_id: Option<&str>) -> Option<String> {
    let option_id = option_id?;
    let key = option_id.trim().to_lowercase();
    LABELS.with(|labels| labels.borrow().get(&key).cloned())
}
