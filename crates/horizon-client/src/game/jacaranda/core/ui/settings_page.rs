//! The options panel: where effects show, light, packs, presets and your data.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::super::config::{
    ConfigIo, JacarandaConfig, PresetLayer, PresetParts, PresetScope, TrimGlow,
};
use super::app::JacarandaApp;
use super::effects_page::{edit, edit_int};
use super::form::Form;
use super::gfx::Gfx;
use super::popups::ConfirmPopup;
use super::theme::theme;

const VIEWS: [&str; 6] = [
    "Where",
    "Light",
    "Packs",
    "Presets",
    "Performance",
    "Your data",
];

pub struct SettingsPage {
    view: usize,
    message: String,
}

impl Default for SettingsPage {
    fn default() -> Self {
        Self::new()
    }
}

impl SettingsPage {
    pub fn new() -> Self {
        Self {
            view: 0,
            message: String::new(),
        }
    }

    pub fn select(&mut self, label: &str) {
        for (i, view) in VIEWS.iter().enumerate() {
            if *view == label {
                self.view = i;
            }
        }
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
        let chosen = app.ui.strip(
            g,
            "settings/views",
            x0 + 8,
            y0,
            x1 - x0 - 16,
            &VIEWS,
            None,
            self.view as i32,
        );
        self.view = chosen.max(0) as usize;
        let strip = app.ui.strip_height();
        let top = y0 + strip + 6;
        let sid = format!("settings/scroll/{}", self.view);
        app.ui.begin_scroll(g, &sid, x0, top, x1, y1);
        let id = format!("settings/{}", self.view);
        let mut f = Form::new(&mut app.ui, g, &id, 8, x1 - x0 - 10);
        match self.view {
            1 => Self::light(app, &mut f, g),
            2 => Self::packs(app, &mut f, g),
            3 => self.presets(app, &mut f, g),
            4 => Self::performance(app, &mut f, g),
            5 => self.data(app, &mut f, g),
            _ => Self::place(app, &mut f, g),
        }
        f.end(&mut app.ui);
        let height = f.height();
        app.ui.end_scroll(g, &sid, x0, top, x1, y1, height);
    }

    fn place(app: &mut JacarandaApp, f: &mut Form, g: &mut dyn Gfx) {
        let enabled = app.config.enabled;
        let on = f.toggle(
            &mut app.ui,
            g,
            "Jacaranda",
            enabled,
            Some("Every effect on or off."),
        );
        if on != enabled {
            app.config.enabled = on;
            app.changed();
        }
        f.heading(g, "In the world");
        flip_context(
            app,
            f,
            g,
            "In your hand",
            |c| &mut c.first_person,
            Some("First person."),
        );
        if app.config.contexts.first_person {
            flip_context(
                app,
                f,
                g,
                "Particles from your hand",
                |c| &mut c.particles_first_person,
                Some("Off: particles from what you hold only in third person and on others."),
            );
        }
        flip_context(
            app,
            f,
            g,
            "Your hands in third person",
            |c| &mut c.third_person,
            None,
        );
        flip_context(
            app,
            f,
            g,
            "Other players and mobs",
            |c| &mut c.other_entities,
            None,
        );
        let trails = app.config.trails.enabled;
        let on = f.toggle(
            &mut app.ui,
            g,
            "Swing trails",
            trails,
            Some("Trails behind swung weapons, on looks that have one."),
        );
        if on != trails {
            app.config.trails.enabled = on;
            app.changed();
        }
        if app.config.trails.enabled {
            flip_trails(
                app,
                f,
                g,
                "Trails in first person",
                |t| &mut t.first_person,
                None,
            );
            flip_trails(
                app,
                f,
                g,
                "Trails behind others' swings",
                |t| &mut t.others,
                Some("Other players and mobs."),
            );
            flip_trails(
                app,
                f,
                g,
                "Hit bursts",
                |t| &mut t.impacts,
                Some("Your trail's particles burst where your swing hits, more on a critical hit."),
            );
        }
        flip_context(
            app,
            f,
            g,
            "Worn armor",
            |c| &mut c.armor,
            Some("Outline and glow on armor, elytra and other worn pieces."),
        );
        flip_context(app, f, g, "Dropped items", |c| &mut c.dropped, None);
        flip_context(app, f, g, "Item frames", |c| &mut c.item_frames, None);
        f.heading(g, "Armor trims");
        let trims = trim_summary(&app.config.trims);
        if f.button(
            &mut app.ui,
            g,
            &trims,
            "Open",
            false,
            Some("Glowing and pulsing trims are in the Armor workspace, with worn armor."),
        ) {
            app.open_trims();
        }
        f.heading(g, "In inventories");
        flip_context(app, f, g, "Effects in inventories", |c| &mut c.gui, None);
        if app.config.contexts.gui {
            flip_context(app, f, g, "Outline", |c| &mut c.gui_outline, None);
            if f.more_keyed(&mut app.ui, g, "place") {
                flip_context(
                    app,
                    f,
                    g,
                    "Glow",
                    |c| &mut c.gui_glow,
                    Some("Slots are small: off by default."),
                );
                flip_context(app, f, g, "Halo", |c| &mut c.gui_halo, None);
                flip_context(app, f, g, "Glyphs", |c| &mut c.gui_glyphs, None);
                flip_context(
                    app,
                    f,
                    g,
                    "Unshaded looks stay unshaded",
                    |c| &mut c.gui_shading,
                    None,
                );
            }
        }
    }

