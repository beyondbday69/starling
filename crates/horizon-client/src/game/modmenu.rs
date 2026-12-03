// Mod Menu for Starling, ported from TerraformersMC/ModMenu (MIT).
//
// Injected as `crate::game::modmenu` (game.rs). Everything here goes through the `Host`
// trait, which the game implements at the bottom of this file, so the screen's logic runs
// against a fake in the tests of the port. The game gets a Mods button on the title and
// the pause screen; it opens a list of the installed mods over them, with search, sorting,
// the library filter, parents and a details pane.
use crate::game::modmenu_core::config::{LibraryVisibility, ModMenuConfig, TitleButtonStyle};
use crate::game::modmenu_core::info::{Badge, ModInfo, Source, split_title, summary_of};
use crate::game::modmenu_core::layout::{Layout, Rect, reveal};
use crate::game::modmenu_core::list::{Catalog, Row, rows};
use crate::game::modmenu_core::search::SearchTerms;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub const ID: &str = "modmenu";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str = "Lists the installed mods, with search, sorting and details.";

/// One installed mod as the game reports it.
#[derive(Clone, Debug)]
pub struct RawMod {
    pub id: String,
    pub title: String,
    pub description: String,
    pub problem: Option<String>,
    pub native: bool,
    pub has_settings: bool,
}

/// What the screen needs of the game.
pub trait Host {
    type Batch;
    fn fill(&self, batch: &mut Self::Batch, rect: [f32; 4], argb: u32);
    fn text(&self, batch: &mut Self::Batch, text: &str, at: [f32; 2], rgb: u32, shadow: bool);
    fn width(&self, text: &str) -> f32;
    /// A lang key with its English text for a game that lacks it.
    fn tr(&self, key: &str, fallback: &str) -> String;
    fn installed(&self) -> Vec<RawMod>;
    fn instance_dir(&self) -> PathBuf;
    fn game_version(&self) -> String;
}

/// The screens the Mods button sits on.
fn button_screen(id: &str) -> bool {
    matches!(id, "title" | "paused")
}

struct State {
    config: ModMenuConfig,
    catalog: Catalog,
    refreshed: u32,
    open: bool,
    query: String,
    selected: Option<String>,
    /// The first row shown.
    first: usize,
    expanded: BTreeSet<String>,
    frame: u32,
}

impl State {
    fn new(config: ModMenuConfig) -> Self {
        State {
            config,
            catalog: Catalog::default(),
            refreshed: u32::MAX,
            open: false,
            query: String::new(),
            selected: None,
            first: 0,
            expanded: BTreeSet::new(),
            frame: 0,
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn config_path(dir: &std::path::Path) -> PathBuf {
    dir.join("config").join("modmenu.json")
}

fn with<H: Host, R>(host: &H, f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let st = s.get_or_insert_with(|| {
            State::new(ModMenuConfig::load(&config_path(&host.instance_dir())))
        });
        f(st)
    })
}

fn save<H: Host>(host: &H, st: &State) {
    let _ = st.config.save(&config_path(&host.instance_dir()));
}

/// The mods the game has, as Mod Menu's own records.
fn build_catalog<H: Host>(host: &H, config: &ModMenuConfig) -> Catalog {
    let mut mods = Vec::new();
    let mut game = ModInfo::new("minecraft", "Minecraft", &host.game_version(), Source::Game);
    game.badges.insert(Badge::Minecraft);
    game.description = host.tr(
        "modmenu.minecraft.description",
        "The game itself, rebuilt in Rust by Horizon.",
    );
    game.summary = summary_of(&game.description);
    mods.push(game);

    let mut raw = host.installed();
    if raw.is_empty() {
        raw = scan(&host.instance_dir());
    }
    for r in raw {
        let (name, version) = split_title(&r.title);
        let source = if r.native {
            Source::Native
        } else {
            Source::Content
        };
        let mut m = ModInfo::new(&r.id, &name, &version, source);
        if config.translate_names {
            m.translated_name = host.tr(&format!("modmenu.nameTranslation.{}", r.id), &name);
        }
        m.description = if config.translate_descriptions {
            host.tr(
                &format!("modmenu.descriptionTranslation.{}", r.id),
                &r.description,
            )
        } else {
            r.description.clone()
        };
        m.summary = summary_of(&m.description);
        m.has_config = r.has_settings;
        m.problem = r.problem;
        mods.push(m);
    }
    Catalog::new(mods)
}

/// Used when the game has not listed its mods yet: the files in its mod folders.
fn scan(dir: &std::path::Path) -> Vec<RawMod> {
    let mut out = Vec::new();
    for (folder, ext, native) in [
        ("horizon-native-mods", "hnmod", true),
        ("horizon-mods", "hmod", false),
    ] {
        let Ok(read) = std::fs::read_dir(dir.join(folder)) else {
            continue;
        };
        for e in read.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some(ext) {
                continue;
            }
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                out.push(RawMod {
                    id: stem.to_lowercase(),
                    title: stem.to_owned(),
                    description: String::new(),
                    problem: None,
                    native,
                    has_settings: false,
                });
            }
        }
    }
    out
}

