//! Port of `punchy.client.api.PackNoticeEnv`: the concrete
//! `PackNotices.Env` — installed-mod checks, the settings rows'
//! current/fitted/described values, language lookups and pack
//! labels — plus the seen-file persistence and the tick that
//! shows pending notice cards.
//!
//! Seams (the Minecraft/settings glue lives outside this crate's
//! host-independent logic): the environment is a struct of
//! function pointers the glue supplies ([`Hooks`]) — installed
//! mods, the API settings table (`ApiSettings` in Java), the
//! language table and the notice-screen sink all sit behind it.
//! The seen file is abstracted to `(read text, write text)` over
//! the file's JSON text, so the kept-500 trimming and the
//! give-up-after-5-unanswered logic port exactly; Java's file is
//! `config/punchy/pack_notices.json` under the game directory.
//! Java's `tick(Minecraft)` becomes [`tick`] over a plain
//! "a player is in a quiet world" flag plus the hooks.

use std::cell::Cell;
use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::client::animation::io::punchy_animation_loader::option_id_from_pack_id;

use super::pack_labels;
use super::pack_notice_reader;
use super::pack_notices::{self, Card, Env, Pack};

/// Java's `KEPT`: at most 500 seen entries are kept.
pub const KEPT: usize = 500;
/// Java's `GIVE_UP_AFTER`: unanswered showings tolerated in a row.
pub const GIVE_UP_AFTER: i32 = 5;

/// The host services `PackNoticeEnv` reads, supplied by the glue.
pub struct Hooks {
    /// Java's `InstalledMods.has`.
    pub mod_loaded: fn(&str) -> bool,
    /// Java's `ApiSettings.current`.
    pub current: fn(&str) -> Option<Value>,
    /// Java's `ApiSettings.fit`.
    pub fit: fn(&str, &Value) -> Option<Value>,
    /// Java's `ApiSettings.describe`.
    pub describe: fn(&str, &Value) -> String,
    /// Java's `ApiSettings.needsReload`.
    pub needs_reload: fn(&str) -> bool,
    /// Java's `Language.getOrDefault` for a key.
    pub translate: fn(&str) -> String,
}

/// Java's `PackNoticeEnv` (the `INSTANCE` singleton becomes the
/// module's functions over a [`Hooks`] value).
pub struct PackNoticeEnv {
    hooks: Hooks,
}

impl PackNoticeEnv {
    pub fn new(hooks: Hooks) -> Self {
        Self { hooks }
    }
}

impl Env for PackNoticeEnv {
    fn mod_loaded(&self, mod_id: &str) -> bool {
        (self.hooks.mod_loaded)(mod_id)
    }

    fn current(&self, row_id: &str) -> Option<Value> {
        (self.hooks.current)(row_id)
    }

    fn fit(&self, row_id: &str, value: &Value) -> Option<Value> {
        (self.hooks.fit)(row_id, value)
    }

    fn describe(&self, row_id: &str, value: &Value) -> String {
        (self.hooks.describe)(row_id, value)
    }

    fn needs_reload(&self, row_id: &str) -> bool {
        (self.hooks.needs_reload)(row_id)
    }

    /// Java's `text`: a string with no space is a language key,
    /// anything else is literal text.
    fn text(&self, key_or_text: &str) -> String {
        if key_or_text.contains(' ') {
            key_or_text.to_string()
        } else {
            (self.hooks.translate)(key_or_text)
        }
    }

    /// Java's `label`: the mod-bundled file name, else the pack's
    /// mix label, else the pack id minus `file/` and `.zip`.
    fn label(&self, pack_id: &str) -> String {
        if let Some(file) = pack_notice_reader::file_of(Some(pack_id)) {
            return file;
        }
        if let Some(label) =
            pack_labels::label_for(Some(&option_id_from_pack_id(Some(pack_id))), &|key| {
                (self.hooks.translate)(key)
            })
        {
            return label;
        }
        let stripped = pack_id.strip_prefix("file/").unwrap_or(pack_id);
        stripped
            .strip_suffix(".zip")
            .unwrap_or(stripped)
            .to_string()
    }
}