    fn packs(app: &mut JacarandaApp, f: &mut Form, g: &mut dyn Gfx) {
        let override_pack = app.config.contexts.override_pack_outlines;
        let pack = f.segmented(
            &mut app.ui,
            g,
            "Packs' own outlines",
            &["Override", "Keep"],
            i32::from(!override_pack),
            Some("Some resource packs draw outlines of their own (3D item packs, outline packs)."),
        );
        if (pack == 0) != override_pack {
            app.config.contexts.override_pack_outlines = pack == 0;
            app.changed();
        }
        let t = theme();
        f.note(
            &mut app.ui,
            g,
            if app.config.contexts.override_pack_outlines {
                "Override: where Jacaranda draws an outline, a pack's own outline is hidden."
            } else {
                "Keep: a pack's own outline stays, and Jacaranda draws no outline on those items."
            },
            t.ink_3,
        );
        f.heading(g, "Shader packs");
        f.note(
            &mut app.ui,
            g,
            "With a shader pack on, outlines are drawn by the pack as glowing edges, so whatever it does to the picture (anti-aliasing, motion blur, the wobble under water) moves them with the items.",
            t.ink_3,
        );
    }

    fn light(app: &mut JacarandaApp, f: &mut Form, g: &mut dyn Gfx) {
        let t = theme();
        let enabled = app.config.lights.enabled;
        let on = f.toggle(
            &mut app.ui,
            g,
            "Light from items",
            enabled,
            Some("Items whose look has Light on light up what is around them."),
        );
        if on != enabled {
            app.config.lights.enabled = on;
            app.changed();
        }
        let built_in = app.config.lights.built_in;
        let on = f.toggle(
            &mut app.ui,
            g,
            "Jacaranda's colored light",
            built_in,
            Some("Drawn by Jacaranda when no shader pack is on. With a shader pack, the pack lights the scene."),
        );
        if on != built_in {
            app.config.lights.built_in = on;
            app.changed();
        }
        let before = app.config.lights.strength;
        let after = f.slider(
            &mut app.ui,
            g,
            "Strength",
            before,
            0.0,
            2.0,
            1.0,
            0.05,
            "%.2f",
            None,
        );
        app.config.lights.strength = edit(app, before, after);
        if app.platform().shader_pack_on() {
            f.note(
                &mut app.ui,
                g,
                "A shader pack is on: your held item's light color goes to the pack through Iris.",
                t.ink_accent,
            );
        }
        f.heading(g, "Other mods");
        let lamb = app.config.lights.lamb_dynamic_lights;
        let label = Self::with_state(app, "LambDynamicLights", "lambdynlights");
        let on = f.toggle(
            &mut app.ui,
            g,
            &label,
            lamb,
            Some("Real block light levels from glowing items, held or dropped."),
        );
        if on != lamb {
            app.config.lights.lamb_dynamic_lights = on;
            app.changed();
        }
        let iris = app.config.lights.iris_hand_light;
        let label = Self::with_state(app, "Iris held light", "iris");
        let on = f.toggle(
            &mut app.ui,
            g,
            &label,
            iris,
            Some("Your held items' light color and level, for shader packs that read them."),
        );
        if on != iris {
            app.config.lights.iris_hand_light = on;
            app.changed();
        }
        let polytone = app.config.lights.polytone;
        let label = Self::with_state(app, "Polytone", "polytone");
        let on = f.toggle(
            &mut app.ui,
            g,
            &label,
            polytone,
            Some("Colored point lights through Polytone."),
        );
        if on != polytone {
            app.config.lights.polytone = on;
            app.changed();
        }
        if f.more_keyed(&mut app.ui, g, "light") {
            let before = app.config.lights.max_sources;
            let after = f.int_slider(
                &mut app.ui,
                g,
                "Lights at once",
                before,
                1,
                32,
                8,
                None,
                Some("The nearest ones are drawn."),
            );
            app.config.lights.max_sources = edit_int(app, before, after);
        }
    }

