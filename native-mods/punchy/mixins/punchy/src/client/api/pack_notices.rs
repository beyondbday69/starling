//! Port of `punchy.client.api.PackNotices`: what a pack's compat
//! file asks Punchy to surface once — required/conflicting mods,
//! a minimum API version, recommended settings and a free-text
//! notice — evaluated into cards against what is installed and
//! what the user already runs.
//!
//! Behaviour notes: evaluation walks packs from the *last* in
//! pack order to the first (later packs win a recommended row: a
//! row is only offered by the last pack that recommends it, via
//! the `owner` map Java builds first). A pack whose fingerprint
//! is in `seen` is skipped. A pack with nothing to say is marked
//! seen silently; otherwise a card is built, its recommended
//! changes capped at [`MAX_ROWS`]. Card lines are built from the
//! pack's own data and the environment's setting descriptions —
//! Java builds them as literal English sentences; the port keeps
//! those sentences as data templates here (they are pack-notice
//! content, shown verbatim like Java's, not menu chrome).
//!
//! Java's `Object` setting values become `serde_json::Value`
//! (settings are JSON-shaped in the port's config), and `same`
//! compares numbers within 1e-6, as in Java.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Map, Value};

/// Java's `PackNotices.MAX_ROWS`.
pub const MAX_ROWS: usize = 8;
/// The API version this Punchy offers (Java's literal 3).
pub const API_VERSION: i32 = 3;

thread_local! {
    static PACKS: std::cell::RefCell<Vec<Pack>> = const { std::cell::RefCell::new(Vec::new()) };
    static PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Java's `PackNotices.install`.
pub fn install(found: Vec<Pack>) {
    PENDING.with(|pending| pending.set(!found.is_empty()));
    PACKS.with(|packs| *packs.borrow_mut() = found);
}

/// Java's `PackNotices.pending`.
pub fn pending() -> bool {
    PENDING.with(|pending| pending.get())
}

/// Java's `PackNotices.checked`.
pub fn checked() {
    PENDING.with(|pending| pending.set(false));
}

/// Java's `PackNotices.recheck`.
pub fn recheck() {
    PENDING.with(|pending| pending.set(!packs().is_empty()));
}

/// Java's `PackNotices.packs`.
pub fn packs() -> Vec<Pack> {
    PACKS.with(|packs| packs.borrow().clone())
}

/// Java's `PackNotices.clear`.
pub fn clear() {
    PACKS.with(|packs| packs.borrow_mut().clear());
    PENDING.with(|pending| pending.set(false));
}

/// Java's `PackNotices.Env`: the world the evaluation reads.
/// Setting values are JSON values; `fit` returns `None` for a
/// row/value the settings do not accept.
pub trait Env {
    fn mod_loaded(&self, mod_id: &str) -> bool;
    fn current(&self, row_id: &str) -> Option<Value>;
    fn fit(&self, row_id: &str, value: &Value) -> Option<Value>;
    fn describe(&self, row_id: &str, value: &Value) -> String;
    fn needs_reload(&self, row_id: &str) -> bool;
    /// Resolve a translation key or pass text through (Java: a
    /// string with no space is treated as a language key).
    fn text(&self, key_or_text: &str) -> String;
    /// The pack's display label.
    fn label(&self, pack_id: &str) -> String;
}

/// Java's `PackNotices.Change`: one recommended setting change.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub row: String,
    pub value: Value,
    pub before: Option<Value>,
}

/// Java's `PackNotices.Card`: one notice to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub pack: String,
    pub title: String,
    pub lines: Vec<String>,
    pub changes: Vec<Change>,
    fingerprint: String,
}

impl Card {
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}

/// Java's `PackNotices.Result`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Result {
    pub cards: Vec<Card>,
    pub seen: Vec<(String, String)>,
}

impl Result {
    /// Java's `remembered`: fingerprints to persist — the silent
    /// ones plus every card's.
    pub fn remembered(&self) -> Vec<(String, String)> {
        let mut out = self.seen.clone();
        for card in &self.cards {
            out.push((card.fingerprint.clone(), card.pack.clone()));
        }
        out
    }
}

