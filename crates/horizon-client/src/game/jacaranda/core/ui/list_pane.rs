//! The rail down the left: what gets effects, and the toggles and armor kinds.

use super::app::{Entry, JacarandaApp, Kind};
use super::effects_page::EffectsPage;
use super::gfx::Gfx;
use super::paint::{self, ellipsize};
use super::theme::theme;
use super::ui::Ui;

/// The stand-ins a rare row cycles through when nothing else names an item.
pub const EVERY: [&str; 6] = [
    "minecraft:diamond_sword",
    "minecraft:apple",
    "minecraft:bow",
    "minecraft:iron_pickaxe",
    "minecraft:totem_of_undying",
    "minecraft:book",
];

pub struct ListPane;

impl Default for ListPane {
    fn default() -> Self {
        Self::new()
    }
}

impl ListPane {
    pub fn new() -> Self {
        Self
    }

    pub fn draw(
        &self,
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) {
        if app.armor {
            self.draw_armor(app, g, x0, y0, x1, y1);
        } else {
            self.draw_items(app, g, x0, y0, x1, y1);
        }
    }

    fn draw_items(
        &self,
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) {
        let t = theme();
        g.fill(x0, y0, x1, y1, t.rail);
        let add_h = 19;
        let add_y = y1 - add_h - 7;
        let sid = "list/scroll";
        app.ui.begin_scroll(g, sid, x0, y0 + 4, x1, add_y - 5);
        let open = app.selected();
        let w = x1 - x0;
        let mut y = caption(g, "What gets effects", 2, w);
        let entries = app.entries();
        for entry in &entries {
            if entry.kind() != Kind::Rule {
                row(app, g, *entry, *entry == open, 5, y, w - 5);
                y += 32;
            }
        }
        y = caption(g, "Your items", y + 6, w);
        let mut mine = 0;
        for entry in &entries {
            if entry.kind() == Kind::Rule {
                row(app, g, *entry, *entry == open, 5, y, w - 5);
                y += 32;
                mine += 1;
            }
        }
        if mine == 0 {
            for line in app.ui.wrap(
                g,
                "None yet. Add an item, a kind of item or a group of your own below.",
                w - 20,
            ) {
                g.text(&line, 10, y + 2, t.ink_3);
                y += 11;
            }
        }
        app.ui.end_scroll(g, sid, x0, y0 + 4, x1, add_y - 5, y + 6);
        g.fill(x0, add_y - 5, x1, add_y - 4, t.sep);
        if app.ui.button(
            g,
            "list/add",
            x0 + 6,
            add_y,
            w - 12,
            add_h,
            "+ Add an item or a group",
            false,
        ) {
            app.open_add();
        }
        if app.ui.hover(x0 + 6, add_y, x1 - 6, add_y + add_h) {
            app.ui.tooltip("Give one item, every item of a kind (like swords), or a group of items you name a style of their own.");
        }
    }

