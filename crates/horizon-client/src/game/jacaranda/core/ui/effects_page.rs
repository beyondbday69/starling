//! The page of one row: its style chips and the settings of every effect.

use super::super::{
    color::{Argb, Gradient},
    fx::HaloKey,
    rules::{Condition, TargetKind, enchantments},
    style::{
        ColorAnimation, EmitShape, Emitter, Falloff, GlintMode, GlyphAlphabet, GlyphMotion,
        GradientAxis, HaloShape, OutlineMode, Space, Style, TrailMotion, TrailPreset, TrailShape,
    },
};
use super::add_popup::AddPopup;
use super::app::{Entry, JacarandaApp, Kind};
use super::form::Form;
use super::gfx::Gfx;
use super::paint::{self, ellipsize};
use super::popups::{ConfirmPopup, Entry as PopupEntry, Icon, PickerPopup, TextPopup};
use super::preview_pane::PreviewPane;
use super::theme::theme;

const SPARKLES: [(&str, &str); 13] = [
    ("jacaranda:sparkle", "Sparkles"),
    ("jacaranda:petal", "Petals"),
    ("jacaranda:blossom", "Blossoms"),
    ("jacaranda:star", "Stars"),
    ("jacaranda:heart", "Hearts"),
    ("jacaranda:ember", "Embers"),
    ("jacaranda:dot", "Dots"),
    ("jacaranda:ring", "Rings"),
    ("jacaranda:flare", "Flares"),
    ("jacaranda:snowflake", "Snowflakes"),
    ("jacaranda:spark", "Sparks"),
    ("jacaranda:twinkle", "Twinkles"),
    ("jacaranda:pixel", "Pixels"),
];

const TRAIL_PARTICLES: [(&str, &str); 14] = [
    ("", "None"),
    ("jacaranda:sparkle", "Sparkles"),
    ("jacaranda:petal", "Petals"),
    ("jacaranda:blossom", "Blossoms"),
    ("jacaranda:star", "Stars"),
    ("jacaranda:heart", "Hearts"),
    ("jacaranda:ember", "Embers"),
    ("jacaranda:snowflake", "Snowflakes"),
    ("jacaranda:spark", "Sparks"),
    ("jacaranda:twinkle", "Twinkles"),
    ("jacaranda:pixel", "Pixels"),
    ("jacaranda:glyph", "Letters"),
    ("jacaranda:dot", "Dots"),
    ("jacaranda:flare", "Flares"),
];

const OUTLINE_MODES: [&str; 3] = ["Solid", "Gradient", "Glint"];
const ANIMATIONS: [&str; 6] = ["Still", "Scroll", "Pulse", "Breathe", "Shimmer", "Rainbow"];
const FALLOFFS: [&str; 7] = [
    "Linear",
    "Smooth",
    "Quadratic",
    "Exponential",
    "Gaussian",
    "Light-like",
    "Hard edge",
];
const GLINT_MODES: [&str; 3] = ["Tinted", "Full image", "Off"];
const GLYPH_ALPHABETS: [&str; 9] = [
    "Enchanting table",
    "Illager runes",
    "Cyrillic",
    "Greek",
    "Hiragana",
    "Katakana",
    "Elder Futhark runes",
    "Hangul",
    "Nordic runes",
];
const GLYPH_MOTIONS: [&str; 4] = ["Rise", "Orbit", "Swirl", "Drift"];
const GRADIENT_AXES: [&str; 5] = [
    "Top to bottom",
    "Left to right",
    "Diagonal",
    "Center out",
    "Around",
];
const HALO_SHAPES: [&str; 8] = [
    "Soft light",
    "Ring",
    "Rays",
    "Star",
    "Diamond",
    "Flare",
    "Square",
    "Custom image",
];
const SPACES: [&str; 2] = ["With the item", "In the world"];
const TRAIL_MOTIONS: [&str; 6] = ["Auto", "Rise", "Fall", "Drift", "Stay", "Burst"];
const TRAIL_SHAPES: [&str; 9] = [
    "Arc",
    "Streak",
    "Flame",
    "Frost",
    "Lightning",
    "Smoke",
    "Pixel",
    "Stardust",
    "Runes",
];
const TRAIL_PRESETS: [&str; 10] = [
    "Jacaranda",
    "Inferno",
    "Frostbite",
    "Storm",
    "Arcane",
    "Starlight",
    "Shadow",
    "Eight bit",
    "Blossom",
    "Sweetheart",
];
const EMIT_SHAPES: [&str; 5] = [
    "On the item",
    "Along the edge",
    "From the center",
    "Around the item",
    "From the tip",
];

/// The eight parts of a look, in the order the rows list them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Part {
    Outline,
    Glow,
    Particles,
    Glyphs,
    Halo,
    Light,
    Trail,
    Item,
}

impl Part {
    pub const VALUES: [Self; 8] = [
        Self::Outline,
        Self::Glow,
        Self::Particles,
        Self::Glyphs,
        Self::Halo,
        Self::Light,
        Self::Trail,
        Self::Item,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Outline => "Outline",
            Self::Glow => "Glow",
            Self::Particles => "Sparkles",
            Self::Glyphs => "Enchanting letters",
            Self::Halo => "Halo",
            Self::Light => "Light",
            Self::Trail => "Swing trail",
            Self::Item => "The item itself",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Outline => "A line round it",
            Self::Glow => "Soft light round it",
            Self::Particles => "Bits that drift off",
            Self::Glyphs => "Letters circling it",
            Self::Halo => "A shape behind it",
            Self::Light => "Lights up around it",
            Self::Trail => "Follows a swung weapon",
            Self::Item => "Its light and glint",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Self::Outline => "A line around the item.",
            Self::Glow => "A soft light that follows the item's shape.",
            Self::Particles => {
                "Little bits that drift off it, left in the world where they appear."
            }
            Self::Glyphs => "Enchanting table letters or illager runes around the item.",
            Self::Halo => "A shape behind the item, facing you.",
            Self::Light => "Colored light on what is around the item.",
            Self::Trail => "A streak of light behind the blade when a weapon is swung.",
            Self::Item => "How the item itself is lit, and the color of its enchantment glint.",
        }
    }
}

/// Which emitter a picked particle lands in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ParticleTarget {
    First,
    At(usize),
    Fresh,
    Trail,
}

/// Which gradient an inline colour control edits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Colors {
    Outline,
    Glow,
    Halo,
    Emitter(usize),
    Trail,
    Glint,
}

impl Colors {
    fn get(self, style: &Style) -> Option<Gradient> {
        match self {
            Self::Outline => {
                if style.outline.mode == OutlineMode::Glint {
                    None
                } else {
                    Some(style.outline.colors.clone())
                }
            }
            Self::Glow => Some(style.glow.colors.clone()),
            Self::Halo => Some(style.halo.colors.clone()),
            Self::Emitter(index) => style
                .particles
                .emitters
                .get(index)
                .map(|emitter| emitter.colors.clone()),
            Self::Trail => Some(style.trail.colors.clone()),
            Self::Glint => Some(style.glint.colors.clone()),
        }
    }

    fn set_solid(self, style: &mut Style, color: Argb) {
        let gradient = Gradient::solid(color);
        match self {
            Self::Outline => style.outline.colors = gradient,
            Self::Glow => style.glow.colors = gradient,
            Self::Halo => style.halo.colors = gradient,
            Self::Emitter(index) => {
                if let Some(emitter) = style.particles.emitters.get_mut(index) {
                    emitter.colors = gradient;
                }
            }
            Self::Trail => style.trail.colors = gradient,
            Self::Glint => style.glint.colors = gradient,
        }
    }

    fn set_gradient(self, style: &mut Style, gradient: &Gradient) {
        match self {
            Self::Outline => style.outline.colors = gradient.clone(),
            Self::Glow => style.glow.colors = gradient.clone(),
            Self::Halo => style.halo.colors = gradient.clone(),
            Self::Emitter(index) => {
                if let Some(emitter) = style.particles.emitters.get_mut(index) {
                    emitter.colors = gradient.clone();
                }
            }
            Self::Trail => style.trail.colors = gradient.clone(),
            Self::Glint => style.glint.colors = gradient.clone(),
        }
    }
}

pub struct EffectsPage {
    open: Option<Part>,
}

impl Default for EffectsPage {
    fn default() -> Self {
        Self::new()
    }
}

impl EffectsPage {
    pub fn new() -> Self {
        Self { open: None }
    }

    pub fn draw(
        &mut self,
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) {
        let t = theme();
        let entry = app.selected();
        let key = Self::key(entry);
        let hx = x0 + 10;
        let mut right = 0;
        if entry.kind() == Kind::Rule {
            let bw = 62;
            let mut bx = x1 - 10 - bw;
            right = bw + 8;
            if app
                .ui
                .button(g, "fx/remove", bx, y0 + 7, bw, 18, "Remove", false)
            {
                app.remove(entry);
                return;
            }
            if app.ui.hover(bx, y0 + 7, bx + bw, y0 + 25) {
                app.ui.tooltip(
                    "Takes it off the list: its items go back to what they would get anyway.",
                );
            }
            if app.group_of(entry).is_some() {
                bx -= bw + 6;
                right += bw + 6;
                if app
                    .ui
                    .button(g, "fx/rename", bx, y0 + 7, bw, 18, "Rename", false)
                {
                    let popup = TextPopup::full(
                        "Rename the group",
                        None,
                        &app.entry_name(entry),
                        "",
                        "Rename",
                        move |app: &mut JacarandaApp, name: &str| app.rename_group(entry, name),
                    );
                    app.ui.open(Box::new(popup));
                }
            }
        }
        let ellipsized = Self::ellipsize_heading(g, &app.entry_name(entry), x1 - hx - 10 - right);
        paint::heading(g, &ellipsized, hx, y0 + 9, t.ink_1);
        let about = ellipsize(g, &app.entry_about(entry), x1 - hx - 10 - right);
        g.text(&about, hx, y0 + 23, t.ink_3);
        if app
            .ui
            .hover(hx, y0 + 21, hx + g.text_width(&about), y0 + 32)
        {
            let note = app.entry_note(entry);
            app.ui.tooltip(&note);
        }
        let top = y0 + 36;
        g.fill(x0 + 8, top - 1, x1 - 8, top, t.sep);
        let size = ((x1 - x0) * 30 / 100).clamp(96, 190);
        let show_preview = app.entry_on(entry);
        let mx1 = if show_preview { x1 - (size + 18) } else { x1 };
        if show_preview {
            g.fill(mx1, top, mx1 + 1, y1, t.sep);
            g.fill(mx1 + 1, top, x1, y1, t.rail);
            PreviewPane::draw(app, g, mx1 + 9, top + 8, size);
        }
        let sid = format!("fx/scroll/{key}");
        app.ui.begin_scroll(g, &sid, x0, top, mx1, y1);
        let w = mx1 - x0;
        let mut cy = 6;
        if app.group_of(entry).is_some() {
            cy = Self::members(app, g, entry, 10, cy, w - 10);
        }
        if !app.entry_on(entry) {
            cy = Self::note(
                app,
                g,
                "Off. Switch it on in the list to give these items effects.",
                10,
                cy,
                w - 20,
            );
            if app
                .ui
                .button(g, "fx/on", 10, cy + 2, 110, 18, "Switch it on", true)
            {
                app.set_entry_on(entry, true);
            }
            app.ui.end_scroll(g, &sid, x0, top, mx1, y1, cy + 30);
        } else if entry.kind() == Kind::Armor {
            let text = format!(
                "{} get the enchanted items' style when enchanted, worn and held alike. The preview shows it.",
                app.entry_name(entry)
            );
            cy = Self::note(app, g, &text, 10, cy, w - 20);
            let give = "Give them their own style";
            let gw = g.text_width(give) + 20;
            if app.ui.button(g, "fx/own", 10, cy + 2, gw, 18, give, true) {
                app.make_editable(entry);
            }
            if app.ui.hover(10, cy + 2, 10 + gw, cy + 20) {
                app.ui.tooltip("Starts from the enchanted items' style; change it here without changing theirs.");
            }
            app.ui.end_scroll(g, &sid, x0, top, mx1, y1, cy + 30);
        } else if !app.editable(entry) {
            let text = if app.rule_of(entry).is_some_and(|rule| rule.look == "none") {
                "No effects (set in older settings)."
            } else {
                "Effects in each item's own colors (set in older settings)."
            };
            cy = Self::note(app, g, text, 10, cy, w - 20);
            if app
                .ui
                .button(g, "fx/edit", 10, cy + 2, 110, 18, "Edit them", true)
            {
                app.make_editable(entry);
            }
            app.ui.end_scroll(g, &sid, x0, top, mx1, y1, cy + 30);
        } else {
            if entry.kind() == Kind::Rule
                && app
                    .rule_of(entry)
                    .is_some_and(|rule| rule.kind == TargetKind::Enchantment)
            {
                cy = Self::which_ones(app, g, entry, &key, cy, w);
            }
            cy += Self::styles(app, g, entry, 10, cy, w - 10, y1 - top) + 6;
            let mut f = Form::at(&mut app.ui, g, &format!("tune/{key}"), 8, w - 8, cy);
            f.heading(g, "FINE TUNE");
            self.tune(app, &mut f, g, entry, &key);
            f.end(&mut app.ui);
            let height = f.height();
            app.ui.end_scroll(g, &sid, x0, top, mx1, y1, height);
        }
    }