    fn with_state(app: &JacarandaApp, name: &str, mod_id: &str) -> String {
        let installed = app.platform().mod_loaded(mod_id)
            || (mod_id == "iris" && app.platform().mod_loaded("oculus"));
        if installed {
            name.to_string()
        } else {
            format!("{name} (not installed)")
        }
    }

    fn performance(app: &mut JacarandaApp, f: &mut Form, g: &mut dyn Gfx) {
        let before = app.config.performance.effect_distance;
        let after = f.slider(
            &mut app.ui,
            g,
            "Effects up to",
            before,
            4.0,
            256.0,
            48.0,
            4.0,
            "%.0f blocks",
            Some("Farther away, items show only their outline."),
        );
        app.config.performance.effect_distance = edit(app, before, after);
        let before = app.config.performance.max_particles;
        let after = f.int_slider(
            &mut app.ui,
            g,
            "Particles at once",
            before,
            0,
            4000,
            800,
            None,
            Some("Jacaranda's own particles."),
        );
        app.config.performance.max_particles = edit_int(app, before, after);
        if f.more_keyed(&mut app.ui, g, "performance") {
            let effect = app.config.performance.effect_distance;
            let outline = app.config.performance.outline_distance.max(effect);
            let after = f.slider(
                &mut app.ui,
                g,
                "Outlines up to",
                outline,
                effect,
                512.0,
                96.0,
                8.0,
                "%.0f blocks",
                None,
            );
            app.config.performance.outline_distance = edit(app, outline, after);
            let before = app.config.performance.max_vanilla_per_second;
            let after = f.int_slider(
                &mut app.ui,
                g,
                "Game particles a second",
                before,
                0,
                1000,
                120,
                None,
                None,
            );
            app.config.performance.max_vanilla_per_second = edit_int(app, before, after);
        }
    }