/// Java's `loadSeen`: the seen map out of the file's JSON text
/// (`{"seen": {fingerprint: packId}}`), empty when unreadable.
pub fn load_seen(text: Option<&str>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let Some(Ok(Value::Object(root))) = text.map(serde_json::from_str::<Value>) else {
        return out;
    };
    if let Some(Value::Object(seen)) = root.get("seen") {
        for (key, value) in seen {
            if let Value::String(pack) = value {
                out.push((key.clone(), pack.clone()));
            }
        }
    }
    out
}

/// Java's `saveSeen`: the file's JSON text for a seen map,
/// keeping only the last [`KEPT`] entries.
pub fn save_seen(seen: &[(String, String)]) -> String {
    let skip = seen.len().saturating_sub(KEPT);
    let mut map = Map::new();
    for (key, value) in &seen[skip..] {
        map.insert(key.clone(), Value::String(value.clone()));
    }
    let mut root = Map::new();
    root.insert("seen".to_string(), Value::Object(map));
    Value::Object(root).to_string()
}

/// Java's `PackNoticeEnv.values`: a card's changes as a
/// row -> value map, for applying the card.
pub fn values(card: &Card) -> HashMap<String, Value> {
    card.changes
        .iter()
        .map(|change| (change.row.clone(), change.value.clone()))
        .collect()
}

/// Java's `PackNoticeEnv.packs`.
pub fn packs() -> Vec<Pack> {
    pack_notices::packs()
}

/// The seen-file seam: read the file's text (None when absent),
/// and write replacement text.
pub trait SeenFile {
    fn read(&self) -> Option<String>;
    fn write(&self, text: &str);
}

/// The card sink seam (Java's `PackNoticeBoot.show`): show the
/// cards; the sink reports answers back through [`Sink`].
pub trait Sink {
    /// Java's `Sink.answered`: one card was answered.
    fn answered(&mut self, card: &Card);
    /// Java's `Sink.ended`: the showing ended; `complete` when
    /// every card was answered.
    fn ended(&mut self, complete: bool);
}

thread_local! {
    static UNANSWERED: Cell<i32> = const { Cell::new(0) };
}

/// Java's `Seen.answered` bookkeeping: reset the unanswered
/// streak and persist this card as seen.
pub fn note_answered(file: &dyn SeenFile, card: &Card) {
    UNANSWERED.with(|count| count.set(0));
    let mut seen = load_seen(file.read().as_deref());
    seen.retain(|(fingerprint, _)| fingerprint != card.fingerprint());
    seen.push((card.fingerprint().to_string(), card.pack.clone()));
    file.write(&save_seen(&seen));
}

/// Java's `Seen.ended` bookkeeping: an incomplete showing asks
/// for a recheck, up to [`GIVE_UP_AFTER`] times in a row.
pub fn note_ended(complete: bool) {
    if complete {
        return;
    }
    let streak = UNANSWERED.with(|count| {
        count.set(count.get() + 1);
        count.get()
    });
    if streak <= GIVE_UP_AFTER {
        pack_notices::recheck();
    } else {
        log::warn!(
            "Punchy: the pack notices were cut short {} times in a row, so they \
             wait for the next start of the game",
            streak - 1
        );
    }
}

/// Java's `PackNoticeEnv.tick`: when notices are pending and the
/// player is in a quiet screen state, evaluate them against the
/// seen file and hand any cards to `show`. `in_world` stands in
/// for Java's `client.player != null && client.level != null &&
/// NoticeScreens.quiet(client)`.
pub fn tick(env: &PackNoticeEnv, in_world: bool, file: &dyn SeenFile, show: &mut dyn Sink) {
    if !pack_notices::pending() || !in_world {
        return;
    }
    pack_notices::checked();
    let mut seen = load_seen(file.read().as_deref());
    let seen_keys: std::collections::HashSet<String> = seen
        .iter()
        .map(|(fingerprint, _)| fingerprint.clone())
        .collect();
    let result = pack_notices::evaluate(&pack_notices::packs(), env, &seen_keys);
    if !result.seen.is_empty() {
        for (fingerprint, pack) in &result.seen {
            seen.retain(|(held, _)| held != fingerprint);
            seen.push((fingerprint.clone(), pack.clone()));
        }
        file.write(&save_seen(&seen));
    }
    if !result.cards.is_empty() {
        let total = result.cards.len();
        let mut answered = 0;
        for card in &result.cards {
            show.answered(card);
            answered += 1;
        }
        show.ended(answered == total);
    }
}
