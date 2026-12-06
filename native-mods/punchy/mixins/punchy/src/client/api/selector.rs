//! Port of `punchy.client.api.Selector`: the item matcher the rule
//! language uses — exact ids, namespaces, id/namespace globs,
//! tags and class names, plus the optional `StackKeys` refinement.
//!
//! Grammar (Java's `of`): an object with `items` / `tags` /
//! `classes`, each a string or a list of strings. An item entry
//! with no `:` is a *namespace* (every item in it), with a `:` an
//! exact id; `*` / `?` anywhere makes it a glob (over the full id
//! when it has a `:`, over the namespace alone when it does not).
//! A trailing `:` is stripped. Tags lose a leading `#` and default
//! to the `minecraft:` namespace. Matching is full-string, as
//! Java's `Pattern.matches`.
//!
//! Divergences: Java caches per-item answers for 2 s when a tag
//! was asked and memoizes `StackKeys` per tick against the live
//! stack's identity; the port's matching is pure over the resolved
//! [`Look`], so neither cache changes an answer and both are
//! dropped. Java's `Look` lazily queries `GameFacts`; the port
//! resolves the look eagerly — the glue builds it from the same
//! facts (id lower-cased, class names = the item class, its
//! superclasses and their interfaces, tags = the item's tag set).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use crate::client::state::snapshot::ItemSnapshot;

use super::stack_facts::StackFacts;
use super::stack_keys::StackKeys;

static MINECRAFT_CLASS_NOTED: AtomicBool = AtomicBool::new(false);
/// Java's `TAG_ANSWER_NANOS` (kept for the cache seam; the port's
/// pure matching does not need the cache).
pub const TAG_ANSWER_NANOS: i64 = 2_000_000_000;

/// A resolved item look: the facts `Selector::matches` reads,
/// precomputed by the caller (Java's `Selector.Look`).
#[derive(Clone, Debug, Default)]
pub struct Look {
    /// The item's registry id, lower-cased; `None` when unknown.
    pub id: Option<String>,
    /// The item class names (class, superclasses, interfaces).
    pub class_names: HashSet<String>,
    /// The item's tag ids (`namespace:path`).
    pub tags: HashSet<String>,
    /// Set when a tag was consulted while matching (Java's
    /// `tagAsked`, which drove the answer cache's lifetime).
    pub tag_asked: bool,
}

impl Look {
    pub fn of(stack: &ItemSnapshot, class_names: HashSet<String>, tags: HashSet<String>) -> Self {
        Self {
            id: if stack.id.is_empty() {
                None
            } else {
                Some(stack.id.to_lowercase())
            },
            class_names,
            tags,
            tag_asked: false,
        }
    }

    pub fn has_tag(&mut self, tag: &str) -> bool {
        self.tag_asked = true;
        self.tags.contains(tag)
    }
}

/// Java's `Selector`.
#[derive(Clone, Debug, Default)]
pub struct Selector {
    ids: HashSet<String>,
    namespaces: HashSet<String>,
    id_globs: Vec<String>,
    namespace_globs: Vec<String>,
    tags: Vec<String>,
    classes: HashSet<String>,
    keys: Option<StackKeys>,
    any_item: bool,
}

impl Selector {
    /// Java's `Selector.of(element)`: parse a match object with
    /// stack keys (Java's one-arg overload); `None` when it names
    /// nothing (or is not an object).
    pub fn of(element: &Value) -> Option<Self> {
        Self::of_flagged(Some(element), true)
    }

    /// Java's `Selector.of(element, stackKeys)`: parse a match
    /// object; `None` when it names nothing (or is not an object).
    pub fn of_flagged(element: Option<&Value>, stack_keys: bool) -> Option<Self> {
        let Value::Object(object) = element? else {
            return None;
        };
        let mut selector = Self::default();
        if stack_keys {
            selector.keys = StackKeys::of(object);
        }
        for item in Self::strings(object.get("items")) {
            selector.add_item(&item);
        }
        for tag in Self::strings(object.get("tags")) {
            selector.add_tag(&tag);
        }
        for class_name in Self::strings(object.get("classes")) {
            selector.add_class(&class_name);
        }
        if selector.keys.is_some() && selector.item_part_empty() {
            selector.any_item = true;
        }
        if selector.is_empty() {
            None
        } else {
            Some(selector)
        }
    }

    /// Java's `Selector.ofText`: a `|`-separated list; entries
    /// starting with `#` are tags, the rest items.
    pub fn of_text(text: Option<&str>) -> Option<Self> {
        let text = text?;
        let mut selector = Self::default();
        for part in text.split('|') {
            let part = part.trim();
            if part.starts_with('#') {
                selector.add_tag(part);
            } else if !part.is_empty() {
                selector.add_item(part);
            }
        }
        if selector.is_empty() {
            None
        } else {
            Some(selector)
        }
    }