    pub fn key(entry: Entry) -> String {
        match entry {
            Entry::EnchantedItems => "enchanted".into(),
            Entry::RareItems => "rare".into(),
            Entry::Rule(index) => format!("rule{index}"),
            Entry::Armor(slot) => format!("armor/{}", super::app::ARMOR_KINDS[slot].1),
        }
    }

    fn ellipsize_heading(g: &mut dyn Gfx, text: &str, width: i32) -> String {
        if paint::heading_width(g, text) <= width {
            return text.to_string();
        }
        let mut keep = text.chars().count();
        while keep > 0 {
            let head: String = text.chars().take(keep).collect::<String>() + "...";
            if paint::heading_width(g, &head) <= width {
                return head;
            }
            keep -= 1;
        }
        "...".into()
    }

    fn note(
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        text: &str,
        x: i32,
        mut y: i32,
        width: i32,
    ) -> i32 {
        let lines = app.ui.wrap(g, text, width);
        for line in lines {
            g.text(&line, x, y + 2, theme().ink_2);
            y += 11;
        }
        y + 4
    }
}

impl EffectsPage {
    fn members(
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        entry: Entry,
        x0: i32,
        mut y: i32,
        x1: i32,
    ) -> i32 {
        let t = theme();
        let Some(group) = app.group_of(entry).cloned() else {
            return y;
        };
        paint::heading(g, "Items in this group", x0, y + 2, t.ink_3);
        y += 16;
        let h = 20;
        let mut cx = x0;
        let last = group.items.len() + group.tags.len() <= 1;
        let mut members: Vec<(String, String, bool)> = Vec::new();
        for id in &group.items {
            members.push((id.clone(), app.platform().item_name(id), false));
        }
        for tag in &group.tags {
            members.push((
                tag.clone(),
                format!("{} (every one)", super::app::tag_name(tag)),
                true,
            ));
        }
        for (id, name, tag) in members {
            let label = ellipsize(g, &name, (x1 - x0 - 44).max(40));
            let cw = 20 + g.text_width(&label) + 20;
            if cx + cw > x1 && cx > x0 {
                cx = x0;
                y += h + 4;
            }
            paint::outline(g, cx, y, cx + cw, y + h, t.card_edge);
            g.fill(cx + 1, y + 1, cx + cw - 1, y + h - 1, t.card);
            if tag {
                let items = app.platform().tag_items(&id);
                if !items.is_empty() {
                    let at = (g.millis() / 1200).rem_euclid(items.len() as i64) as usize;
                    g.item(&items[at], false, cx + 2, y + 2);
                }
            } else {
                g.item(&id, false, cx + 2, y + 2);
            }
            g.text(&label, cx + 20, y + 6, t.ink_1);
            let bx = cx + cw - 16;
            let hot = !last && app.ui.hover(bx - 1, y + 3, bx + 13, y + h - 3);
            paint::cross(
                g,
                bx + 3,
                y + 7,
                if last {
                    t.ink_off
                } else if hot {
                    t.danger
                } else {
                    t.ink_2
                },
            );
            if app.ui.hover(bx - 1, y + 3, bx + 13, y + h - 3) {
                let tip = if last {
                    "A group keeps at least one item.".to_string()
                } else {
                    format!("Take {name} out of the group")
                };
                app.ui.tooltip(&tip);
            }
            if !last && app.ui.click(bx - 1, y + 3, bx + 13, y + h - 3) {
                app.remove_from_group(entry, &id, tag);
                return y + h + 8;
            }
            cx += cw + 4;
        }
        let add = "+ Add items to it";
        let aw = g.text_width(add) + 16;
        if cx + aw > x1 && cx > x0 {
            cx = x0;
            y += h + 4;
        }
        if app
            .ui
            .button(g, "fx/addto", cx, y + 1, aw, h - 2, add, false)
        {
            let popup = AddPopup::new(app.platform(), Some(entry));
            app.ui.open(Box::new(popup));
        }
        y + h + 10
    }

    fn which_ones(
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        entry: Entry,
        key: &str,
        y: i32,
        w: i32,
    ) -> i32 {
        let Some(rule) = app.rule_of(entry).cloned() else {
            return y;
        };
        let mut f = Form::at(&mut app.ui, g, &format!("which/{key}"), 8, w - 8, y);
        f.heading(g, "WHICH ONES");
        let max = enchantments::max_level(&rule.target);
        let mode = if rule.level_min > 0 && rule.level_min == rule.level_max {
            1
        } else if rule.level_min > 0 {
            2
        } else {
            0
        };
        let level = if rule.level_min > 0 {
            rule.level_min
        } else {
            max
        };
        if max > 1 || mode != 0 {
            let m = f.segmented(
                &mut app.ui,
                g,
                "Level",
                &["Any", "Only", "And up"],
                mode,
                Some("Any level of it, one level only, or a level and every one above it."),
            );
            if m != mode {
                app.set_levels(
                    entry,
                    if m == 0 { 0 } else { level },
                    if m == 1 { level } else { 0 },
                );
            } else if m != 0 {
                let top = max.max(level);
                let picked = if top > 6 {
                    let tip = if m == 2 {
                        "The level it takes, and every one above it."
                    } else {
                        "The level it takes."
                    };
                    f.int_slider(
                        &mut app.ui,
                        g,
                        if m == 1 { "Which level" } else { "From level" },
                        level,
                        1,
                        top.max(10),
                        max,
                        None,
                        Some(tip),
                    )
                } else {
                    let owned: Vec<String> = (0..top)
                        .map(|i| enchantments::roman(i + 1).to_string())
                        .collect();
                    let labels: Vec<&str> = owned.iter().map(String::as_str).collect();
                    let tip = if m == 2 {
                        "The level it takes, and every one above it."
                    } else {
                        "The level it takes."
                    };
                    f.segmented(
                        &mut app.ui,
                        g,
                        if m == 1 { "Which level" } else { "From level" },
                        &labels,
                        level - 1,
                        Some(tip),
                    ) + 1
                };
                if picked != level {
                    app.set_levels(entry, picked, if m == 1 { picked } else { 0 });
                }
            }
        }
        let scoped = app.rule_of(entry).is_some_and(|rule| rule.scoped());
        let c = f.segmented(
            &mut app.ui,
            g,
            "On",
            &["Any item", "Some items"],
            i32::from(scoped),
            Some("Any item with the enchantment (books storing it too), or only the items and kinds you pick."),
        );
        if c == 1 && !scoped {
            let popup = AddPopup::new(app.platform(), Some(entry));
            app.ui.open(Box::new(popup));
        } else if c == 0 && scoped {
            app.clear_scope(entry);
        } else if scoped {
            let at = f.space(0);
            if at >= 0 {
                let left = f.left() + 12;
                let right = f.right() - 10;
                let end = Self::scope(app, g, entry, left, at + 2, right);
                f.gap(end - at);
            }
        }
        f.end(&mut app.ui);
        f.height() + 6
    }

    fn scope(
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        entry: Entry,
        x0: i32,
        mut y: i32,
        x1: i32,
    ) -> i32 {
        let t = theme();
        let Some(rule) = app.rule_of(entry).cloned() else {
            return y;
        };
        let h = 20;
        let mut cx = x0;
        let mut members: Vec<(String, String, bool)> = Vec::new();
        for id in &rule.items {
            members.push((id.clone(), app.platform().item_name(id), false));
        }
        for tag in &rule.tags {
            members.push((
                tag.clone(),
                format!("{} (every one)", super::app::tag_name(tag)),
                true,
            ));
        }
        let total = members.len();
        for (id, name, tag) in members {
            let label = ellipsize(g, &name, (x1 - x0 - 44).max(40));
            let cw = 20 + g.text_width(&label) + 20;
            if cx + cw > x1 && cx > x0 {
                cx = x0;
                y += h + 4;
            }
            paint::outline(g, cx, y, cx + cw, y + h, t.card_edge);
            g.fill(cx + 1, y + 1, cx + cw - 1, y + h - 1, t.card);
            if tag {
                let items = app.platform().tag_items(&id);
                if !items.is_empty() {
                    let at = (g.millis() / 1200).rem_euclid(items.len() as i64) as usize;
                    g.item(&items[at], false, cx + 2, y + 2);
                }
            } else {
                g.item(&id, false, cx + 2, y + 2);
            }
            g.text(&label, cx + 20, y + 6, t.ink_1);
            let bx = cx + cw - 16;
            let hot = app.ui.hover(bx - 1, y + 3, bx + 13, y + h - 3);
            paint::cross(g, bx + 3, y + 7, if hot { t.danger } else { t.ink_2 });
            if hot {
                let tip = if total == 1 {
                    format!("Take {name} off: then any item with the enchantment takes the style")
                } else {
                    format!("Take {name} off")
                };
                app.ui.tooltip(&tip);
            }
            if app.ui.click(bx - 1, y + 3, bx + 13, y + h - 3) {
                app.remove_from_scope(entry, &id, tag);
                return y + h + 6;
            }
            cx += cw + 4;
        }
        let add = "+ Add items";
        let aw = g.text_width(add) + 16;
        if cx + aw > x1 && cx > x0 {
            cx = x0;
            y += h + 4;
        }
        if app
            .ui
            .button(g, "which/add", cx, y + 1, aw, h - 2, add, false)
        {
            let popup = AddPopup::new(app.platform(), Some(entry));
            app.ui.open(Box::new(popup));
        }
        y + h + 6
    }
}