fn terms<H: Host>(host: &H) -> SearchTerms {
    let d = SearchTerms::default();
    SearchTerms {
        library: host.tr("modmenu.searchTerms.library", &d.library),
        modpack: host.tr("modmenu.searchTerms.modpack", &d.modpack),
        deprecated: host.tr("modmenu.searchTerms.deprecated", &d.deprecated),
        clientside: host.tr("modmenu.searchTerms.clientside", &d.clientside),
        configurable: host.tr("modmenu.searchTerms.configurable", &d.configurable),
        has_update: host.tr("modmenu.searchTerms.hasUpdate", &d.has_update),
    }
}

fn refresh<H: Host>(host: &H, st: &mut State) {
    st.catalog = build_catalog(host, &st.config);
    st.refreshed = st.frame;
}

fn current_rows<H: Host>(host: &H, st: &State) -> Vec<Row> {
    rows(
        &st.catalog,
        &st.config,
        &terms(host),
        &st.query,
        &st.expanded,
    )
}

fn layout(st: &State, window: [f32; 2]) -> Layout {
    Layout {
        window,
        config_mode: st.config.config_mode,
        compact: st.config.compact_list,
    }
}

fn inside(r: Rect, p: [f32; 2]) -> bool {
    r.contains(p)
}

fn rect4(r: Rect) -> [f32; 4] {
    [r.x, r.y, r.w, r.h]
}

/// `fit`: `text` cut with `...` to `max` pixels wide.
fn fit<H: Host>(host: &H, text: &str, max: f32) -> String {
    if host.width(text) <= max {
        return text.to_owned();
    }
    let mut s: String = text.to_owned();
    while !s.is_empty() && host.width(&format!("{s}...")) > max {
        s.pop();
    }
    format!("{s}...")
}

/// `text` broken into lines no wider than `max`.
fn wrap<H: Host>(host: &H, text: &str, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let next = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if host.width(&next) > max && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                line = word.to_owned();
            } else {
                line = next;
            }
        }
        lines.push(line);
    }
    lines
}

fn button<H: Host>(host: &H, b: &mut H::Batch, r: Rect, label: &str, mouse: [f32; 2], on: bool) {
    let hot = on && inside(r, mouse);
    host.fill(b, rect4(r), if hot { 0xFFFFFFFF } else { 0xFF000000 });
    let fill = if !on {
        0xFF303030
    } else if hot {
        0xFF6C6C9A
    } else {
        0xFF4A4A4A
    };
    host.fill(b, [r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0], fill);
    let label = fit(host, label, r.w - 4.0);
    let w = host.width(&label);
    let color = if on { 0xFFFFFF } else { 0xA0A0A0 };
    host.text(
        b,
        &label,
        [r.x + ((r.w - w) / 2.0).floor(), r.y + 6.0],
        color,
        true,
    );
}