    /// Java's `Selector.strings`: a primitive becomes a one-item
    /// list, an array contributes its primitive members, anything
    /// else (including null/absent) is empty.
    pub fn strings(element: Option<&Value>) -> Vec<String> {
        let mut out = Vec::new();
        match element {
            Some(Value::String(text)) => out.push(text.clone()),
            Some(Value::Number(number)) => out.push(number.to_string()),
            Some(Value::Bool(flag)) => out.push(flag.to_string()),
            Some(Value::Array(items)) => {
                for item in items {
                    match item {
                        Value::String(text) => out.push(text.clone()),
                        Value::Number(number) => out.push(number.to_string()),
                        Value::Bool(flag) => out.push(flag.to_string()),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.item_part_empty() && !self.any_item
    }

    fn item_part_empty(&self) -> bool {
        self.ids.is_empty()
            && self.namespaces.is_empty()
            && self.id_globs.is_empty()
            && self.namespace_globs.is_empty()
            && self.tags.is_empty()
            && self.classes.is_empty()
    }

    /// Java's `specificity`: exact ids 0, classes 1, tags 2, other
    /// item parts 3, keys-only 4.
    pub fn specificity(&self) -> i32 {
        if !self.ids.is_empty() {
            0
        } else if !self.classes.is_empty() {
            1
        } else if !self.tags.is_empty() {
            2
        } else if self.item_part_empty() {
            4
        } else {
            3
        }
    }

    fn add_tag(&mut self, raw: &str) {
        let mut tag = raw.trim().to_lowercase();
        if let Some(stripped) = tag.strip_prefix('#') {
            tag = stripped.to_string();
        }
        if !tag.is_empty() {
            if !tag.contains(':') {
                tag = format!("minecraft:{tag}");
            }
            if !self.tags.contains(&tag) {
                self.tags.push(tag);
            }
        }
    }

    fn add_class(&mut self, raw: &str) {
        let name = raw.trim();
        if !name.is_empty() {
            self.classes.insert(name.to_string());
            if name.starts_with("net.minecraft.")
                && !MINECRAFT_CLASS_NOTED.swap(true, Ordering::Relaxed)
            {
                log::warn!(
                    "Punchy: a rule file names Minecraft's own class {name}; \
                     name Minecraft's items by id or tag"
                );
            }
        }
    }

    fn add_item(&mut self, raw: &str) {
        let mut item = raw.trim().to_lowercase();
        if item.ends_with(':') {
            item.pop();
        }
        if item.is_empty() {
            return;
        }
        let glob = item.contains('*') || item.contains('?');
        if item.contains(':') {
            if glob {
                self.id_globs.push(item);
            } else {
                self.ids.insert(item);
            }
        } else if glob {
            self.namespace_globs.push(item);
        } else {
            self.namespaces.insert(item);
        }
    }

    /// Java's `Selector.matches(Look)`: the item part of the match.
    pub fn matches_look(&self, look: &mut Look) -> bool {
        if self.any_item {
            return true;
        }
        if !self.ids.is_empty()
            || !self.namespaces.is_empty()
            || !self.id_globs.is_empty()
            || !self.namespace_globs.is_empty()
        {
            if let Some(id) = look.id.clone() {
                if self.matches_id(&id) {
                    return true;
                }
            }
        }
        if !self.classes.is_empty() {
            for name in &look.class_names {
                if self.classes.contains(name) {
                    return true;
                }
            }
        }
        for tag in &self.tags {
            if look.has_tag(tag) {
                return true;
            }
        }
        false
    }

    /// Java's `Selector.matches(Object)`: the item part and, when
    /// the selector carries stack keys, the keys' test through
    /// `StackFacts`. The look is resolved from the snapshot alone
    /// (id from the stack; classes/tags need a `GameFacts`-built
    /// look — see [`Selector::matches_with`]).
    pub fn matches(&self, stack: &ItemSnapshot) -> bool {
        let mut look = Look::of(stack, HashSet::new(), HashSet::new());
        if !self.matches_look(&mut look) {
            return false;
        }
        match &self.keys {
            None => true,
            Some(keys) => keys.test(stack, super::stack_facts::get().as_ref()),
        }
    }

    /// [`Selector::matches`] with the look and facts supplied by
    /// the caller (the glue's `GameFacts`-resolved look).
    pub fn matches_with(
        &self,
        stack: &ItemSnapshot,
        look: &mut Look,
        facts: &dyn StackFacts,
    ) -> bool {
        if !self.matches_look(look) {
            return false;
        }
        match &self.keys {
            None => true,
            Some(keys) => keys.test(stack, facts),
        }
    }

    fn matches_id(&self, id: &str) -> bool {
        if self.ids.contains(id) {
            return true;
        }
        let namespace = match id.find(':') {
            Some(index) => &id[..index],
            None => "minecraft",
        };
        if self.namespaces.contains(namespace) {
            return true;
        }
        if self.id_globs.iter().any(|glob| glob_match(glob, id, false)) {
            return true;
        }
        self.namespace_globs
            .iter()
            .any(|glob| glob_match(glob, namespace, false))
    }

    /// The stack-keys refinement, when the selector carries one.
    pub fn keys(&self) -> Option<&StackKeys> {
        self.keys.as_ref()
    }
}

/// Full-string glob match, Java's `Pattern` translation of a glob:
/// `*` matches any run, `?` any single character, everything else
/// is literal. Shared with `StackKeys`' name glob (which adds
/// case-insensitivity, Java's pattern flags 34).
pub fn glob_match(pattern: &str, text: &str, case_insensitive: bool) -> bool {
    let pattern: Vec<char> = if case_insensitive {
        pattern.to_lowercase().chars().collect()
    } else {
        pattern.chars().collect()
    };
    let text: Vec<char> = if case_insensitive {
        text.to_lowercase().chars().collect()
    } else {
        text.chars().collect()
    };
    glob_match_chars(&pattern, &text)
}

fn glob_match_chars(pattern: &[char], text: &[char]) -> bool {
    if pattern.is_empty() {
        return text.is_empty();
    }
    match pattern[0] {
        '*' => {
            for skip in 0..=text.len() {
                if glob_match_chars(&pattern[1..], &text[skip..]) {
                    return true;
                }
            }
            false
        }
        '?' => !text.is_empty() && glob_match_chars(&pattern[1..], &text[1..]),
        c => !text.is_empty() && text[0] == c && glob_match_chars(&pattern[1..], &text[1..]),
    }
}

/// Free-function form of [`Selector::strings`] (Java's static is
/// called unqualified from sibling classes).
pub fn strings(element: Option<&Value>) -> Vec<String> {
    Selector::strings(element)
}
