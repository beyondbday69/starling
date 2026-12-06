//! Port of `punchy.client.api.Diagnostics`: the API's memory of
//! what went wrong and what is registered — dropped callbacks
//! (capped at 50, oldest evicted), mod-supplied debug lines, the
//! last moments and moment bindings, and the rendered
//! registrations/debug sections the debug surfaces show.
//!
//! Divergences: Java keeps these in static concurrent maps; the
//! port is game-thread only and uses thread-locals. Java's
//! `moment(Moments.MomentImpl, boolean)` stringifies the moment;
//! the port takes the already-rendered line, the moments module
//! owning that rendering. Java's debug-line suppliers are
//! `Supplier<String>`; the port's return `Option<String>` (Java's
//! null = no lines).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};

use super::api_registry;
use super::engine;
use super::ids;
use super::item_asks;
use super::kind::{self, RegInfo};
use super::kinds::{self, StringSupplier};
use super::queries;
use super::rule_files;
use super::variables;

/// Java's `MAX_DEBUG_LINES`.
const MAX_DEBUG_LINES: usize = 20;
/// Java's `MAX_DROPPED`.
const MAX_DROPPED: usize = 50;

thread_local! {
    /// Insertion-ordered, like Java's `LinkedHashMap`.
    static DROPPED: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static DEBUG_LINES: RefCell<HashMap<String, StringSupplier>> = RefCell::new(HashMap::new());
    static RECENT: RefCell<VecDeque<String>> = const { RefCell::new(VecDeque::new()) };
    static RECENT_BINDINGS: RefCell<VecDeque<String>> = const { RefCell::new(VecDeque::new()) };
    static RULE_FILES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Java's `Diagnostics.dropped`: remember that a registration of
/// `kind` under `id` threw and was dropped, keeping only the
/// failure's first line.
pub fn dropped(id: &str, kind: &str, cause: &str) {
    let line = first_line(cause);
    DROPPED.with(|dropped| {
        let mut dropped = dropped.borrow_mut();
        if dropped.len() >= MAX_DROPPED {
            dropped.remove(0);
        }
        let key = format!("{id} {kind}");
        if let Some(entry) = dropped.iter_mut().find(|(known, _)| *known == key) {
            entry.1 = line;
        } else {
            dropped.push((key, line));
        }
    });
}

/// Java's `Diagnostics.firstLine`.
pub fn first_line(cause: &str) -> String {
    cause.lines().next().unwrap_or("").to_string()
}

/// Java's `Diagnostics.revived`: a fresh registration under the
/// same id/kind clears its dropped record.
pub fn revived(id: &str, kind: &str) {
    DROPPED.with(|dropped| {
        let mut dropped = dropped.borrow_mut();
        if !dropped.is_empty() {
            let key = format!("{id} {kind}");
            dropped.retain(|(known, _)| *known != key);
        }
    });
}

/// Java's `Diagnostics.removed`: forget an id's debug lines and
/// dropped records (the fan-out of `ApiRegistry.remove`).
pub fn removed(id: &str) {
    DEBUG_LINES.with(|lines| {
        lines.borrow_mut().retain(|key, _| !ids::child_of(key, id));
    });
    DROPPED.with(|dropped| {
        dropped.borrow_mut().retain(|(key, _)| {
            let owner = key.split(' ').next().unwrap_or("");
            !ids::child_of(owner, id)
        });
    });
}

/// Java's `Diagnostics.debugInfo`: install (or, with `None`,
/// remove) an id's debug-line supplier.
pub fn debug_info(id: &str, lines: Option<StringSupplier>) {
    DEBUG_LINES.with(|stored| {
        let mut stored = stored.borrow_mut();
        match lines {
            None => {
                stored.remove(id);
            }
            Some(lines) => {
                stored.insert(id.to_string(), lines);
            }
        }
    });
}

/// Java's `Diagnostics.ruleFiles`: the rules-file summary lines
/// other diagnostics output appends.
pub fn set_rule_files(lines: Vec<String>) {
    RULE_FILES.with(|stored| *stored.borrow_mut() = lines);
}

/// Java's `Diagnostics.moment`: remember a fired moment (the last
/// 20), marked when it was canceled.
pub fn moment(line: &str, canceled: bool) {
    RECENT.with(|recent| {
        let mut recent = recent.borrow_mut();
        if recent.len() >= MAX_DEBUG_LINES {
            recent.pop_front();
        }
        recent.push_back(format!(
            "{line}{}",
            if canceled { " [canceled]" } else { "" }
        ));
    });
}

/// Java's `Diagnostics.binding`: remember a moment binding (the
/// last 10).
pub fn binding(line: &str) {
    RECENT_BINDINGS.with(|recent| {
        let mut recent = recent.borrow_mut();
        if recent.len() >= 10 {
            recent.pop_front();
        }
        recent.push_back(line.to_string());
    });
}

/// Java's `Diagnostics.registrations`: one line per registration
/// (optionally only those under `id_or_null`), then the dropped
/// records, then — for the full listing — the rules-file lines and
/// the code-registered rules lines.
pub fn registrations(id_or_null: Option<&str>) -> Vec<String> {
    kinds::init();
    let mut out: Vec<String> = Vec::new();
    let flag = api_registry::built_in_mod_support();
    for kind in kind::all_kinds() {
        for info in kind.reg_infos() {
            if id_or_null.is_none_or(|id| ids::child_of(&info.id, id)) {
                out.push(registration_line(kind.kind_name(), &info, flag));
            }
        }
    }
    DROPPED.with(|dropped| {
        for (key, cause) in dropped.borrow().iter() {
            let owner = key.split(' ').next().unwrap_or("");
            if id_or_null.is_none_or(|id| ids::child_of(owner, id)) {
                out.push(format!("{key} dropped: {cause}"));
            }
        }
    });
    if id_or_null.is_none() {
        RULE_FILES.with(|lines| out.extend(lines.borrow().iter().cloned()));
    }
    out.extend(rule_files::code_lines(id_or_null));
    out
}

fn registration_line(kind_name: &str, info: &RegInfo, flag: bool) -> String {
    // Java: `reg.slow ? "slow" : (reg.counts(flag) ? "on" : "off")`,
    // and a rules registration always counts.
    let counts = info.from_rules || ids::counts_id(&info.id, flag);
    let state = if info.slow {
        "slow"
    } else if counts {
        "on"
    } else {
        "off"
    };
    format!(
        "{} {}{} priority {} {} {:.1}us",
        info.id,
        kind_name,
        info.name
            .as_deref()
            .map(|name| format!(" {name}"))
            .unwrap_or_default(),
        info.priority,
        state,
        info.average_micros
    )
}

/// Java's `Diagnostics.modIds`: every code-registered id mapped to
/// the kind names it registered under, with `(slow)` / dropped
/// annotations.
pub fn mod_ids() -> Vec<(String, String)> {
    kinds::init();
    let mut kinds_by_id: Vec<(String, Vec<String>)> = Vec::new();
    let mut slow: HashSet<String> = HashSet::new();
    for kind in kind::all_kinds() {
        for info in kind.reg_infos() {
            if info.origin == 0 {
                let entry = kinds_by_id
                    .iter_mut()
                    .find(|(known, _)| *known == info.id)
                    .map(|(_, kinds)| kinds);
                match entry {
                    Some(kinds) => {
                        if !kinds.iter().any(|known| known == kind.kind_name()) {
                            kinds.push(kind.kind_name().to_string());
                        }
                    }
                    None => kinds_by_id.push((info.id.clone(), vec![kind.kind_name().to_string()])),
                }
                if info.slow {
                    slow.insert(info.id.clone());
                }
            }
        }
    }
    let dropped_keys: Vec<String> = DROPPED.with(|dropped| {
        dropped
            .borrow()
            .iter()
            .map(|(key, _)| key.clone())
            .collect()
    });
    for key in &dropped_keys {
        let owner = key.split(' ').next().unwrap_or("").to_string();
        if !kinds_by_id.iter().any(|(known, _)| *known == owner) {
            kinds_by_id.push((owner, Vec::new()));
        }
    }
    kinds_by_id
        .into_iter()
        .map(|(id, kinds)| {
            let dropped = dropped_keys
                .iter()
                .any(|key| key.starts_with(&format!("{id} ")));
            let suffix = if dropped {
                " (a callback threw and was dropped)"
            } else if slow.contains(&id) {
                " (slow)"
            } else {
                ""
            };
            (id, format!("{}{suffix}", kinds.join(", ")))
        })
        .collect()
}

/// Java's `Diagnostics.section`: the whole debug section (the API
/// version line is Java's literal `3`, the API version Punchy
/// reports).
pub fn section() -> String {
    let mut out = String::new();
    out.push_str("Punchy API: version 3\n");
    let list = registrations(None);
    out.push_str(&format!("  registrations ({}):\n", list.len()));
    for line in &list {
        out.push_str(&format!("    {line}\n"));
    }
    for (step, failure) in engine::failed_steps() {
        out.push_str(&format!("  the {step} step failed: {failure}\n"));
    }
    let debug_lines: Vec<(String, StringSupplier)> = DEBUG_LINES.with(|lines| {
        let lines = lines.borrow();
        let mut sorted: Vec<(String, StringSupplier)> = lines
            .iter()
            .map(|(id, supplier)| (id.clone(), supplier.clone()))
            .collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        sorted
    });
    if !debug_lines.is_empty() {
        out.push_str("  lines from mods:\n");
        for (id, supplier) in &debug_lines {
            let text = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| supplier())) {
                Ok(text) => text,
                Err(payload) => Some(format!("(threw {})", kind::panic_line(&*payload))),
            };
            if let Some(text) = text {
                for (index, line) in text.split('\n').enumerate() {
                    if index >= MAX_DEBUG_LINES {
                        break;
                    }
                    out.push_str(&format!("    {id}: {line}\n"));
                }
            }
        }
    }
    out.push_str("  creator inspector:\n");
    let registered = registered_names();
    let recent_answers: Vec<(String, bool)> = Vec::new();
    if recent_answers.is_empty() {
        out.push_str("    conditions asked lately: none\n");
    } else {
        out.push_str("    conditions asked lately:\n");
        for (name, answer) in &recent_answers {
            out.push_str(&format!(
                "      {} = {}{}\n",
                name,
                answer,
                if registered.contains_key(name) {
                    ""
                } else {
                    "   (nothing registered under this name)"
                }
            ));
        }
    }
    let readings = variables::readings();
    out.push_str(if readings.is_empty() {
        "    variables: none\n"
    } else {
        "    variables:\n"
    });
    for (name, value) in &readings {
        out.push_str(&format!("      {name} = {value}\n"));
    }
    let query_readings = queries::readings();
    if !query_readings.is_empty() {
        out.push_str("    queries that loaded data reads:\n");
        for (name, value) in &query_readings {
            out.push_str(&format!("      {name} = {value:.4}\n"));
        }
    }
    append_ring(
        &mut out,
        "last moments",
        &RECENT.with(|ring| ring.borrow().clone()),
    );
    append_ring(
        &mut out,
        "last moment bindings",
        &RECENT_BINDINGS.with(|ring| ring.borrow().clone()),
    );
    if let Some(snapshot) = super::engine::driver_snapshot() {
        let config = crate::current_config();
        if let Some(held) =
            item_asks::describe_held(&snapshot, &config, &api_registry::left_to_minecraft)
        {
            out.push_str("    held items:\n");
            out.push_str(&held);
        }
    }
    out
}

/// The registered condition names and their owners, from the
/// condition kinds' named registrations (Java's
/// `Conditions.registeredNames`; the port's conditions module
/// exposes no such listing, so diagnostics builds it from the
/// registries — the same data). Recent answers (Java's
/// `Conditions.recentAnswers`) are not recorded by the port's
/// conditions module and report as none.
fn registered_names() -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    let condition_kinds: Vec<&(dyn kind::AnyKind + Sync)> = vec![
        &*super::kinds::CONDITION,
        &*super::kinds::PACK_CONDITIONS,
        &*super::kinds::ITEM_CONDITIONS,
    ];
    for kind in condition_kinds {
        for info in kind.reg_infos() {
            if let Some(name) = info.name {
                out.insert(name, info.id);
            }
        }
    }
    out
}

fn append_ring(out: &mut String, title: &str, ring: &VecDeque<String>) {
    out.push_str(&format!(
        "    {title}{}\n",
        if ring.is_empty() { ": none" } else { ":" }
    ));
    for line in ring {
        out.push_str(&format!("      {line}\n"));
    }
}