fn mods_button<H: Host>(host: &H, st: &State, window: [f32; 2], id: &str) -> (Rect, String) {
    let n = st.catalog.displayed_count(&st.config);
    let base = host.tr("modmenu.title", "Mods");
    let style = if id == "title" {
        st.config.mods_button_style
    } else {
        TitleButtonStyle::Classic
    };
    let label = if st.config.mod_count_location.on_mods_button() && !style.short_text() {
        format!("{base} ({n})")
    } else {
        base
    };
    let w = (host.width(&label) + 16.0).max(48.0);
    let _ = window;
    (Rect::new(6.0, 6.0, w, 20.0), label)
}

fn badge_width<H: Host>(host: &H, b: Badge) -> f32 {
    host.width(&host.tr(b.key(), b.fallback())) + 6.0
}

fn draw_badge<H: Host>(host: &H, b: &mut H::Batch, at: [f32; 2], badge: Badge) -> f32 {
    let label = host.tr(badge.key(), badge.fallback());
    let w = host.width(&label) + 6.0;
    let rgb = |c: u32| 0xFF00_0000 | (c & 0x00FF_FFFF);
    host.fill(b, [at[0], at[1], w, 11.0], rgb(badge.outline()));
    host.fill(
        b,
        [at[0] + 1.0, at[1] + 1.0, w - 2.0, 9.0],
        rgb(badge.fill()),
    );
    host.text(b, &label, [at[0] + 3.0, at[1] + 2.0], 0xCACACA, false);
    w + 3.0
}

/// `native_screen_render_post`: the button, or the open menu.
pub fn render_post<H: Host>(
    host: &H,
    batch: &mut H::Batch,
    id: &str,
    window: [f32; 2],
    mouse: [f32; 2],
) {
    if !button_screen(id) {
        with(host, |st| st.open = false);
        return;
    }
    let (open, window_btn) = with(host, |st| {
        st.frame = st.frame.wrapping_add(1);
        if st.refreshed == u32::MAX || st.frame.wrapping_sub(st.refreshed) > 300 {
            refresh(host, st);
        }
        let modify = if id == "title" {
            st.config.modify_title_screen
        } else {
            st.config.modify_game_menu
        };
        (st.open, modify)
    });
    if !open {
        if window_btn {
            let (r, label) = with(host, |st| mods_button(host, st, window, id));
            button(host, batch, r, &label, mouse, true);
        }
        return;
    }
    with(host, |st| draw_menu(host, st, batch, window, mouse));
}