    fn draw_armor(
        &self,
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) {
        let t = theme();
        g.fill(x0, y0, x1, y1, t.rail);
        let sid = "list/armor";
        app.ui.begin_scroll(g, sid, x0, y0 + 4, x1, y1 - 4);
        let open = app.selected();
        let w = x1 - x0;
        let mut y = caption(g, "Worn armor", 2, w);
        let (rx0, rx1) = (5, w - 5);
        let switch_x = rx1 - 5 - 30;
        let tw = switch_x - 4 - (rx0 + 24);
        let worn = app.config.contexts.armor;
        g.item("minecraft:armor_stand", false, rx0 + 4, y + 3);
        let title = ellipsize(g, "On worn armor", tw);
        paint::ink(
            g,
            &title,
            rx0 + 24,
            y + 6,
            if worn { t.ink_1 } else { t.ink_off },
        );
        let subtitle = ellipsize(
            g,
            if worn {
                "Outline and glow when worn"
            } else {
                "Off: only held and dropped"
            },
            tw,
        );
        g.text(&subtitle, rx0 + 24, y + 17, t.ink_3);
        let now = app.ui.toggle(g, "list/armor/worn", switch_x, y + 7, worn);
        if app.ui.hover(rx0, y, rx1, y + 30) {
            app.ui.tooltip("Armor being worn (by you, others, mobs and armor stands) gets its outline and glow.");
        }
        if now != worn {
            app.config.contexts.armor = now;
            app.preview.generation += 1;
            app.changed();
        }
        y += 32;
        y = caption(g, "Kinds of armor", y + 6, w);
        for entry in app.armor_entries() {
            let selected = !app.trims && entry == open;
            row(app, g, entry, selected, 5, y, w - 5);
            y += 32;
        }
        for line in app.ui.wrap(
            g,
            "Each kind gets the enchanted items' style until you give it its own.",
            w - 20,
        ) {
            g.text(&line, 10, y + 4, t.ink_3);
            y += 11;
        }
        y = caption(g, "Armor trims", y + 10, w);
        y = trims_row(app, g, 5, y, w - 5);
        app.ui.end_scroll(g, sid, x0, y0 + 4, x1, y1 - 4, y + 10);
    }
}

fn trims_row(app: &mut JacarandaApp, g: &mut dyn Gfx, x0: i32, y: i32, x1: i32) -> i32 {
    let t = theme();
    let enabled = app.config.trims.enabled;
    let pulse = app.config.trims.pulse;
    let sel = app.trims;
    let switch_x = x1 - 5 - 30;
    let hot = app.ui.hover(x0, y, switch_x - 3, y + 30);
    if sel {
        paint::bevel(g, x0, y, x1, y + 30, t.pressed.with_face(t.j100), 2, true);
    } else if hot {
        paint::bevel(g, x0, y, x1, y + 30, t.light.with_face(t.j50), 2, false);
    }
    let top = if sel { y + 2 } else { y };
    g.item(
        "minecraft:sentry_armor_trim_smithing_template",
        false,
        x0 + 4,
        top + 3,
    );
    let tx = x0 + 24;
    let tw = switch_x - 4 - tx;
    let ink = if sel {
        t.ink_accent
    } else if enabled {
        t.ink_1
    } else {
        t.ink_off
    };
    let label = ellipsize(g, "Glowing trims", tw);
    paint::ink(g, &label, tx, top + 6, ink);
    let summary = if !enabled {
        "Off"
    } else if pulse {
        "Pulsing"
    } else {
        "Glowing"
    };
    let summary = ellipsize(g, summary, tw);
    g.text(&summary, tx, top + 17, t.ink_3);
    let now = app
        .ui
        .toggle(g, "list/armor/trims", switch_x, top + 7, enabled);
    if app.ui.hover(switch_x - 2, y, x1, y + 30) {
        app.ui.tooltip(if enabled {
            "On. Click to switch it off."
        } else {
            "Off. Click to switch it on."
        });
    }
    if now != enabled {
        app.config.trims.enabled = now;
        app.changed();
    }
    if app.ui.click(x0, y, x1, y + 30) {
        app.open_trims();
    }
    y + 30 + 2
}

fn caption(g: &mut dyn Gfx, text: &str, y: i32, w: i32) -> i32 {
    let t = theme();
    paint::heading(g, text, 9, y + 4, t.ink_3);
    g.fill(9, y + 16 - 2, w - 9, y + 16 - 1, t.sep);
    y + 16 + 2
}