/// Java's `PackNotices.evaluate`.
pub fn evaluate(all: &[Pack], env: &dyn Env, seen: &HashSet<String>) -> Result {
    let mut result = Result::default();
    let mut list: Vec<Pack> = all.to_vec();
    list.sort_by_key(|pack| pack.order);
    // The last pack (in pack order) recommending a row owns it.
    let mut owner: HashMap<String, usize> = HashMap::new();
    for (index, pack) in list.iter().enumerate() {
        for row in pack.recommended.iter().map(|(key, _)| key) {
            owner.insert(row.clone(), index);
        }
    }
    for index in (0..list.len()).rev() {
        let pack = &list[index];
        if !pack.any() {
            continue;
        }
        let missing: Vec<String> = pack
            .requires_mods
            .iter()
            .filter(|mod_id| !env.mod_loaded(mod_id))
            .cloned()
            .collect();
        let conflicts: Vec<String> = pack
            .conflicts_with_mods
            .iter()
            .filter(|mod_id| env.mod_loaded(mod_id))
            .cloned()
            .collect();
        let fingerprint = pack.fingerprint(&missing, &conflicts);
        if seen.contains(&fingerprint) {
            continue;
        }
        let mut lines: Vec<String> = Vec::new();
        let mut changes: Vec<Change> = Vec::new();
        for (row, value) in &pack.recommended {
            if owner.get(row) != Some(&index) {
                continue;
            }
            match env.fit(row, value) {
                None => log::warn!(
                    "Punchy: the pack {} recommends {row}, which is not a setting \
                     Punchy has or a value that fits it, so it was left out",
                    pack.id
                ),
                Some(fitted) => {
                    let before = env.current(row);
                    if !same(&before, &Some(fitted.clone())) {
                        changes.push(Change {
                            row: row.clone(),
                            value: fitted,
                            before,
                        });
                    }
                }
            }
        }
        if changes.len() > MAX_ROWS {
            log::warn!(
                "Punchy: the pack {} recommends {} settings and a card offers \
                 {MAX_ROWS}, so the rest were left out",
                pack.id,
                changes.len()
            );
            changes.truncate(MAX_ROWS);
        }
        if !changes.is_empty() {
            let mut line = "Recommended settings: ".to_string();
            let mut reload = false;
            for (i, change) in changes.iter().enumerate() {
                if i > 0 {
                    line.push_str("; ");
                }
                line.push_str(&env.describe(&change.row, &change.value));
                reload |= env.needs_reload(&change.row);
            }
            line.push('.');
            lines.push(line);
            if reload {
                lines.push(
                    "Some of these show only after the resource packs reload (F3+T).".to_string(),
                );
            }
        }
        if !missing.is_empty() {
            lines.push(format!(
                "Needs {}, which {} not installed.",
                missing.join(", "),
                if missing.len() == 1 { "is" } else { "are" }
            ));
        }
        if !conflicts.is_empty() {
            lines.push(format!(
                "Does not work together with {}, which {} installed.",
                conflicts.join(", "),
                if conflicts.len() == 1 { "is" } else { "are" }
            ));
        }
        if pack.requires_api > API_VERSION {
            lines.push(format!(
                "Needs a newer Punchy: it uses API version {} and this Punchy has \
                 {API_VERSION}.",
                pack.requires_api
            ));
        }
        if let Some(text) = &pack.text {
            lines.push(env.text(text));
        }
        if lines.is_empty() {
            result.seen.push((fingerprint, pack.id.clone()));
        } else {
            let title = match &pack.title {
                Some(title) => env.text(title),
                None => env.label(&pack.id),
            };
            result.cards.push(Card {
                pack: pack.id.clone(),
                title,
                lines,
                changes,
                fingerprint,
            });
        }
    }
    result
}

/// Java's `same`: numbers compare within 1e-6, else equality.
fn same(a: &Option<Value>, b: &Option<Value>) -> bool {
    match (a, b) {
        (Some(Value::Number(x)), Some(Value::Number(y))) => {
            (x.as_f64().unwrap_or(0.0) - y.as_f64().unwrap_or(0.0)).abs() < 1.0e-6
        }
        _ => a == b,
    }
}

/// Java's `PackNotices.Pack`: one pack's notice data, read from
/// its compat file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    pub id: String,
    pub order: i32,
    pub requires_api: i32,
    pub requires_mods: Vec<String>,
    pub conflicts_with_mods: Vec<String>,
    /// Recommended settings, in file order.
    pub recommended: Vec<(String, Value)>,
    pub title: Option<String>,
    pub text: Option<String>,
}

impl Pack {
    pub fn new(id: String, order: i32) -> Self {
        Self {
            id,
            order,
            ..Self::default()
        }
    }