fn draw_menu<H: Host>(
    host: &H,
    st: &mut State,
    b: &mut H::Batch,
    window: [f32; 2],
    mouse: [f32; 2],
) {
    let l = layout(st, window);
    let list_rows = current_rows(host, st);
    let list = l.list();
    let row_h = l.row_height();
    let visible = l.rows_visible().max(1);
    st.first = st.first.min(list_rows.len().saturating_sub(visible));

    host.fill(b, [0.0, 0.0, window[0], window[1]], 0xE0101010);
    let title = host.tr("modmenu.title", "Mods");
    let tw = host.width(&title);
    host.text(
        b,
        &title,
        [((window[0] - tw) / 2.0).floor(), 8.0],
        0xFFFFFF,
        true,
    );

    // Search box.
    let s = l.search_box();
    host.fill(b, rect4(s), 0xFFA0A0A0);
    host.fill(b, [s.x + 1.0, s.y + 1.0, s.w - 2.0, s.h - 2.0], 0xFF000000);
    if st.query.is_empty() {
        let hint = host.tr("modmenu.search", "Search for mods");
        host.text(b, &hint, [s.x + 4.0, s.y + 6.0], 0x707070, false);
        host.text(b, "_", [s.x + 4.0, s.y + 6.0], 0xE0E0E0, false);
    } else {
        let shown = fit(host, &format!("{}_", st.query), s.w - 8.0);
        host.text(b, &shown, [s.x + 4.0, s.y + 6.0], 0xE0E0E0, false);
    }

    // Sorting and library buttons.
    if !st.config.config_mode {
        let sort = host.tr(st.config.sorting.key(), st.config.sorting.fallback());
        let libs = host.tr(
            st.config.show_libraries.key(),
            st.config.show_libraries.fallback(),
        );
        let [rs, rl] = l.filter_buttons(host.width(&sort), host.width(&libs));
        button(host, b, rs, &sort, mouse, true);
        button(host, b, rl, &libs, mouse, true);
    }

    // The list.
    host.fill(b, rect4(list), 0x66000000);
    for (n, row) in list_rows.iter().enumerate().skip(st.first).take(visible) {
        let y = list.y + (n - st.first) as f32 * row_h;
        let Some(m) = st.catalog.get(row.id()) else {
            continue;
        };
        let selected = st.selected.as_deref() == Some(m.id.as_str());
        let hot = inside(Rect::new(list.x, y, list.w, row_h), mouse);
        if selected {
            host.fill(b, [list.x, y, list.w, row_h], 0xFFFFFFFF);
            host.fill(
                b,
                [list.x + 1.0, y + 1.0, list.w - 2.0, row_h - 2.0],
                0xFF000000,
            );
        } else if hot {
            host.fill(b, [list.x, y, list.w, row_h], 0x30FFFFFF);
        }
        let indent = if matches!(row, Row::Child { .. }) {
            14.0
        } else {
            0.0
        };
        let mut x = list.x + 6.0 + indent;
        match row {
            Row::Parent { expanded, .. } => {
                host.text(
                    b,
                    if *expanded { "v" } else { ">" },
                    [x, y + 3.0],
                    0xA0A0A0,
                    false,
                );
                x += 10.0;
            }
            Row::Child { last, .. } => {
                host.fill(
                    b,
                    [
                        list.x + 10.0,
                        y,
                        1.0,
                        if *last { row_h / 2.0 } else { row_h },
                    ],
                    0xFF808080,
                );
                host.fill(b, [list.x + 10.0, y + row_h / 2.0, 8.0, 1.0], 0xFF808080);
            }
            Row::Independent(_) => {}
        }
        let room = list.w - (x - list.x) - 8.0;
        let name = fit(host, &m.translated_name, room);
        host.text(b, &name, [x, y + 3.0], 0xFFFFFF, false);
        if !l.compact {
            let mut bx = x;
            if !st.config.hide_badges {
                for badge in &m.badges {
                    if bx + badge_width(host, *badge) < list.x + list.w - 4.0 {
                        bx += draw_badge(host, b, [bx, y + 14.0], *badge);
                    }
                }
            }
            if m.badges.is_empty() || st.config.hide_badges {
                let line = fit(host, &m.summary, room);
                host.text(b, &line, [x, y + 14.0], 0x808080, false);
            }
            if !m.version.is_empty() {
                let line = fit(host, &m.version, room);
                host.text(b, &line, [x, y + 25.0], 0x707070, false);
            }
        }
    }
    let count = st.catalog.showing(&list_rows);
    let footer = showing_text(host, count.0, count.1);
    host.text(b, &footer, [4.0, window[1] - 20.0], 0xA0A0A0, false);

    // The details.
    let rx = l.right_pane_x();
    if let Some(m) = st.selected.as_deref().and_then(|id| st.catalog.get(id)) {
        let mut y = 48.0;
        let name = fit(host, &m.translated_name, l.pane_width() - 8.0);
        host.text(b, &name, [rx, y], 0xFFFFFF, true);
        y += 12.0;
        if !m.version.is_empty() {
            let v = host
                .tr("modmenu.version", "Version: %s")
                .replace("%s", &m.version);
            host.text(b, &v, [rx, y], 0xA0A0A0, false);
            y += 11.0;
        }
        if !m.authors.is_empty() {
            let a = host
                .tr("modmenu.authorPrefix", "By %s")
                .replace("%s", &m.authors.join(", "));
            host.text(b, &a, [rx, y], 0xA0A0A0, false);
        }
        if !st.config.hide_badges {
            let mut bx = rx;
            for badge in &m.badges {
                bx += draw_badge(host, b, [bx, 84.0], *badge);
            }
        }
        let d = l.description();
        let mut ly = d.y;
        if let Some(p) = &m.problem {
            for line in wrap(host, p, d.w) {
                host.text(b, &line, [d.x, ly], 0xFF5555, false);
                ly += 10.0;
            }
            ly += 4.0;
        }
        for line in wrap(host, &m.description, d.w) {
            if ly + 9.0 > d.y + d.h {
                break;
            }
            host.text(b, &line, [d.x, ly], 0xCCCCCC, false);
            ly += 10.0;
        }
    }
    let done = host.tr("gui.done", "Done");
    button(host, b, l.done_button(), &done, mouse, true);
}