fn row(app: &mut JacarandaApp, g: &mut dyn Gfx, entry: Entry, sel: bool, x0: i32, y: i32, x1: i32) {
    let t = theme();
    let tx = x0 + 24;
    let switch_x = x1 - 5 - 30;
    let hot = app.ui.hover(x0, y, switch_x - 3, y + 30);
    if sel {
        paint::bevel(g, x0, y, x1, y + 30, t.pressed.with_face(t.j100), 2, true);
    } else if hot {
        paint::bevel(g, x0, y, x1, y + 30, t.light.with_face(t.j50), 2, false);
    }
    let top = if sel { y + 2 } else { y };
    icon(app, g, entry, x0 + 4, top + 5);
    let tw = switch_x - 4 - tx;
    let on = app.entry_on(entry);
    let ink = if sel {
        t.ink_accent
    } else if on {
        t.ink_1
    } else {
        t.ink_off
    };
    let name = ellipsize(g, &app.entry_name(entry), tw);
    paint::ink(g, &name, tx, top + 6, ink);
    let text = summary(app, entry);
    let shown = ellipsize(g, &text, tw);
    g.text(&shown, tx, top + 17, t.ink_3);
    if entry.kind() != Kind::Armor {
        let id = format!("list/on/{}", EffectsPage::key(entry));
        let now = app.ui.toggle(g, &id, switch_x, top + 7, on);
        if app.ui.hover(switch_x - 2, y, x1, y + 30) {
            app.ui.tooltip(if on {
                "On. Click to switch it off."
            } else {
                "Off. Click to switch it on."
            });
        }
        if now != on {
            app.set_entry_on(entry, now);
        }
    }
    if app.ui.click(x0, y, x1, y + 30) {
        app.select(entry);
    }
}

fn icon(app: &mut JacarandaApp, g: &mut dyn Gfx, entry: Entry, x: i32, y: i32) {
    match entry.kind() {
        Kind::Enchanted => g.item("minecraft:enchanted_book", true, x, y - 2),
        Kind::Rare => g.item("minecraft:totem_of_undying", false, x, y - 2),
        Kind::Rule | Kind::Armor => {
            let grouped = app.group_of(entry).is_some();
            if grouped {
                let items = app.examples(entry);
                if items.len() > 1 {
                    g.item(&items[0], false, x - 3, y - 4);
                    g.item(&items[1], false, x + 3, y + 2);
                    return;
                }
            }
            let Some(rule) = app.rule_of(entry).cloned() else {
                return;
            };
            let items: Vec<String> = match rule.kind {
                super::super::rules::TargetKind::Item => vec![rule.target.clone()],
                super::super::rules::TargetKind::Tag => app.platform().tag_items(&rule.target),
                super::super::rules::TargetKind::Group => app
                    .config
                    .groups
                    .get(&rule.target)
                    .map_or_else(Vec::new, |group| group.items.clone()),
                super::super::rules::TargetKind::Mod => app.mod_items(&rule.target),
                super::super::rules::TargetKind::Any => {
                    EVERY.iter().map(|s| (*s).to_string()).collect()
                }
                super::super::rules::TargetKind::Enchantment => {
                    if rule.scoped() {
                        app.examples(entry)
                    } else {
                        vec![
                            super::super::rules::enchantments::item_for(&rule.target).to_string(),
                            "minecraft:enchanted_book".into(),
                        ]
                    }
                }
            };
            if items.is_empty() {
                g.logo(x, y - 2, 16);
            } else {
                let at = (g.millis() / 1200).rem_euclid(items.len() as i64) as usize;
                g.item(&items[at], false, x, y - 2);
            }
        }
    }
}

pub fn summary(app: &mut JacarandaApp, entry: Entry) -> String {
    if entry.kind() == Kind::Armor {
        return if app.entry_on(entry) {
            "Like enchanted items".into()
        } else {
            "Nothing (enchanted items are off)".into()
        };
    }
    if !app.entry_on(entry) {
        return "Off".into();
    }
    let label = app.style_label(entry);
    let style = if label != "No effects" && label != "Item's colors" {
        format!("{label} style")
    } else {
        label
    };
    match app.group_of(entry) {
        Some(group) => {
            let n = group.items.len() + group.tags.len();
            let count = if n == 1 {
                "1 item".to_string()
            } else {
                format!("{n} items")
            };
            format!("{count}, {style}")
        }
        None => style,
    }
}