#[derive(Clone)]
struct Chip {
    id: String,
    name: String,
    style: Style,
    own: bool,
}

enum Cell {
    Chip(Box<Chip>),
    All,
    Fewer,
    New,
}

impl EffectsPage {
    fn styles(
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        entry: Entry,
        x0: i32,
        mut y: i32,
        x1: i32,
        view: i32,
    ) -> i32 {
        let t = theme();
        let start = y;
        paint::heading(g, "Style", x0, y + 2, t.ink_3);
        y += 14;
        let mut chips: Vec<Chip> = Vec::new();
        for id in app.preset_ids_for(entry) {
            let name = app.preset_name(&id);
            if let Some(style) = app.preset(&id) {
                chips.push(Chip {
                    id,
                    name,
                    style: style.clone(),
                    own: false,
                });
            }
        }
        for id in app.own_styles() {
            let name = app.style_name(&id);
            if let Some(style) = app.style(&id) {
                chips.push(Chip {
                    id,
                    name,
                    style: style.clone(),
                    own: true,
                });
            }
        }
        let area_w = x1 - x0;
        let cols = (2.max((area_w + 3) / 81)).min(5);
        let cw = (area_w - (cols - 1) * 3) / cols;
        let own = app.own_style_of(entry);
        let preset = app.preset_of(entry);
        let item = app.preview.item.clone();
        let enchanted = app.preview.enchanted;
        let all_shown = app.ui.bools("fx/styles/all")[0];
        let max_cells = (2.max(view * 40 / 100 / 25)) * cols;
        let fold = chips.len() as i32 + 1 > max_cells;
        let mut cells: Vec<Cell> = Vec::new();
        if fold && !all_shown {
            let keep = (max_cells - 2).max(1) as usize;
            let in_use = chips.iter().position(|chip| {
                if chip.own {
                    Some(&chip.id) == own.as_ref()
                } else {
                    Some(&chip.id) == preset.as_ref()
                }
            });
            for chip in chips.iter().take(keep) {
                cells.push(Cell::Chip(Box::new(chip.clone())));
            }
            if let Some(in_use) = in_use
                && in_use >= keep
                && keep > 0
            {
                cells[keep - 1] = Cell::Chip(Box::new(chips[in_use].clone()));
            }
            cells.push(Cell::All);
            cells.push(Cell::New);
        } else {
            for chip in &chips {
                cells.push(Cell::Chip(Box::new(chip.clone())));
            }
            cells.push(Cell::New);
            if fold {
                cells.push(Cell::Fewer);
            }
        }
        let n = cells.len() as i32;
        for (index, cell) in cells.into_iter().enumerate() {
            let index = index as i32;
            let cx = x0 + (index % cols) * (cw + 3);
            let cy = y + (index / cols) * 25;
            let hot = app.ui.hover(cx, cy, cx + cw, cy + 22);
            match cell {
                Cell::All | Cell::Fewer => {
                    let more = matches!(cell, Cell::All);
                    paint::bevel(
                        g,
                        cx,
                        cy,
                        cx + cw,
                        cy + 22,
                        t.light.with_face(if hot { t.j50 } else { t.chip }),
                        2,
                        false,
                    );
                    let label =
                        ellipsize(g, if more { "All styles" } else { "Fewer styles" }, cw - 16);
                    paint::ink(g, &label, cx + 6, cy + 6, t.ink_accent);
                    if more {
                        paint::arrow_down(g, cx + cw - 8, cy + 9, t.ink_accent);
                    } else {
                        paint::arrow_up(g, cx + cw - 8, cy + 9, t.ink_accent);
                    }
                    if hot {
                        app.ui.tooltip(if more {
                            "Show every style, yours too, and + New style"
                        } else {
                            "Show fewer, so the settings below stay in view"
                        });
                    }
                    if app.ui.click(cx, cy, cx + cw, cy + 22) {
                        app.ui.bools("fx/styles/all")[0] = more;
                    }
                }
                Cell::New => {
                    paint::bevel(
                        g,
                        cx,
                        cy,
                        cx + cw,
                        cy + 22,
                        t.light.with_face(if hot { t.j50 } else { t.chip }),
                        2,
                        false,
                    );
                    let label = ellipsize(g, "+ New style", cw - 8);
                    paint::ink(g, &label, cx + 6, cy + 6, t.ink_accent);
                    if hot {
                        app.ui.tooltip(
                            "Save what is set below as a style of your own, to use for any row.",
                        );
                    }
                    if app.ui.click(cx, cy, cx + cw, cy + 22) {
                        let popup = TextPopup::full(
                            "New style",
                            Some(
                                "It keeps what is set below. You can pick it for any row, like the ready styles.",
                            ),
                            "",
                            "Name it: Neon, Royal gold...",
                            "Save style",
                            move |app: &mut JacarandaApp, name: &str| {
                                app.save_as_style(entry, name);
                            },
                        );
                        app.ui.open(Box::new(popup));
                    }
                }
                Cell::Chip(chip) => {
                    let on = if chip.own {
                        Some(&chip.id) == own.as_ref()
                    } else {
                        Some(&chip.id) == preset.as_ref()
                    };
                    if on {
                        paint::bevel(
                            g,
                            cx,
                            cy,
                            cx + cw,
                            cy + 22,
                            t.pressed.with_face(t.j100),
                            2,
                            true,
                        );
                        paint::outline(g, cx, cy, cx + cw, cy + 22, Argb((-9_485_385i32) as u32));
                    } else {
                        paint::bevel(
                            g,
                            cx,
                            cy,
                            cx + cw,
                            cy + 22,
                            t.light.with_face(if hot { t.j50 } else { t.face }),
                            2,
                            false,
                        );
                    }
                    let top = if on { cy + 2 } else { cy };
                    let style = app.shown_as(entry, &chip.id, &chip.style);
                    sample(g, style.as_ref(), &item, enchanted, cx + 2, top + 1);
                    let tx = cx + 22;
                    let ink = if on { t.ink_accent } else { t.ink_1 };
                    let name = ellipsize(g, &chip.name, cw - 24);
                    if chip.own {
                        g.text(&name, tx, top + 2, ink);
                        g.text("yours", tx, top + 11, t.ink_3);
                    } else {
                        g.text(&name, tx, top + 6, ink);
                    }
                    if hot {
                        let tip = if on {
                            if chip.own {
                                "Your style, in use here".to_string()
                            } else {
                                "In use here".to_string()
                            }
                        } else if chip.own {
                            format!("Use your style {}", chip.name)
                        } else {
                            format!("Use the {} style", chip.name)
                        };
                        app.ui.tooltip(&tip);
                    }
                    if app.ui.click(cx, cy, cx + cw, cy + 22) {
                        if chip.own {
                            app.use_own_style(entry, &chip.id);
                        } else {
                            app.use_preset(entry, &chip.id);
                        }
                    }
                }
            }
        }
        y += (n + cols - 1) / cols * 25 + 2;
        if let Some(own) = own {
            let uses = app.style_uses(&own);
            let text = if uses > 1 {
                format!(
                    "Your style, used by {uses} rows. Changes below update it everywhere it is used."
                )
            } else {
                "Your style. Changes below update it everywhere it is used.".to_string()
            };
            y = Self::note(app, g, &text, x0, y, area_w);
            if app
                .ui
                .button(g, "fx/style/rename", x0, y, 62, 18, "Rename", false)
            {
                let name = app.style_name(&own);
                let popup = TextPopup::full("Rename the style", None, &name, "", "Rename", {
                    let own = own.clone();
                    move |app: &mut JacarandaApp, name: &str| app.rename_style(&own, name)
                });
                app.ui.open(Box::new(popup));
            }
            if app
                .ui
                .button(g, "fx/style/delete", x0 + 68, y, 62, 18, "Delete", false)
            {
                let message = format!(
                    "Rows using {} keep its effects as their own.",
                    app.style_name(&own)
                );
                let popup =
                    ConfirmPopup::new("Delete the style", &message, &["Cancel", "Delete"], {
                        let own = own.clone();
                        move |app: &mut JacarandaApp, k: i32| {
                            if k == 1 {
                                app.delete_style(&own);
                            }
                        }
                    });
                app.ui.open(Box::new(popup));
            }
            y += 22;
        } else if preset.is_none() {
            y = Self::note(app, g, "You changed this style below.", x0, y, area_w);
            let label = "Save as a new style";
            let w = g.text_width(label) + 20;
            if app
                .ui
                .button(g, "fx/style/save", x0, y, w, 18, label, false)
            {
                let popup = TextPopup::full(
                    "New style",
                    Some(
                        "It keeps what is set below. You can pick it for any row, like the ready styles.",
                    ),
                    "",
                    "Name it: Neon, Royal gold...",
                    "Save style",
                    move |app: &mut JacarandaApp, name: &str| {
                        app.save_as_style(entry, name);
                    },
                );
                app.ui.open(Box::new(popup));
            }
            y += 22;
        }
        y - start
    }
}

/// A chip's miniature: the item with its halo, its outline and its glow.
pub(crate) fn sample(
    g: &mut dyn Gfx,
    s: Option<&Style>,
    item: &str,
    enchanted: bool,
    x: i32,
    y: i32,
) {
    g.fill(x, y, x + 18, y + 18, Argb((-14_016_707i32) as u32));
    if let Some(style) = s
        && style.glow.enabled
        && style.glow.intensity > 0.0
    {
        let alpha = (110.0 + 90.0 * style.glow.intensity.min(1.0)) as i32;
        g.shape(
            &HaloKey::soft(Falloff::Smooth),
            x - 1,
            y - 1,
            20,
            style.glow.colors.first().with_alpha(alpha.min(255)),
        );
    }
    g.item(item, enchanted, x + 1, y);
    if let Some(style) = s
        && style.outline.enabled
    {
        if style.outline.colors.is_solid() {
            g.fill(x, y + 16, x + 18, y + 18, style.outline.colors.first());
        } else {
            paint::gradient_bar(g, x, y + 16, x + 18, y + 18, &style.outline.colors);
        }
    }
}

fn condition_label(condition: Condition) -> &'static str {
    match condition {
        Condition::Always => "Always",
        Condition::Enchanted => "Enchanted",
        Condition::NotEnchanted => "Not enchanted",
        Condition::Glint => "Has the glint",
        Condition::UncommonUp => "Uncommon or rarer",
        Condition::RareUp => "Rare or rarer",
        Condition::Epic => "Epic",
    }
}

/// Reads one field of the row's look, falling back when the look is gone.
fn get<T>(app: &JacarandaApp, entry: Entry, read: impl FnOnce(&Style) -> T, fallback: T) -> T {
    app.style_value(entry, read).unwrap_or(fallback)
}