    /// Java's `Pack.read`: fold one compat file's notice fields
    /// into this pack.
    pub fn read(&mut self, object: &Map<String, Value>) {
        if let Some(value) = object.get("requiresPunchyApi") {
            if value.is_number() || value.is_string() {
                match value
                    .as_i64()
                    .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
                {
                    Some(api) => self.requires_api = (api as i32).max(0),
                    None => log::warn!(
                        "Punchy: requiresPunchyApi of the pack {} is not a whole \
                         number, so it was left out",
                        self.id
                    ),
                }
            }
        }
        strings_into(object.get("requiresMods"), &mut self.requires_mods);
        strings_into(
            object.get("conflictsWithMods"),
            &mut self.conflicts_with_mods,
        );
        if let Some(Value::Object(recommended)) = object.get("recommendedSettings") {
            for (row, value) in recommended {
                if value.is_string() || value.is_number() || value.is_boolean() {
                    match self.recommended.iter_mut().find(|(held, _)| held == row) {
                        Some(held) => held.1 = value.clone(),
                        None => self.recommended.push((row.clone(), value.clone())),
                    }
                } else {
                    log::warn!(
                        "Punchy: the pack {} recommends {row} with a value that is \
                         not a plain one, so it was left out",
                        self.id
                    );
                }
            }
        }
        if let Some(Value::Object(notice)) = object.get("packNotice") {
            self.title = text_of(notice.get("title"), self.title.take());
            self.text = text_of(notice.get("text"), self.text.take());
        }
    }

    /// Java's `Pack.any`: the pack has anything to surface.
    pub fn any(&self) -> bool {
        self.requires_api > 0
            || !self.requires_mods.is_empty()
            || !self.conflicts_with_mods.is_empty()
            || !self.recommended.is_empty()
            || self.title.is_some()
            || self.text.is_some()
    }

    /// Java's `Pack.fingerprint`: an FNV-1a hash (64-bit, Java's
    /// constants) of the pack's identity plus the current
    /// missing/conflict state, as hex.
    pub fn fingerprint(&self, missing: &[String], conflicts: &[String]) -> String {
        let mut text = String::new();
        text.push_str(&self.id);
        text.push('|');
        text.push_str(&self.requires_api.to_string());
        text.push('|');
        // Java appends the lists in their `List.toString` form.
        let mut required = self.requires_mods.clone();
        required.sort();
        text.push_str(&java_list(&required));
        text.push('|');
        let mut conflicted = self.conflicts_with_mods.clone();
        conflicted.sort();
        text.push_str(&java_list(&conflicted));
        text.push('|');
        text.push_str(&java_list(missing));
        text.push('|');
        text.push_str(&java_list(conflicts));
        text.push('|');
        let sorted: BTreeMap<&String, &Value> =
            self.recommended.iter().map(|(k, v)| (k, v)).collect();
        for (row, value) in sorted {
            text.push_str(row);
            text.push('=');
            text.push_str(&value.to_string());
            text.push(';');
        }
        text.push('|');
        text.push_str(self.title.as_deref().unwrap_or("null"));
        text.push('|');
        text.push_str(self.text.as_deref().unwrap_or("null"));
        let mut hash: i64 = -3_750_763_034_362_895_579i64;
        for unit in text.encode_utf16() {
            hash ^= unit as i64;
            hash = hash.wrapping_mul(1_099_511_628_211);
        }
        format!("{:x}", hash)
    }
}

/// Java's `List.toString` for a string list: `[a, b, c]`.
fn java_list(list: &[String]) -> String {
    format!("[{}]", list.join(", "))
}

/// Java's `Pack.strings`: a string or string list, trimmed,
/// lower-cased, de-duplicated.
fn strings_into(element: Option<&Value>, into: &mut Vec<String>) {
    let mut found: Vec<String> = Vec::new();
    match element {
        Some(Value::String(text)) => found.push(text.clone()),
        Some(Value::Array(items)) => {
            for item in items {
                if let Value::String(text) = item {
                    found.push(text.clone());
                }
            }
        }
        _ => {}
    }
    for text in found {
        let text = text.trim().to_lowercase();
        if !text.is_empty() && !into.contains(&text) {
            into.push(text);
        }
    }
}

/// Java's `Pack.text`: a primitive's trimmed string when
/// non-blank, else the value to keep.
fn text_of(element: Option<&Value>, keep: Option<String>) -> Option<String> {
    match element {
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.trim().to_string()),
        _ => keep,
    }
}