    fn newest_shared(dir: &Path) -> Option<PathBuf> {
        let entries = std::fs::read_dir(dir).ok()?;
        let mut best: Option<(SystemTime, PathBuf)> = None;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = path.file_name()?.to_string_lossy().to_lowercase();
            if !(name.ends_with(".txt") || name.ends_with(".json")) {
                continue;
            }
            let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            if best.as_ref().is_none_or(|(when, _)| modified > *when) {
                best = Some((modified, path));
            }
        }
        best.map(|(_, path)| path)
    }

    fn presets(&mut self, app: &mut JacarandaApp, f: &mut Form, g: &mut dyn Gfx) {
        let t = theme();
        let dir = app.config_dir().unwrap_or_default().join("presets");
        let scopes: Vec<&str> = PresetScope::VALUES
            .iter()
            .map(|scope| scope_label(*scope))
            .collect();
        let parts: Vec<&str> = PresetParts::VALUES
            .iter()
            .map(|part| parts_label(*part))
            .collect();
        f.note(
            &mut app.ui,
            g,
            "Presets others shared go over your own looks. Where two give an item effects, the higher one wins. Each can be kept to some items and to some of its effects.",
            t.ink_3,
        );
        if app.config.presets.is_empty() {
            f.note(
                &mut app.ui,
                g,
                "None yet: paste settings someone shared, or add a file from the presets folder.",
                t.ink_3,
            );
        }
        let count = app.config.presets.len();
        for i in 0..count {
            let Some(layer) = app.config.presets.get(i).cloned() else {
                break;
            };
            f.heading(g, &format!("{}. {}", i + 1, layer.name()));
            let readable = dir.join(&layer.file).is_file();
            let on = f.toggle(
                &mut app.ui,
                g,
                "On",
                layer.enabled,
                Some(if readable {
                    "Its effects go over the presets below it and over your own looks."
                } else {
                    "Its file is no longer in the presets folder."
                }),
            );
            if on != layer.enabled {
                if let Some(target) = app.config.presets.get_mut(i) {
                    target.enabled = on;
                }
                app.changed();
            }
            let scope_index = PresetScope::VALUES
                .iter()
                .position(|scope| *scope == layer.scope)
                .unwrap_or(0) as i32;
            let scope_labels: Vec<String> = scopes.iter().map(|s| (*s).to_string()).collect();
            let scope_values = PresetScope::VALUES;
            f.dropdown(
                &mut app.ui,
                g,
                "Used for",
                &scope_labels,
                scope_index,
                move |app: &mut JacarandaApp, kx: i32| {
                    if let Some(target) = app.config.presets.get_mut(i) {
                        target.scope = scope_values[kx as usize];
                    }
                    app.changed();
                },
                Some("Which of the items it gives effects to get them."),
            );
            let parts_index = PresetParts::VALUES
                .iter()
                .position(|part| *part == layer.parts)
                .unwrap_or(0) as i32;
            let parts_labels: Vec<String> = parts.iter().map(|s| (*s).to_string()).collect();
            let parts_values = PresetParts::VALUES;
            f.dropdown(
                &mut app.ui,
                g,
                "Takes",
                &parts_labels,
                parts_index,
                move |app: &mut JacarandaApp, kx: i32| {
                    if let Some(target) = app.config.presets.get_mut(i) {
                        target.parts = parts_values[kx as usize];
                    }
                    app.changed();
                },
                Some("Which of its effects those items get; the rest stay as they are below it."),
            );
            if i > 0
                && f.button(
                    &mut app.ui,
                    g,
                    "Order",
                    "Move up",
                    false,
                    Some("Over the preset above it."),
                )
            {
                app.config.presets.swap(i, i - 1);
                app.changed();
            }
            if i + 1 < app.config.presets.len()
                && f.button(
                    &mut app.ui,
                    g,
                    if i > 0 { "" } else { "Order" },
                    "Move down",
                    false,
                    Some("Under the preset below it."),
                )
            {
                app.config.presets.swap(i, i + 1);
                app.changed();
            }
            if f.button(
                &mut app.ui,
                g,
                "Take it off the list",
                "Remove",
                false,
                Some("Its file stays in the presets folder."),
            ) {
                app.config.presets.remove(i);
                app.changed();
                break;
            }
        }
        f.heading(g, "Add a preset");
        if f.button(
            &mut app.ui,
            g,
            "Settings someone shared",
            "Paste",
            true,
            Some("Copied text (or a settings file's path): saved in the presets folder and put at the top of the list."),
        ) {
            let clip = app.platform().clipboard();
            let pasted = clip.as_deref().and_then(ConfigIo::from_shared);
            match pasted {
                Some(config) => match write_preset(&dir, &config) {
                    Some(file) => {
                        app.config.presets.insert(0, PresetLayer::new(file.clone()));
                        app.changed();
                        self.message = format!("Added {file} at the top. Save to use it.");
                    }
                    None => self.message = "Could not write to the presets folder.".into(),
                },
                None => {
                    self.message = if clip.as_deref().is_some_and(|c| !c.trim().is_empty()) {
                        "No Jacaranda settings in the clipboard, or only part of them. Copy all of the shared text.".into()
                    } else {
                        "The clipboard has no text.".into()
                    };
                }
            }
        }
        let mut files = list_preset_files(&dir);
        files.retain(|file| !app.config.presets.iter().any(|layer| layer.file == *file));
        if !files.is_empty() {
            let mut choices = vec!["Pick a file".to_string()];
            choices.extend(files.iter().cloned());
            let picked = files.clone();
            f.dropdown(
                &mut app.ui,
                g,
                "From the presets folder",
                &choices,
                0,
                move |app: &mut JacarandaApp, kx: i32| {
                    if kx > 0
                        && let Some(file) = picked.get(kx as usize - 1).cloned()
                    {
                        app.config.presets.insert(0, PresetLayer::new(file.clone()));
                        app.changed();
                    }
                },
                Some("Files there that are not on the list yet."),
            );
        }
        if f.button(
            &mut app.ui,
            g,
            "Presets folder",
            "Open folder",
            false,
            Some("Shared settings files (.txt or .json) put here can be added above."),
        ) {
            let _ = std::fs::create_dir_all(&dir);
            app.platform().open_folder(&dir);
        }
        if !self.message.is_empty() {
            let message = self.message.clone();
            f.note(&mut app.ui, g, &message, t.ink_accent);
        }
    }

    fn data(&mut self, app: &mut JacarandaApp, f: &mut Form, g: &mut dyn Gfx) {
        let t = theme();
        if f.button(
            &mut app.ui,
            g,
            "Share your settings",
            "Copy",
            false,
            Some("Copies every look, rule and setting as text."),
        ) {
            let json = app.export_json();
            app.platform().set_clipboard(&json);
            self.message = "Copied to the clipboard.".into();
        }
        if f.button(
            &mut app.ui,
            g,
            "Use shared settings",
            "Paste",
            false,
            Some("Replaces everything with settings copied before: their text, or a settings file's path."),
        ) {
            let clip = app.platform().clipboard();
            if let Some(text) = clip.clone()
                && app.load_shared(&text)
            {
                self.message = "Loaded. Save to keep them.".into();
            } else if clip.as_deref().is_some_and(|c| !c.trim().is_empty()) {
                self.message = "No Jacaranda settings in the clipboard, or only part of them. Copy all of the shared text.".into();
            } else {
                self.message = "The clipboard has no text. A file copied in a folder is no text: open it, copy all of it, or use Load below.".into();
            }
        }
        let shared = app.config_dir().unwrap_or_default().join("shared");
        if f.button(
            &mut app.ui,
            g,
            "Shared settings files",
            "Open folder",
            false,
            Some("Put shared settings files here (.txt or .json), then Load."),
        ) {
            let _ = std::fs::create_dir_all(&shared);
            app.platform().open_folder(&shared);
        }
        if f.button(
            &mut app.ui,
            g,
            "Use the newest shared file",
            "Load",
            false,
            Some("Replaces everything with the newest file in the shared folder."),
        ) {
            let newest = Self::newest_shared(&shared);
            match newest {
                None => {
                    self.message = "No .txt or .json file in config/jacaranda/shared yet.".into()
                }
                Some(path) => {
                    let loaded = ConfigIo::from_shared(&path.to_string_lossy());
                    match loaded {
                        Some(config) => {
                            app.config = config;
                            app.changed();
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            self.message = format!("Loaded {name}. Save to keep them.");
                        }
                        None => {
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            self.message = format!(
                                "{name} holds no Jacaranda settings, or only part of them."
                            );
                        }
                    }
                }
            }
        }
        if f.button(
            &mut app.ui,
            g,
            "Your images",
            "Open folder",
            false,
            Some("PNG files for halo shapes and particles go in config/jacaranda."),
        ) && let Some(dir) = app.config_dir()
        {
            app.platform().open_folder(&dir);
        }
        if f.button(
            &mut app.ui,
            g,
            "Start over",
            "Reset",
            false,
            Some("Back to Jacaranda's own looks and settings."),
        ) {
            let popup = ConfirmPopup::new(
                "Reset everything",
                "Replace every look, rule and group with Jacaranda's defaults?",
                &["Keep mine", "Reset"],
                |app: &mut JacarandaApp, i: i32| {
                    if i == 1 {
                        app.apply_defaults();
                    }
                },
            );
            app.ui.open(Box::new(popup));
        }
        if !self.message.is_empty() {
            let message = self.message.clone();
            f.note(&mut app.ui, g, &message, t.ink_accent);
        }
    }
}