impl EffectsPage {
    fn tune(
        &mut self,
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        key: &str,
    ) {
        match entry.kind() {
            Kind::Enchanted => {
                let only = app.config.only_real_enchantments;
                let c = f.segmented(
                    &mut app.ui,
                    g,
                    "Which items",
                    &["Any shine", "Enchanted only"],
                    i32::from(only),
                    Some("Any shine: everything that shines like an enchanted item. Enchanted only: only enchanted gear and books."),
                );
                if (c == 1) != only {
                    app.config.only_real_enchantments = c == 1;
                    app.changed();
                }
            }
            Kind::Rare => {
                let labels: Vec<String> = ["Uncommon and up", "Rare and up", "Epic only"]
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect();
                let rarity = app.config.auto.min_rarity;
                f.dropdown(
                    &mut app.ui,
                    g,
                    "Which items",
                    &labels,
                    rarity - 1,
                    |app: &mut JacarandaApp, r: i32| {
                        app.config.auto.min_rarity = r + 1;
                        app.changed();
                        app.select(Entry::RareItems);
                    },
                    Some("How rare an item must be."),
                );
                let families = app.config.auto.families;
                let fam = f.toggle(
                    &mut app.ui,
                    g,
                    "Every gold, diamond... item too",
                    families,
                    Some("Every item of a family gets this style in its family's colors, even common ones."),
                );
                if fam != families {
                    app.config.auto.families = fam;
                    app.changed();
                }
            }
            Kind::Rule => {
                let Some(rule) = app.rule_of(entry).cloned() else {
                    return;
                };
                let other = rule.when != Condition::Always && rule.when != Condition::Enchanted;
                let labels: Vec<&str> = if other {
                    vec!["Always", "When enchanted", condition_label(rule.when)]
                } else {
                    vec!["Always", "When enchanted"]
                };
                let sel = match rule.when {
                    Condition::Always => 0,
                    Condition::Enchanted => 1,
                    _ => 2,
                };
                let picked = f.segmented(
                    &mut app.ui,
                    g,
                    "When",
                    &labels,
                    sel,
                    Some("Always, or only while it is enchanted."),
                );
                if picked != sel {
                    let when = match picked {
                        0 => Condition::Always,
                        1 => Condition::Enchanted,
                        _ => rule.when,
                    };
                    app.set_when(entry, when);
                }
                if rule.kind == TargetKind::Item
                    && f.button(
                        &mut app.ui,
                        g,
                        "By enchantment",
                        "+ Style by enchantment",
                        false,
                        Some("A style of its own for this item with an enchantment you pick, at the levels you pick: Sharpness V on this sword. It comes before this row."),
                    )
                {
                    let enchantments_list: Vec<PopupEntry> = app
                        .platform()
                        .enchantment_ids()
                        .into_iter()
                        .map(|id| {
                            let name = app.platform().enchantment_name(&id);
                            PopupEntry::new(id.clone(), name, Icon::Enchantment).with_detail(id)
                        })
                        .collect();
                    let title = format!(
                        "Style {} by enchantment",
                        app.platform().item_name(&rule.target)
                    );
                    let item = rule.target.clone();
                    let popup = PickerPopup::with_hint(
                        &title,
                        "Find an enchantment: sharpness, fire...",
                        enchantments_list,
                        move |app: &mut JacarandaApp, entry: &PopupEntry| {
                            app.add_enchantment_for(&entry.id, &item);
                        },
                    );
                    app.ui.open(Box::new(popup));
                }
            }
            Kind::Armor => {}
        }
        if app.item_colors_choice(entry) {
            let items = app.item_colors(entry);
            let c = f.segmented(
                &mut app.ui,
                g,
                "Colors",
                &["Set below", "Item's own"],
                i32::from(items),
                Some("Set below: the colors of each effect. Item's own: every effect in each item's own colors, as rare items get them."),
            );
            if (c == 1) != items {
                app.set_item_colors(entry, c == 1);
            }
        } else if entry.kind() == Kind::Rare {
            let palette = app.config.auto.texture_palette;
            let pal = f.toggle(
                &mut app.ui,
                g,
                "Colors from item pictures",
                palette,
                Some("Rare items show their own colors. On: when nothing else gives an item a color, it comes from its picture."),
            );
            if pal != palette {
                app.config.auto.texture_palette = pal;
                app.changed();
            }
        }
        if app.edit_look(entry).is_some() {
            let item_colors = app.item_colors(entry);
            f.gap(4);
            for part in Part::VALUES {
                if part != Part::Trail || !app.armor {
                    self.line(app, f, g, entry, part, key, item_colors);
                }
            }
        }
    }

    fn line(
        &mut self,
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        part: Part,
        key: &str,
        item_colors: bool,
    ) {
        let t = theme();
        let ry = f.space(30);
        if ry < 0 {
            return;
        }
        let lx = f.left() + 10;
        let rx = f.right() - 10;
        g.fill(lx, ry, rx, ry + 1, t.sep);
        let label_x = if part != Part::Item { lx + 30 + 8 } else { lx };
        let mut expanded = self.open == Some(part);
        if part != Part::Item {
            let on = Self::enabled(app, entry, part);
            let now = app
                .ui
                .toggle(g, &format!("fx/{key}/{part:?}"), lx, ry + 7, on);
            if now != on {
                Self::set_enabled(app, entry, part, now);
                let empty = app
                    .style_value(entry, |s| s.particles.emitters.is_empty())
                    .unwrap_or(true);
                if part == Part::Particles && now && empty {
                    app.edit_style(entry, |s| {
                        s.particles.emitters.push(Emitter {
                            particle: SPARKLES[0].0.into(),
                            ..Emitter::default()
                        });
                    });
                }
                app.preview.generation += 1;
                app.changed();
            }
        }
        let on = part == Part::Item || Self::enabled(app, entry, part);
        let label_w = (((rx - label_x) * 36 / 100).clamp(70, 112)).min(112);
        let more = if expanded { "Less" } else { "More" };
        let more_w = g.text_width(more) + 14;
        let more_x = rx - more_w;
        let label_hot = app
            .ui
            .hover(label_x - 2, ry + 2, label_x + label_w, ry + 30 - 2);
        let label = ellipsize(g, part.label(), label_w);
        paint::ink(
            g,
            &label,
            label_x,
            ry + 6,
            if label_hot {
                t.ink_accent
            } else if on {
                t.ink_1
            } else {
                t.ink_2
            },
        );
        let hint = ellipsize(g, part.hint(), label_w);
        g.text(&hint, label_x, ry + 17, t.ink_3);
        let cx0 = label_x + label_w + 6;
        let cx1 = more_x - 10;
        if on && cx1 - cx0 >= 50 {
            Self::controls(app, g, entry, part, key, item_colors, cx0, cx1, ry + 7);
        }
        let more_hot = app.ui.hover(more_x, ry + 5, rx, ry + 30 - 5);
        let ink = if !more_hot && !expanded {
            t.ink_2
        } else {
            t.ink_accent
        };
        g.text(more, more_x, ry + 11, ink);
        if expanded {
            paint::arrow_up(g, rx - 4, ry + 14, ink);
        } else {
            paint::arrow_down(g, rx - 4, ry + 14, ink);
        }
        if label_hot {
            app.ui.tooltip(if expanded {
                "Hide its settings"
            } else {
                part.tip()
            });
        } else if more_hot {
            app.ui.tooltip(if expanded {
                "Hide its settings"
            } else {
                "All of its settings"
            });
        }
        if app.ui.click(more_x, ry + 3, rx, ry + 30 - 3)
            || app
                .ui
                .click(label_x - 2, ry + 2, label_x + label_w, ry + 30 - 2)
        {
            self.open = if expanded { None } else { Some(part) };
            expanded = !expanded;
        }
        if expanded {
            f.gap(2);
            match part {
                Part::Outline => Self::outline(app, f, g, entry, item_colors),
                Part::Glow => Self::glow(app, f, g, entry, item_colors),
                Part::Particles => Self::particles(app, f, g, entry, key, item_colors),
                Part::Glyphs => Self::glyphs(app, f, g, entry),
                Part::Halo => Self::halo(app, f, g, entry, item_colors),
                Part::Light => Self::light(app, f, g, entry, item_colors),
                Part::Trail => Self::trail(app, f, g, entry, item_colors),
                Part::Item => Self::item(app, f, g, entry),
            }
            f.end_more();
            f.gap(6);
        }
    }
}

/// Marks the settings dirty when a widget moved, and answers the new value.
pub fn edit(app: &mut JacarandaApp, before: f32, after: f32) -> f32 {
    if (before - after).abs() > f32::EPSILON {
        app.changed();
    }
    after
}

pub fn edit_int(app: &mut JacarandaApp, before: i32, after: i32) -> i32 {
    if before != after {
        app.changed();
    }
    after
}

impl EffectsPage {
    fn controls(
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        entry: Entry,
        part: Part,
        key: &str,
        item_colors: bool,
        x0: i32,
        x1: i32,
        y: i32,
    ) {
        let t = theme();
        let id = format!("fx/{key}/{part:?}/");
        match part {
            Part::Outline => {
                let mode = get(app, entry, |s| s.outline.mode, OutlineMode::Solid);
                let gradient = mode == OutlineMode::Gradient;
                let cw = Self::colors(
                    app,
                    g,
                    entry,
                    &format!("{id}c"),
                    x0,
                    y,
                    item_colors,
                    Colors::Outline,
                    gradient,
                );
                let before = get(app, entry, |s| s.outline.width, 0.35);
                let v = app.ui.slider(
                    g,
                    &format!("{id}w"),
                    x0 + cw + 8,
                    x1,
                    y,
                    before,
                    0.1,
                    1.5,
                    0.35,
                    0.05,
                );
                if app.ui.hover(x0 + cw + 6, y, x1 + 2, y + 16) {
                    let tip = format!("Thickness {before:.2} item pixels");
                    app.ui.tooltip(&tip);
                }
                let v = edit(app, before, v);
                app.edit_style(entry, |s| s.outline.width = v);
            }
            Part::Glow => {
                let cw = Self::colors(
                    app,
                    g,
                    entry,
                    &format!("{id}c"),
                    x0,
                    y,
                    item_colors,
                    Colors::Glow,
                    true,
                );
                let before = get(app, entry, |s| s.glow.intensity, 0.6);
                let v = app.ui.slider(
                    g,
                    &format!("{id}s"),
                    x0 + cw + 8,
                    x1,
                    y,
                    before,
                    0.0,
                    3.0,
                    0.6,
                    0.05,
                );
                if app.ui.hover(x0 + cw + 6, y, x1 + 2, y + 16) {
                    let tip = format!("Strength {before:.2}");
                    app.ui.tooltip(&tip);
                }
                let v = edit(app, before, v);
                app.edit_style(entry, |s| s.glow.intensity = v);
            }
            Part::Particles => {
                Self::sparkle_kind(
                    app,
                    g,
                    entry,
                    &format!("{id}k"),
                    x0,
                    y - 1,
                    (x1 - x0).min(130),
                );
            }
            Part::Glyphs => {
                let selected = get(app, entry, |s| s.glyphs.alphabet, GlyphAlphabet::Enchanting);
                let index = GlyphAlphabet::VALUES
                    .iter()
                    .position(|a| *a == selected)
                    .unwrap_or(0) as i32;
                let labels: Vec<String> =
                    GLYPH_ALPHABETS.iter().map(|s| (*s).to_string()).collect();
                app.ui.dropdown(
                    g,
                    &format!("{id}a"),
                    x0,
                    y - 1,
                    (x1 - x0).min(130),
                    18,
                    &labels,
                    index,
                    move |app: &mut JacarandaApp, i: i32| {
                        let alphabet = GlyphAlphabet::VALUES[i as usize];
                        app.edit_style(entry, |s| s.glyphs.alphabet = alphabet);
                        app.preview.generation += 1;
                        app.changed();
                    },
                );
            }
            Part::Trail => {
                let labels: Vec<String> = trail_preset_labels()
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect();
                let index = app
                    .style_value(entry, |s| trail_preset_index(&s.trail))
                    .unwrap_or(TrailPreset::VALUES.len() as i32);
                app.ui.dropdown(
                    g,
                    &format!("{id}p"),
                    x0,
                    y - 1,
                    (x1 - x0).min(130),
                    18,
                    &labels,
                    index,
                    move |app: &mut JacarandaApp, i: i32| {
                        if i < TrailPreset::VALUES.len() as i32 {
                            let preset = TrailPreset::VALUES[i as usize];
                            app.edit_style(entry, |s| preset.apply(&mut s.trail));
                            app.changed();
                        }
                    },
                );
            }
            Part::Item => {
                let shade = get(app, entry, |s| s.shade_item, true);
                let bright = get(app, entry, |s| s.fullbright_item, false);
                let mode = get(app, entry, |s| s.glint.mode, GlintMode::Tinted);
                let lit = match (shade, bright) {
                    (false, true) => "Flat and bright",
                    (false, false) => "Flat",
                    (true, true) => "Bright",
                    (true, false) => "As it is",
                };
                let glint = match mode {
                    GlintMode::Tinted => "tinted glint",
                    GlintMode::Off => "no glint",
                    GlintMode::FullImage => "full glint",
                };
                let text = ellipsize(g, &format!("{lit}, {glint}"), x1 - x0);
                g.text(&text, x0, y + 4, t.ink_3);
            }
            Part::Halo | Part::Light => {}
        }
    }