fn showing_text<H: Host>(host: &H, mods: usize, libs: usize) -> String {
    let one = |n: usize| if n == 1 { "1" } else { "n" };
    if libs == 0 {
        let key = format!("modmenu.showingMods.{}", one(mods));
        let fb = if mods == 1 {
            "Showing %s mod"
        } else {
            "Showing %s mods"
        };
        return host.tr(&key, fb).replace("%s", &mods.to_string());
    }
    if mods == 0 {
        let key = format!("modmenu.showingLibraries.{}", one(libs));
        let fb = if libs == 1 {
            "Showing %s library"
        } else {
            "Showing %s libraries"
        };
        return host.tr(&key, fb).replace("%s", &libs.to_string());
    }
    let key = format!("modmenu.showingModsLibraries.{}.{}", one(mods), one(libs));
    let fb = format!(
        "Showing %s {} and %s {}",
        if mods == 1 { "mod" } else { "mods" },
        if libs == 1 { "library" } else { "libraries" }
    );
    host.tr(&key, &fb)
        .replacen("%s", &mods.to_string(), 1)
        .replacen("%s", &libs.to_string(), 1)
}

/// A mouse button went down over a screen; true when Mod Menu took it (cancel it).
pub fn mouse_pressed<H: Host>(
    host: &H,
    id: &str,
    window: [f32; 2],
    mouse: [f32; 2],
    button: i32,
) -> bool {
    if !button_screen(id) {
        return false;
    }
    with(host, |st| {
        if !st.open {
            let modify = if id == "title" {
                st.config.modify_title_screen
            } else {
                st.config.modify_game_menu
            };
            if modify && button == 0 {
                let (r, _) = mods_button(host, st, window, id);
                if inside(r, mouse) {
                    refresh(host, st);
                    st.open = true;
                    st.first = 0;
                    return true;
                }
            }
            return false;
        }
        if button != 0 {
            return true;
        }
        let l = layout(st, window);
        if inside(l.done_button(), mouse) {
            st.open = false;
            return true;
        }
        if !st.config.config_mode {
            let sort = host.tr(st.config.sorting.key(), st.config.sorting.fallback());
            let libs = host.tr(
                st.config.show_libraries.key(),
                st.config.show_libraries.fallback(),
            );
            let [rs, rl] = l.filter_buttons(host.width(&sort), host.width(&libs));
            if inside(rs, mouse) {
                st.config.sorting = st.config.sorting.cycle(1);
                save(host, st);
                return true;
            }
            if inside(rl, mouse) {
                st.config.show_libraries = st.config.show_libraries.cycle(1);
                save(host, st);
                return true;
            }
        }
        let list_rows = current_rows(host, st);
        let row_h = l.row_height();
        let list = l.list();
        if inside(list, mouse) {
            let n = ((mouse[1] - list.y) / row_h).floor() as usize + st.first;
            if let Some(row) = list_rows.get(n) {
                let id = row.id().to_owned();
                // A parent opens or closes; its second click on the open one folds it.
                if let Row::Parent { expanded, .. } = row {
                    if st.selected.as_deref() == Some(id.as_str()) {
                        if *expanded {
                            st.expanded.remove(&id);
                        } else {
                            st.expanded.insert(id.clone());
                        }
                    } else {
                        st.expanded.insert(id.clone());
                    }
                }
                st.selected = Some(id);
            }
        }
        true
    })
}