fn trim_summary(trims: &TrimGlow) -> String {
    if !trims.enabled {
        "Glowing trims: off".into()
    } else if trims.pulse {
        "Glowing trims: pulsing".into()
    } else {
        "Glowing trims: on".into()
    }
}

fn scope_label(scope: PresetScope) -> &'static str {
    match scope {
        PresetScope::Everything => "Everything it covers",
        PresetScope::Weapons => "Weapons",
        PresetScope::Swords => "Swords",
        PresetScope::Axes => "Axes",
        PresetScope::Tools => "Tools",
        PresetScope::Ranged => "Bows, crossbows and tridents",
        PresetScope::Armor => "Armor and elytra",
        PresetScope::Books => "Enchanted books",
    }
}

fn parts_label(parts: PresetParts) -> &'static str {
    match parts {
        PresetParts::All => "All of its effects",
        PresetParts::Trails => "Only its swing trails",
        PresetParts::Outlines => "Its outline, glow and glint",
        PresetParts::Particles => "Its particles and letters",
        PresetParts::Light => "Only its light",
        PresetParts::AllButTrails => "All but its swing trails",
    }
}

fn list_preset_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .filter(|name| {
            let low = name.to_lowercase();
            low.ends_with(".txt") || low.ends_with(".json")
        })
        .collect();
    files.sort_by_key(|name| name.to_lowercase());
    files
}