    fn colors(
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        entry: Entry,
        id: &str,
        x: i32,
        y: i32,
        item_colors: bool,
        target: Colors,
        gradient: bool,
    ) -> i32 {
        let t = theme();
        if item_colors {
            let text = "Item's colors";
            g.text(text, x, y + 4, t.ink_3);
            return g.text_width(text);
        }
        let Some(colors) = get(app, entry, |s| target.get(s), None) else {
            let text = "Shine";
            g.text(text, x, y + 4, t.ink_3);
            return g.text_width(text);
        };
        let w = 34;
        if !gradient {
            app.ui.swatch(
                g,
                id,
                x,
                y,
                w,
                16,
                colors.first(),
                move |app: &mut JacarandaApp, color: Argb| {
                    app.edit_style(entry, |s| target.set_solid(s, color));
                    app.changed();
                },
            );
        } else {
            app.ui.gradient(
                g,
                id,
                x,
                y,
                w,
                16,
                &colors,
                move |app: &mut JacarandaApp, gradient: &Gradient| {
                    app.edit_style(entry, |s| target.set_gradient(s, gradient));
                    app.changed();
                },
            );
        }
        w
    }

    fn sparkle_kind(
        app: &mut JacarandaApp,
        g: &mut dyn Gfx,
        entry: Entry,
        id: &str,
        x: i32,
        y: i32,
        w: i32,
    ) {
        let emitters = app
            .style_value(entry, |s| s.particles.emitters.clone())
            .unwrap_or_default();
        let current = emitters
            .first()
            .map_or(SPARKLES[0].0, |emitter| emitter.particle.as_str());
        let mut labels: Vec<String> = SPARKLES
            .iter()
            .map(|(_, name)| (*name).to_string())
            .collect();
        let mut selected = SPARKLES
            .iter()
            .position(|(particle, _)| *particle == current)
            .map_or(-1, |at| at as i32);
        let several = emitters.len() > 1;
        if selected < 0 || several {
            labels.push(if several {
                format!("{} kinds", emitters.len())
            } else {
                Self::particle_name(current)
            });
            selected = labels.len() as i32 - 1;
        }
        labels.push("Game particles...".into());
        let game = labels.len() as i32 - 1;
        let sparkle_count = SPARKLES.len() as i32;
        app.ui
            .dropdown(g, id, x, y, w, 18, &labels, selected, move |app, i| {
                if i == game {
                    EffectsPage::pick_particle(app, entry, "sparkle", ParticleTarget::First);
                } else if i < sparkle_count {
                    let particle = SPARKLES[i as usize].0;
                    app.seed_particle(entry, particle);
                }
            });
        if several && app.ui.hover(x, y, x + w, y + 18) {
            app.ui
                .tooltip("Picking one replaces the first kind; More shows them all.");
        }
    }

    fn enabled(app: &JacarandaApp, entry: Entry, part: Part) -> bool {
        let read = |s: &Style| match part {
            Part::Outline => s.outline.enabled,
            Part::Glow => s.glow.enabled,
            Part::Particles => s.particles.enabled,
            Part::Glyphs => s.glyphs.enabled,
            Part::Halo => s.halo.enabled,
            Part::Light => s.light.enabled,
            Part::Trail => s.trail.enabled,
            Part::Item => true,
        };
        app.style_value(entry, read).unwrap_or(false)
    }

    fn set_enabled(app: &mut JacarandaApp, entry: Entry, part: Part, on: bool) {
        app.edit_style(entry, |s| match part {
            Part::Outline => s.outline.enabled = on,
            Part::Glow => s.glow.enabled = on,
            Part::Particles => s.particles.enabled = on,
            Part::Glyphs => s.glyphs.enabled = on,
            Part::Halo => s.halo.enabled = on,
            Part::Light => s.light.enabled = on,
            Part::Trail => s.trail.enabled = on,
            Part::Item => {}
        });
    }

    pub fn particle_name(id: &str) -> String {
        if id.contains(',') {
            let mut names: Vec<String> = Vec::new();
            for kind in id.split(',') {
                let kind = kind.trim();
                if !kind.is_empty() {
                    let name = kind_name(kind);
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
            let joined = names.join(", ");
            let phrase = match joined.rfind(", ") {
                Some(at) => format!("{} and {}", &joined[..at], &joined[at + 2..]),
                None => joined,
            };
            if phrase.is_empty() {
                return "None".into();
            }
            let mut chars = phrase.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase()),
                None => "None".into(),
            }
        } else {
            kind_name(id)
        }
    }
}

fn kind_name(id: &str) -> String {
    for (particle, name) in TRAIL_PARTICLES {
        if !particle.is_empty() && particle == id {
            return name.to_string();
        }
    }
    if let Some(rest) = id.strip_prefix("jacaranda:")
        && let Some(first) = rest.chars().next()
    {
        return format!("{}{}", first.to_uppercase(), &rest[first.len_utf8()..]);
    }
    if let Some(rest) = id.strip_prefix("custom:") {
        return rest.to_string();
    }
    let path = match id.split_once(':') {
        Some((_, path)) => path,
        None => id,
    };
    let nice = path.replace('_', " ");
    match nice.chars().next() {
        Some(first) => format!("{}{}", first.to_uppercase(), &nice[first.len_utf8()..]),
        None => String::new(),
    }
}

pub fn trail_preset_labels() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = TRAIL_PRESETS.to_vec();
    out.push("Custom");
    out
}

pub fn trail_preset_index(trail: &super::super::style::Trail) -> i32 {
    match TrailPreset::of(trail) {
        Some(preset) => TrailPreset::VALUES
            .iter()
            .position(|p| *p == preset)
            .unwrap_or(0) as i32,
        None => TrailPreset::VALUES.len() as i32,
    }
}

impl EffectsPage {
    fn pick_particle(app: &mut JacarandaApp, entry: Entry, key: &str, target: ParticleTarget) {
        let mut entries = Vec::new();
        for particle in [
            "blossom",
            "petal",
            "sparkle",
            "twinkle",
            "glyph",
            "rune",
            "star",
            "heart",
            "ember",
            "snowflake",
            "spark",
            "dot",
            "ring",
            "flare",
            "pixel",
        ] {
            let id = format!("jacaranda:{particle}");
            entries.push(
                PopupEntry::new(id.clone(), Self::particle_name(&id), Icon::Particle)
                    .with_detail("Jacaranda"),
            );
        }
        for image in app.platform().custom_images("particles") {
            let id = format!("custom:{image}");
            entries.push(
                PopupEntry::new(id.clone(), Self::particle_name(&id), Icon::Particle)
                    .with_detail("Your image"),
            );
        }
        for id in app.platform().particle_ids() {
            if app.platform().particle_usable(&id) {
                let name = Self::particle_name(&id);
                entries.push(PopupEntry::new(id.clone(), name, Icon::Particle).with_detail(id));
            }
        }
        let key = key.to_string();
        let popup = PickerPopup::new(
            "Choose a particle",
            entries,
            move |app: &mut JacarandaApp, picked: &PopupEntry| {
                Self::apply_particle(app, entry, &key, &picked.id, target);
            },
        );
        app.ui.open(Box::new(popup));
    }

    fn apply_particle(
        app: &mut JacarandaApp,
        entry: Entry,
        key: &str,
        particle: &str,
        target: ParticleTarget,
    ) {
        match target {
            ParticleTarget::First => app.seed_particle(entry, particle),
            ParticleTarget::At(index) => {
                let particle = particle.to_string();
                app.edit_style(entry, |s| {
                    if let Some(emitter) = s.particles.emitters.get_mut(index) {
                        emitter.particle = particle;
                    }
                });
                app.changed();
            }
            ParticleTarget::Trail => {
                let particle = particle.to_string();
                app.edit_style(entry, |s| s.trail.particle = particle);
                app.changed();
            }
            ParticleTarget::Fresh => {
                let particle = particle.to_string();
                app.edit_style(entry, |s| {
                    s.particles.emitters.push(Emitter {
                        particle,
                        ..Emitter::default()
                    });
                    s.particles.enabled = true;
                });
                let count = app
                    .style_value(entry, |s| s.particles.emitters.len())
                    .unwrap_or(1);
                app.ui.texts(&format!("fx/{key}/openEmitter"))[0] =
                    count.saturating_sub(1).to_string();
                app.changed();
            }
        }
    }
}

impl EffectsPage {
    fn item(app: &mut JacarandaApp, f: &mut Form, g: &mut dyn Gfx, entry: Entry) {
        let shade = get(app, entry, |s| s.shade_item, true);
        let bright = get(app, entry, |s| s.fullbright_item, false);
        let shade_now = f.toggle(
            &mut app.ui,
            g,
            "Shade the item",
            shade,
            Some("Off draws the item without the darker sides of normal item lighting, flat like a sticker."),
        );
        let bright_now = f.toggle(
            &mut app.ui,
            g,
            "Full bright",
            bright,
            Some("The item at full brightness, even in the dark."),
        );
        if shade_now != shade || bright_now != bright {
            app.edit_style(entry, |s| {
                s.shade_item = shade_now;
                s.fullbright_item = bright_now;
            });
            app.changed();
        }
        let mode = get(app, entry, |s| s.glint.mode, GlintMode::Tinted);
        let index = GlintMode::VALUES
            .iter()
            .position(|m| *m == mode)
            .unwrap_or(0) as i32;
        let picked = f.segmented(
            &mut app.ui,
            g,
            "Glint",
            &GLINT_MODES,
            index,
            Some("Tinted: the enchantment shimmer in one color. Full image: its picture as the game or a resource pack draws it."),
        );
        if picked != index {
            let chosen = GlintMode::VALUES[picked as usize];
            app.edit_style(entry, |s| s.glint.mode = chosen);
            app.preview.generation += 1;
            app.changed();
        }
        if picked
            == GlintMode::VALUES
                .iter()
                .position(|m| *m == GlintMode::Tinted)
                .unwrap_or(0) as i32
        {
            let match_outline = get(app, entry, |s| s.glint.match_outline, true);
            let from = f.segmented(
                &mut app.ui,
                g,
                "Glint color",
                &["The outline's", "Its own"],
                i32::from(!match_outline),
                Some("The outline's color, or one of the glint's own."),
            );
            if (from == 0) != match_outline {
                app.edit_style(entry, |s| s.glint.match_outline = from == 0);
                app.preview.generation += 1;
                app.changed();
            }
            if from != 0 {
                let color = get(app, entry, |s| s.glint.colors.first(), Argb::WHITE);
                f.color(
                    &mut app.ui,
                    g,
                    "Color",
                    color,
                    move |app: &mut JacarandaApp, color: Argb| {
                        app.edit_style(entry, |s| s.glint.colors = Gradient::solid(color));
                        app.preview.generation += 1;
                        app.changed();
                    },
                    Some("The glint keeps its own light and dark; this sets its color."),
                );
            }
        }
    }