/// The wheel (up positive) over a screen; true when Mod Menu took it.
pub fn scrolled<H: Host>(host: &H, id: &str, window: [f32; 2], wheel: f64) -> bool {
    if !button_screen(id) {
        return false;
    }
    with(host, |st| {
        if !st.open {
            return false;
        }
        let l = layout(st, window);
        let n = current_rows(host, st).len();
        let max_first = n.saturating_sub(l.rows_visible().max(1));
        let step = if wheel > 0.0 { -2_i64 } else { 2_i64 };
        st.first = (st.first as i64 + step).clamp(0, max_first as i64) as usize;
        true
    })
}

/// A named key went down; true when Mod Menu took it.
pub fn key_pressed<H: Host>(host: &H, id: &str, window: [f32; 2], key: &str) -> bool {
    if !button_screen(id) {
        return false;
    }
    with(host, |st| {
        if !st.open {
            return false;
        }
        match key {
            "key.keyboard.escape" => st.open = false,
            "key.keyboard.backspace" => {
                st.query.pop();
                st.first = 0;
            }
            "key.keyboard.up" | "key.keyboard.down" => {
                let list_rows = current_rows(host, st);
                if list_rows.is_empty() {
                    return true;
                }
                let at = st
                    .selected
                    .as_deref()
                    .and_then(|s| list_rows.iter().position(|r| r.id() == s));
                let next = match (key, at) {
                    ("key.keyboard.up", Some(i)) => i.saturating_sub(1),
                    ("key.keyboard.up", None) => list_rows.len() - 1,
                    (_, Some(i)) => (i + 1).min(list_rows.len() - 1),
                    (_, None) => 0,
                };
                st.selected = Some(list_rows[next].id().to_owned());
                let l = layout(st, window);
                let px = reveal(&l, st.first as f32 * l.row_height(), next);
                st.first = (px / l.row_height()).round() as usize;
            }
            _ => {}
        }
        true
    })
}

/// A character was typed; true when Mod Menu took it.
pub fn char_typed<H: Host>(host: &H, id: &str, c: char) -> bool {
    if !button_screen(id) {
        return false;
    }
    with(host, |st| {
        if !st.open {
            return false;
        }
        if !c.is_control() && st.query.chars().count() < 64 {
            st.query.push(c);
            st.first = 0;
        }
        true
    })
}

/// Options > Mods lists Mod Menu too.
pub fn listed(mods: &mut Vec<crate::game::starling::native_compat::NativeMod>) {
    mods.push(crate::game::starling::native_compat::NativeMod {
        id: ID.into(),
        title: format!("Mod Menu {VERSION}"),
        description: DESCRIPTION.into(),
        keys: Vec::new(),
    });
}

impl Host for crate::game::Game<'_> {
    type Batch = crate::hud::HudBatch;
    fn fill(&self, batch: &mut Self::Batch, rect: [f32; 4], argb: u32) {
        self.native_fill(batch, rect, argb);
    }
    fn text(&self, batch: &mut Self::Batch, text: &str, at: [f32; 2], rgb: u32, shadow: bool) {
        self.native_text(batch, text, at, rgb, shadow);
    }
    fn width(&self, text: &str) -> f32 {
        self.native_text_width_old(text)
    }
    fn tr(&self, key: &str, fallback: &str) -> String {
        self.translate(key).unwrap_or_else(|| fallback.to_owned())
    }
    fn installed(&self) -> Vec<RawMod> {
        self.settings
            .mods
            .installed
            .iter()
            .map(|i| RawMod {
                id: i.id.clone(),
                title: i.title.clone(),
                description: i.description.clone(),
                problem: i.problem.clone(),
                native: i.native.is_some(),
                has_settings: i
                    .native
                    .as_ref()
                    .is_some_and(|n| !n.mappings.is_empty() || !n.settings.is_empty()),
            })
            .collect()
    }
    fn instance_dir(&self) -> PathBuf {
        self.native_instance_dir()
    }
    fn game_version(&self) -> String {
        horizon_core::version::VERSION_ID.to_owned()
    }
}

#[allow(dead_code)]
fn _unused(_: LibraryVisibility) {}