/// A name for the file a pasted preset is saved as.
pub fn preset_name(config: &JacarandaConfig) -> String {
    let mut name = None;
    for id in &config.styles {
        if let Some(style) = config.looks.get(id)
            && !style.name.trim().is_empty()
        {
            name = Some(style.name.clone());
            break;
        }
    }
    let raw = name.unwrap_or_else(|| "Shared preset".into());
    let clean: String = raw
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '_' || *c == '-')
        .collect();
    let clean = clean.trim();
    let clean: String = clean.chars().take(40).collect();
    let clean = clean.trim();
    if clean.is_empty() {
        "Shared preset".into()
    } else {
        clean.to_string()
    }
}

pub fn free_name(dir: &Path, name: &str) -> String {
    let mut file = format!("{name}.txt");
    let mut n = 2;
    while dir.join(&file).exists() && n < 1000 {
        file = format!("{name} {n}.txt");
        n += 1;
    }
    file
}

fn write_preset(dir: &Path, config: &JacarandaConfig) -> Option<String> {
    std::fs::create_dir_all(dir).ok()?;
    let file = free_name(dir, &preset_name(config));
    let json = ConfigIo::to_json(config).ok()?;
    std::fs::write(dir.join(&file), json).ok()?;
    Some(file)
}

fn flip_trails(
    app: &mut JacarandaApp,
    f: &mut Form,
    g: &mut dyn Gfx,
    label: &str,
    pick: impl Fn(&mut super::super::config::Trails) -> &mut bool,
    tip: Option<&str>,
) {
    let before = *pick(&mut app.config.trails);
    let after = f.toggle(&mut app.ui, g, label, before, tip);
    if before != after {
        *pick(&mut app.config.trails) = after;
        app.changed();
    }
}

fn flip_context(
    app: &mut JacarandaApp,
    f: &mut Form,
    g: &mut dyn Gfx,
    label: &str,
    pick: impl Fn(&mut super::super::config::Contexts) -> &mut bool,
    tip: Option<&str>,
) {
    let before = *pick(&mut app.config.contexts);
    let after = f.toggle(&mut app.ui, g, label, before, tip);
    if before != after {
        *pick(&mut app.config.contexts) = after;
        app.changed();
    }
}