    fn outline(
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        item_colors: bool,
    ) {
        let mode = get(app, entry, |s| s.outline.mode, OutlineMode::Solid);
        let index = OutlineMode::VALUES
            .iter()
            .position(|m| *m == mode)
            .unwrap_or(0) as i32;
        let picked = f.segmented(
            &mut app.ui,
            g,
            "Style",
            &OUTLINE_MODES,
            index,
            Some("Solid: one color. Gradient: colors across the item. Glint: the enchantment shimmer on the outline."),
        );
        if picked != index {
            let chosen = OutlineMode::VALUES[picked as usize];
            app.edit_style(entry, |s| s.outline.mode = chosen);
            app.changed();
        }
        if !item_colors && picked == 1 {
            let colors = get(
                app,
                entry,
                |s| s.outline.colors.clone(),
                Gradient::solid(Argb::WHITE),
            );
            f.gradient(
                &mut app.ui,
                g,
                "Colors",
                &colors,
                move |app: &mut JacarandaApp, gradient: &Gradient| {
                    app.edit_style(entry, |s| s.outline.colors = gradient.clone());
                    app.changed();
                },
                Some("Click to edit the colors."),
            );
        } else if !item_colors {
            let color = get(app, entry, |s| s.outline.colors.first(), Argb::WHITE);
            f.color(
                &mut app.ui,
                g,
                "Color",
                color,
                move |app: &mut JacarandaApp, color: Argb| {
                    app.edit_style(entry, |s| s.outline.colors = Gradient::solid(color));
                    app.changed();
                },
                None,
            );
        }
        let before = get(app, entry, |s| s.outline.width, 0.35);
        let after = f.slider(
            &mut app.ui,
            g,
            "Width",
            before,
            0.1,
            1.5,
            0.35,
            0.05,
            "%.2f px",
            Some("In item pixels."),
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.outline.width = after);
        if f.more_keyed(&mut app.ui, g, "outline") {
            if picked == 1 {
                let axis = get(app, entry, |s| s.outline.axis, GradientAxis::Vertical);
                let index = GradientAxis::VALUES
                    .iter()
                    .position(|a| *a == axis)
                    .unwrap_or(0) as i32;
                let labels: Vec<String> = GRADIENT_AXES.iter().map(|s| (*s).to_string()).collect();
                f.dropdown(
                    &mut app.ui,
                    g,
                    "Direction",
                    &labels,
                    index,
                    move |app: &mut JacarandaApp, i: i32| {
                        let axis = GradientAxis::VALUES[i as usize];
                        app.edit_style(entry, |s| s.outline.axis = axis);
                        app.changed();
                    },
                    None,
                );
            }
            let animation = get(app, entry, |s| s.outline.animation, ColorAnimation::None);
            let index = ColorAnimation::VALUES
                .iter()
                .position(|a| *a == animation)
                .unwrap_or(0) as i32;
            let labels: Vec<String> = ANIMATIONS.iter().map(|s| (*s).to_string()).collect();
            f.dropdown(
                &mut app.ui,
                g,
                "Animation",
                &labels,
                index,
                move |app: &mut JacarandaApp, i: i32| {
                    let animation = ColorAnimation::VALUES[i as usize];
                    app.edit_style(entry, |s| s.outline.animation = animation);
                    app.changed();
                },
                Some("How the colors move."),
            );
            if animation != ColorAnimation::None {
                let before = get(app, entry, |s| s.outline.speed, 1.0);
                let after = f.slider(
                    &mut app.ui,
                    g,
                    "Speed",
                    before,
                    0.0,
                    4.0,
                    1.0,
                    0.1,
                    "%.1fx",
                    None,
                );
                let after = edit(app, before, after);
                app.edit_style(entry, |s| s.outline.speed = after);
            }
            let before = get(app, entry, |s| s.outline.depth, 1.0);
            let after = f.slider(
                &mut app.ui,
                g,
                "Depth",
                before,
                0.0,
                2.0,
                1.0,
                0.1,
                "%.1fx",
                Some("How far the outline wraps past the item's front and back, compared with its width."),
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.outline.depth = after);
            let before = get(app, entry, |s| s.outline.opacity, 1.0);
            let after = f.slider(
                &mut app.ui,
                g,
                "Opacity",
                before,
                0.0,
                1.0,
                1.0,
                0.05,
                "%.2f",
                None,
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.outline.opacity = after);
            if mode != OutlineMode::Glint {
                let glint = get(app, entry, |s| s.outline.glint, false);
                let glint = f.toggle(
                    &mut app.ui,
                    g,
                    "Glint on the outline",
                    glint,
                    Some("The enchantment shimmer over the outline's color."),
                );
                if glint != get(app, entry, |s| s.outline.glint, false) {
                    app.edit_style(entry, |s| s.outline.glint = glint);
                    app.changed();
                }
            }
            let emissive = get(app, entry, |s| s.outline.emissive, true);
            let emissive = f.toggle(
                &mut app.ui,
                g,
                "Glows in the dark",
                emissive,
                Some("Full bright, or lit by the light around the item."),
            );
            if emissive != get(app, entry, |s| s.outline.emissive, true) {
                app.edit_style(entry, |s| s.outline.emissive = emissive);
                app.changed();
            }
        }
    }

    fn glow(
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        item_colors: bool,
    ) {
        if !item_colors {
            let colors = get(
                app,
                entry,
                |s| s.glow.colors.clone(),
                Gradient::solid(Argb::WHITE),
            );
            f.gradient(
                &mut app.ui,
                g,
                "Colors",
                &colors,
                move |app: &mut JacarandaApp, gradient: &Gradient| {
                    app.edit_style(entry, |s| s.glow.colors = gradient.clone());
                    app.changed();
                },
                Some("Inner color to outer color."),
            );
        }
        let before = get(app, entry, |s| s.glow.intensity, 0.6);
        let after = f.slider(
            &mut app.ui,
            g,
            "Strength",
            before,
            0.0,
            3.0,
            0.6,
            0.05,
            "%.2f",
            Some("1 is a clear accent."),
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.glow.intensity = after);
        let before = get(app, entry, |s| s.glow.radius, 2.5);
        let after = f.slider(
            &mut app.ui,
            g,
            "Reach",
            before,
            0.5,
            8.0,
            2.5,
            0.25,
            "%.2f px",
            Some("How far past the outline it reaches."),
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.glow.radius = after);
        if f.more_keyed(&mut app.ui, g, "glow") {
            let falloff = get(app, entry, |s| s.glow.falloff, Falloff::Smooth);
            let index = Falloff::VALUES
                .iter()
                .position(|f| *f == falloff)
                .unwrap_or(0) as i32;
            let labels: Vec<String> = FALLOFFS.iter().map(|s| (*s).to_string()).collect();
            f.dropdown(
                &mut app.ui,
                g,
                "Falloff",
                &labels,
                index,
                move |app: &mut JacarandaApp, i: i32| {
                    let falloff = Falloff::VALUES[i as usize];
                    app.edit_style(entry, |s| s.glow.falloff = falloff);
                    app.changed();
                },
                Some("How it fades toward its edge."),
            );
            let animation = get(app, entry, |s| s.glow.animation, ColorAnimation::None);
            let index = ColorAnimation::VALUES
                .iter()
                .position(|a| *a == animation)
                .unwrap_or(0) as i32;
            let labels: Vec<String> = ANIMATIONS.iter().map(|s| (*s).to_string()).collect();
            f.dropdown(
                &mut app.ui,
                g,
                "Animation",
                &labels,
                index,
                move |app: &mut JacarandaApp, i: i32| {
                    let animation = ColorAnimation::VALUES[i as usize];
                    app.edit_style(entry, |s| s.glow.animation = animation);
                    app.changed();
                },
                None,
            );
            let before = get(app, entry, |s| s.glow.pulse, 0.0);
            let after = f.slider(
                &mut app.ui,
                g,
                "Pulse",
                before,
                0.0,
                1.0,
                0.0,
                0.05,
                "%.2f",
                Some("How much it breathes."),
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.glow.pulse = after);
            if after > 0.0 {
                let before = get(app, entry, |s| s.glow.pulse_speed, 1.0);
                let after = f.slider(
                    &mut app.ui,
                    g,
                    "Pulse speed",
                    before,
                    0.1,
                    4.0,
                    1.0,
                    0.1,
                    "%.1fx",
                    None,
                );
                let after = edit(app, before, after);
                app.edit_style(entry, |s| s.glow.pulse_speed = after);
            }
            let before = get(app, entry, |s| s.glow.quality, 3);
            let after = f.int_slider(
                &mut app.ui,
                g,
                "Smoothness",
                before,
                1,
                6,
                3,
                None,
                Some("More rings are smoother and cost more."),
            );
            let after = edit_int(app, before, after);
            app.edit_style(entry, |s| s.glow.quality = after);
        }
    }
}

impl EffectsPage {
    fn halo(
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        item_colors: bool,
    ) {
        let shape = get(app, entry, |s| s.halo.shape, HaloShape::Soft);
        let index = HaloShape::VALUES
            .iter()
            .position(|s| *s == shape)
            .unwrap_or(0) as i32;
        let labels: Vec<String> = HALO_SHAPES.iter().map(|s| (*s).to_string()).collect();
        f.dropdown(
            &mut app.ui,
            g,
            "Shape",
            &labels,
            index,
            move |app: &mut JacarandaApp, i: i32| {
                let shape = HaloShape::VALUES[i as usize];
                app.edit_style(entry, |s| s.halo.shape = shape);
                app.changed();
            },
            None,
        );
        if shape == HaloShape::Custom {
            let images = app.platform().custom_images("shapes");
            let names: Vec<String> = if images.is_empty() {
                vec!["No images yet".into()]
            } else {
                images.clone()
            };
            let at = get(app, entry, |s| s.halo.custom.clone(), String::new());
            let selected = images.iter().position(|i| *i == at).map_or(0, |i| i as i32);
            f.dropdown(
                &mut app.ui,
                g,
                "Image",
                &names,
                selected,
                move |app: &mut JacarandaApp, i: i32| {
                    if let Some(image) = images.get(i as usize).cloned() {
                        app.edit_style(entry, |s| s.halo.custom = image);
                        app.changed();
                    }
                },
                Some("PNG files in config/jacaranda/shapes."),
            );
            if f.button(
                &mut app.ui,
                g,
                "Your images",
                "Open folder",
                false,
                Some("White shapes on a clear background work best."),
            ) && let Some(dir) = app.config_dir()
            {
                let path = dir.join("shapes");
                app.platform().open_folder(&path);
            }
        }
        if !item_colors {
            let colors = get(
                app,
                entry,
                |s| s.halo.colors.clone(),
                Gradient::solid(Argb::WHITE),
            );
            f.gradient(
                &mut app.ui,
                g,
                "Colors",
                &colors,
                move |app: &mut JacarandaApp, gradient: &Gradient| {
                    app.edit_style(entry, |s| s.halo.colors = gradient.clone());
                    app.changed();
                },
                Some("Center color to edge color."),
            );
        }
        let before = get(app, entry, |s| s.halo.size, 1.6);
        let after = f.slider(
            &mut app.ui,
            g,
            "Size",
            before,
            0.25,
            6.0,
            1.6,
            0.05,
            "%.2fx",
            Some("Compared with the item."),
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.halo.size = after);
        let before = get(app, entry, |s| s.halo.intensity, 0.6);
        let after = f.slider(
            &mut app.ui,
            g,
            "Strength",
            before,
            0.0,
            3.0,
            0.6,
            0.05,
            "%.2f",
            None,
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.halo.intensity = after);
        if f.more_keyed(&mut app.ui, g, "halo") {
            let falloff = get(app, entry, |s| s.halo.falloff, Falloff::Smooth);
            let index = Falloff::VALUES
                .iter()
                .position(|f| *f == falloff)
                .unwrap_or(0) as i32;
            let labels: Vec<String> = FALLOFFS.iter().map(|s| (*s).to_string()).collect();
            f.dropdown(
                &mut app.ui,
                g,
                "Falloff",
                &labels,
                index,
                move |app: &mut JacarandaApp, i: i32| {
                    let falloff = Falloff::VALUES[i as usize];
                    app.edit_style(entry, |s| s.halo.falloff = falloff);
                    app.changed();
                },
                None,
            );
            if shape == HaloShape::Rays || shape == HaloShape::Star {
                let before = get(app, entry, |s| s.halo.rays, 8);
                let after = f.int_slider(&mut app.ui, g, "Points", before, 2, 32, 8, None, None);
                let after = edit_int(app, before, after);
                app.edit_style(entry, |s| s.halo.rays = after);
            }
            if shape == HaloShape::Ring || shape == HaloShape::Rays || shape == HaloShape::Flare {
                let before = get(app, entry, |s| s.halo.thickness, 0.25);
                let after = f.slider(
                    &mut app.ui,
                    g,
                    "Thickness",
                    before,
                    0.05,
                    1.0,
                    0.25,
                    0.05,
                    "%.2f",
                    None,
                );
                let after = edit(app, before, after);
                app.edit_style(entry, |s| s.halo.thickness = after);
            }
            let before = get(app, entry, |s| s.halo.spin, 0.05);
            let after = f.slider(
                &mut app.ui,
                g,
                "Spin",
                before,
                -2.0,
                2.0,
                0.05,
                0.01,
                "%.2f",
                Some("Turns a second."),
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.halo.spin = after);
            let before = get(app, entry, |s| s.halo.pulse, 0.15);
            let after = f.slider(
                &mut app.ui,
                g,
                "Pulse",
                before,
                0.0,
                1.0,
                0.15,
                0.05,
                "%.2f",
                None,
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.halo.pulse = after);
            let animation = get(app, entry, |s| s.halo.animation, ColorAnimation::None);
            let index = ColorAnimation::VALUES
                .iter()
                .position(|a| *a == animation)
                .unwrap_or(0) as i32;
            let labels: Vec<String> = ANIMATIONS.iter().map(|s| (*s).to_string()).collect();
            f.dropdown(
                &mut app.ui,
                g,
                "Animation",
                &labels,
                index,
                move |app: &mut JacarandaApp, i: i32| {
                    let animation = ColorAnimation::VALUES[i as usize];
                    app.edit_style(entry, |s| s.halo.animation = animation);
                    app.changed();
                },
                None,
            );
        }
    }

    fn glyphs(app: &mut JacarandaApp, f: &mut Form, g: &mut dyn Gfx, entry: Entry) {
        let motion = get(app, entry, |s| s.glyphs.motion, GlyphMotion::Rise);
        let index = GlyphMotion::VALUES
            .iter()
            .position(|m| *m == motion)
            .unwrap_or(0) as i32;
        let labels: Vec<String> = GLYPH_MOTIONS.iter().map(|s| (*s).to_string()).collect();
        f.dropdown(
            &mut app.ui,
            g,
            "Motion",
            &labels,
            index,
            move |app: &mut JacarandaApp, i: i32| {
                let motion = GlyphMotion::VALUES[i as usize];
                app.edit_style(entry, |s| s.glyphs.motion = motion);
                app.changed();
            },
            None,
        );
        let colors = get(
            app,
            entry,
            |s| s.glyphs.colors.clone(),
            Gradient::solid(Argb::WHITE),
        );
        f.gradient(
            &mut app.ui,
            g,
            "Colors",
            &colors,
            move |app: &mut JacarandaApp, gradient: &Gradient| {
                app.edit_style(entry, |s| s.glyphs.colors = gradient.clone());
                app.changed();
            },
            Some("Over each glyph's life. White by default."),
        );
        let before = get(app, entry, |s| s.glyphs.count, 6);
        let after = f.int_slider(&mut app.ui, g, "Count", before, 1, 32, 6, None, None);
        let after = edit_int(app, before, after);
        app.edit_style(entry, |s| s.glyphs.count = after);
        if f.more_keyed(&mut app.ui, g, "glyphs") {
            let space = get(app, entry, |s| s.glyphs.space, Space::Attached);
            let index = Space::VALUES.iter().position(|s| *s == space).unwrap_or(0) as i32;
            let picked = f.segmented(
                &mut app.ui,
                g,
                "Where",
                &SPACES,
                index,
                Some("With the item: they move with it. In the world: they stay where they appear, so moving leaves a trail."),
            );
            if picked != index {
                let chosen = Space::VALUES[picked as usize];
                app.edit_style(entry, |s| s.glyphs.space = chosen);
                app.changed();
            }
            let before = get(app, entry, |s| s.glyphs.size, 1.0);
            let after = f.slider(
                &mut app.ui,
                g,
                "Size",
                before,
                0.25,
                4.0,
                1.0,
                0.05,
                "%.2fx",
                None,
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.glyphs.size = after);
            let before = get(app, entry, |s| s.glyphs.radius, 0.75);
            let after = f.slider(
                &mut app.ui,
                g,
                "Distance",
                before,
                0.2,
                3.0,
                0.75,
                0.05,
                "%.2fx",
                Some("How far from the item's edge the letters stay."),
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.glyphs.radius = after);
            let before = get(app, entry, |s| s.glyphs.speed, 1.0);
            let after = f.slider(
                &mut app.ui,
                g,
                "Speed",
                before,
                0.0,
                4.0,
                1.0,
                0.1,
                "%.1fx",
                None,
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.glyphs.speed = after);
            let before = get(app, entry, |s| s.glyphs.opacity, 0.85);
            let after = f.slider(
                &mut app.ui,
                g,
                "Opacity",
                before,
                0.0,
                1.0,
                0.85,
                0.05,
                "%.2f",
                None,
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.glyphs.opacity = after);
            let additive = get(app, entry, |s| s.glyphs.additive, true);
            let additive = f.toggle(
                &mut app.ui,
                g,
                "Added light",
                additive,
                Some("On: glyphs add light. Off: painted over."),
            );
            if additive != get(app, entry, |s| s.glyphs.additive, true) {
                app.edit_style(entry, |s| s.glyphs.additive = additive);
                app.changed();
            }
        }
    }

    fn light(
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        item_colors: bool,
    ) {
        if !item_colors {
            let match_look = get(app, entry, |s| s.light.match_look, true);
            let match_look = f.toggle(
                &mut app.ui,
                g,
                "Use the outline's color",
                match_look,
                Some("The outline's (or glow's) color."),
            );
            if match_look != get(app, entry, |s| s.light.match_look, true) {
                app.edit_style(entry, |s| s.light.match_look = match_look);
                app.changed();
            }
            if !match_look {
                let color = get(app, entry, |s| s.light.color, Argb::WHITE);
                f.color(
                    &mut app.ui,
                    g,
                    "Color",
                    color,
                    move |app: &mut JacarandaApp, color: Argb| {
                        app.edit_style(entry, |s| s.light.color = color.opaque());
                        app.changed();
                    },
                    None,
                );
            }
        }
        let before = get(app, entry, |s| s.light.level, 10);
        let after = f.int_slider(
            &mut app.ui,
            g,
            "Brightness",
            before,
            1,
            15,
            10,
            None,
            Some("Like a block's light level."),
        );
        let after = edit_int(app, before, after);
        app.edit_style(entry, |s| s.light.level = after);
        let before = get(app, entry, |s| s.light.radius, 7.0);
        let after = f.slider(
            &mut app.ui,
            g,
            "Reach",
            before,
            1.0,
            16.0,
            7.0,
            0.5,
            "%.1f blocks",
            None,
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.light.radius = after);
        if f.more_keyed(&mut app.ui, g, "light") {
            let before = get(app, entry, |s| s.light.flicker, 0.0);
            let after = f.slider(
                &mut app.ui,
                g,
                "Flicker",
                before,
                0.0,
                1.0,
                0.0,
                0.05,
                "%.2f",
                None,
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.light.flicker = after);
        }
    }
}

impl EffectsPage {
    fn particles(
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        key: &str,
        item_colors: bool,
    ) {
        let mut index = 0;
        let total = app
            .style_value(entry, |s| s.particles.emitters.len())
            .unwrap_or(0);
        while index < total && Self::emitter(app, f, g, entry, index, key, item_colors) {
            index += 1;
        }
        let empty = app
            .style_value(entry, |s| s.particles.emitters.is_empty())
            .unwrap_or(true);
        if empty {
            f.note(
                &mut app.ui,
                g,
                "None yet. Add the game's own (flames, end rods, snow...) or Jacaranda's sparkles, petals and glyphs.",
                theme().ink_3,
            );
        }
        let at = f.space(26);
        if at >= 0 {
            let width = 150.min(f.right() - f.left() - 20);
            let left = f.left() + 10;
            if app.ui.button(
                g,
                &format!("fx/{key}/addp"),
                left,
                at + 3,
                width,
                19,
                "Add particles",
                false,
            ) {
                Self::pick_particle(app, entry, key, ParticleTarget::Fresh);
            }
        }
    }

    fn emitter(
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        index: usize,
        key: &str,
        item_colors: bool,
    ) -> bool {
        let t = theme();
        let open_id = format!("fx/{key}/openEmitter");
        let expanded = app.ui.texts(&open_id)[0] == index.to_string();
        let base = format!("fx/{key}/em{index}");
        let ry = f.space(26);
        if ry < 0 {
            return true;
        }
        let Some(emitter) = app
            .style_value(entry, |s| s.particles.emitters.get(index).cloned())
            .flatten()
        else {
            return false;
        };
        let x = f.left() + 10;
        g.fill(x, ry + 4, x + 18, ry + 22, Argb((-14_016_448i32) as u32));
        g.particle(&emitter.particle, x + 1, ry + 5, 16, emitter.colors.first());
        let name = format!(
            "{}  {}/s",
            Self::particle_name(&emitter.particle),
            emitter.rate.round() as i32
        );
        let name_right = f.right() - 56;
        let hot = app.ui.hover(x, ry + 2, name_right, ry + 24);
        let shown = ellipsize(g, &name, name_right - x - 26);
        paint::ink(
            g,
            &shown,
            x + 24,
            ry + 9,
            if hot { t.ink_accent } else { t.ink_1 },
        );
        if hot {
            app.ui.tooltip(if expanded {
                "Hide its settings"
            } else {
                "Show its settings"
            });
        }
        if app.ui.click(x, ry + 2, name_right, ry + 24) {
            app.ui.texts(&open_id)[0] = if expanded {
                String::new()
            } else {
                index.to_string()
            };
        }
        let remove = app.ui.icon_button(
            g,
            &format!("{base}/rm"),
            f.right() - 30,
            ry + 4,
            20,
            18,
            &mut |gg: &mut dyn Gfx, ix, iy, _w, _h, hh| {
                paint::cross(gg, ix + 6, iy + 4, if hh { t.danger } else { t.ink_2 });
            },
            "Remove",
        );
        if remove {
            app.edit_style(entry, |s| {
                if index < s.particles.emitters.len() {
                    s.particles.emitters.remove(index);
                }
            });
            app.ui.texts(&open_id)[0] = String::new();
            app.changed();
            return false;
        }
        if !expanded {
            return true;
        }
        if f.button(
            &mut app.ui,
            g,
            "Particle",
            "Change",
            false,
            Some(&emitter.particle),
        ) {
            Self::pick_particle(app, entry, key, ParticleTarget::At(index));
        }
        let before = emitter.rate;
        let after = f.slider(
            &mut app.ui,
            g,
            "Rate",
            before,
            0.0,
            60.0,
            6.0,
            0.5,
            "%.1f/s",
            Some("Particles a second."),
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| {
            if let Some(emitter) = s.particles.emitters.get_mut(index) {
                emitter.rate = after;
            }
        });
        let ours =
            emitter.particle.starts_with("jacaranda:") || emitter.particle.starts_with("custom:");
        let takes_color = app.platform().particle_takes_color(&emitter.particle);
        if !item_colors && (ours || takes_color) {
            f.gradient(
                &mut app.ui,
                g,
                "Colors",
                &emitter.colors,
                move |app: &mut JacarandaApp, gradient: &Gradient| {
                    app.edit_style(entry, |s| {
                        if let Some(emitter) = s.particles.emitters.get_mut(index) {
                            emitter.colors = gradient.clone();
                        }
                    });
                    app.changed();
                },
                Some(if ours {
                    "Over each particle's life."
                } else {
                    "Each particle takes a color from these."
                }),
            );
        }
        let before = emitter.size;
        let after = f.slider(
            &mut app.ui,
            g,
            "Size",
            before,
            0.1,
            4.0,
            1.0,
            0.05,
            "%.2fx",
            None,
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| {
            if let Some(emitter) = s.particles.emitters.get_mut(index) {
                emitter.size = after;
            }
        });
        let before = emitter.speed;
        let after = f.slider(
            &mut app.ui,
            g,
            "Speed",
            before,
            0.0,
            4.0,
            0.25,
            0.05,
            "%.2f",
            Some("Blocks a second."),
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| {
            if let Some(emitter) = s.particles.emitters.get_mut(index) {
                emitter.speed = after;
            }
        });
        let shape_index = EmitShape::VALUES
            .iter()
            .position(|e| *e == emitter.shape)
            .unwrap_or(0) as i32;
        let labels: Vec<String> = EMIT_SHAPES.iter().map(|s| (*s).to_string()).collect();
        f.dropdown(
            &mut app.ui,
            g,
            "Starts",
            &labels,
            shape_index,
            move |app: &mut JacarandaApp, i: i32| {
                let shape = EmitShape::VALUES[i as usize];
                app.edit_style(entry, |s| {
                    if let Some(emitter) = s.particles.emitters.get_mut(index) {
                        emitter.shape = shape;
                    }
                });
                app.changed();
            },
            None,
        );
        if ours {
            let before = emitter.lifetime;
            let after = f.slider(
                &mut app.ui,
                g,
                "Lifetime",
                before,
                0.1,
                6.0,
                1.2,
                0.1,
                "%.1f s",
                None,
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| {
                if let Some(emitter) = s.particles.emitters.get_mut(index) {
                    emitter.lifetime = after;
                }
            });
            let before = emitter.gravity;
            let after = f.slider(
                &mut app.ui,
                g,
                "Gravity",
                before,
                -4.0,
                4.0,
                -0.2,
                0.05,
                "%.2f",
                Some("Below zero rises."),
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| {
                if let Some(emitter) = s.particles.emitters.get_mut(index) {
                    emitter.gravity = after;
                }
            });
        }
        let moving = emitter.only_moving;
        let moving = f.toggle(&mut app.ui, g, "Only while moving", moving, None);
        if moving != emitter.only_moving {
            app.edit_style(entry, |s| {
                if let Some(emitter) = s.particles.emitters.get_mut(index) {
                    emitter.only_moving = moving;
                }
            });
            app.changed();
        }
        f.gap(6);
        true
    }

    fn trail(
        app: &mut JacarandaApp,
        f: &mut Form,
        g: &mut dyn Gfx,
        entry: Entry,
        item_colors: bool,
    ) {
        let labels: Vec<String> = trail_preset_labels()
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let index = get(app, entry, |s| trail_preset_index(&s.trail), -1);
        f.dropdown(
            &mut app.ui,
            g,
            "Preset",
            &labels,
            index,
            move |app: &mut JacarandaApp, i: i32| {
                if i < TrailPreset::VALUES.len() as i32 {
                    let preset = TrailPreset::VALUES[i as usize];
                    app.edit_style(entry, |s| preset.apply(&mut s.trail));
                    app.changed();
                }
            },
            Some("A ready-made trail: its shape, what it sheds and its colors."),
        );
        let shape = get(app, entry, |s| s.trail.shape, TrailShape::Arc);
        let shape_index = TrailShape::VALUES
            .iter()
            .position(|s| *s == shape)
            .unwrap_or(0) as i32;
        let labels: Vec<String> = TRAIL_SHAPES.iter().map(|s| (*s).to_string()).collect();
        f.dropdown(
            &mut app.ui,
            g,
            "Shape",
            &labels,
            shape_index,
            move |app: &mut JacarandaApp, i: i32| {
                let shape = TrailShape::VALUES[i as usize];
                app.edit_style(entry, |s| s.trail.shape = shape);
                app.changed();
            },
            Some("Arc: a soft band. Streak: only the tip's line. Flame, Frost, Lightning, Smoke and Pixel: bands of their own."),
        );
        let particle = get(app, entry, |s| s.trail.particle.clone(), String::new());
        let mut kinds: Vec<String> = TRAIL_PARTICLES
            .iter()
            .map(|(_, name)| (*name).to_string())
            .collect();
        let mut selected = TRAIL_PARTICLES
            .iter()
            .position(|(id, _)| *id == particle)
            .map_or(-1, |at| at as i32);
        if selected < 0 {
            kinds.push(Self::particle_name(&particle));
            selected = kinds.len() as i32 - 1;
        }
        kinds.push("More particles...".into());
        let more = kinds.len() as i32 - 1;
        let trail_kinds = TRAIL_PARTICLES.len() as i32;
        f.dropdown(
            &mut app.ui,
            g,
            "Particles",
            &kinds,
            selected,
            move |app: &mut JacarandaApp, i: i32| {
                if i == more {
                    EffectsPage::pick_particle(app, entry, "trail", ParticleTarget::Trail);
                } else if i < trail_kinds {
                    let particle = TRAIL_PARTICLES[i as usize].0.to_string();
                    app.edit_style(entry, |s| s.trail.particle = particle);
                    app.changed();
                }
            },
            Some("What the blade sheds while it swings, in the trail's colors."),
        );
        if !particle.is_empty() {
            let before = get(app, entry, |s| s.trail.particle_amount, 1.0);
            let after = f.slider(
                &mut app.ui,
                g,
                "Amount",
                before,
                0.1,
                3.0,
                1.0,
                0.1,
                "%.1fx",
                None,
            );
            let after = edit(app, before, after);
            app.edit_style(entry, |s| s.trail.particle_amount = after);
            let motion = get(app, entry, |s| s.trail.motion, TrailMotion::Auto);
            let motion_index = TrailMotion::VALUES
                .iter()
                .position(|m| *m == motion)
                .unwrap_or(0) as i32;
            let labels: Vec<String> = TRAIL_MOTIONS.iter().map(|s| (*s).to_string()).collect();
            f.dropdown(
                &mut app.ui,
                g,
                "Motion",
                &labels,
                motion_index,
                move |app: &mut JacarandaApp, i: i32| {
                    let motion = TrailMotion::VALUES[i as usize];
                    app.edit_style(entry, |s| s.trail.motion = motion);
                    app.changed();
                },
                Some("Auto: as the kind suits (embers rise, petals and snow fall, stars and letters stay)."),
            );
        }
        let before = get(app, entry, |s| s.trail.length, 0.42);
        let after = f.slider(
            &mut app.ui,
            g,
            "Length",
            before,
            0.1,
            1.0,
            0.42,
            0.02,
            "%.2f s",
            Some("How long it stays behind the blade."),
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.trail.length = after);
        let before = get(app, entry, |s| s.trail.width, 0.7);
        let after = f.slider(
            &mut app.ui,
            g,
            "Width",
            before,
            0.1,
            1.0,
            0.7,
            0.05,
            "%.2f",
            Some("How much of the blade it covers, from the tip."),
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.trail.width = after);
        let before = get(app, entry, |s| s.trail.opacity, 0.85);
        let after = f.slider(
            &mut app.ui,
            g,
            "Strength",
            before,
            0.1,
            1.0,
            0.85,
            0.05,
            "%.2f",
            None,
        );
        let after = edit(app, before, after);
        app.edit_style(entry, |s| s.trail.opacity = after);
        if !item_colors {
            let look_colors = get(app, entry, |s| s.trail.look_colors, true);
            let own = f.toggle(
                &mut app.ui,
                g,
                "Same colors as the look",
                look_colors,
                Some("Its glow's colors (or its outline's), so the trail matches the item."),
            );
            if own != look_colors {
                app.edit_style(entry, |s| s.trail.look_colors = own);
                app.changed();
            }
            if !own {
                let colors = get(
                    app,
                    entry,
                    |s| s.trail.colors.clone(),
                    Gradient::solid(Argb::WHITE),
                );
                f.gradient(
                    &mut app.ui,
                    g,
                    "Colors",
                    &colors,
                    move |app: &mut JacarandaApp, gradient: &Gradient| {
                        app.edit_style(entry, |s| s.trail.colors = gradient.clone());
                        app.changed();
                    },
                    Some("Newest to oldest."),
                );
            }
        }
        if f.more_keyed(&mut app.ui, g, "trail") {
            let tracer = get(app, entry, |s| s.trail.tracer, true);
            let tracer = f.toggle(
                &mut app.ui,
                g,
                "Bright edge",
                tracer,
                Some("A thin bright line along the path of the tip."),
            );
            if tracer != get(app, entry, |s| s.trail.tracer, true) {
                app.edit_style(entry, |s| s.trail.tracer = tracer);
                app.changed();
            }
            let weapons = get(app, entry, |s| s.trail.weapons_only, true);
            let weapons = f.toggle(
                &mut app.ui,
                g,
                "Only weapons",
                weapons,
                Some("Swords, axes, spears, tridents, maces and weapons from mods. Off: anything held."),
            );
            if weapons != get(app, entry, |s| s.trail.weapons_only, true) {
                app.edit_style(entry, |s| s.trail.weapons_only = weapons);
                app.changed();
            }
        }
    }
}
