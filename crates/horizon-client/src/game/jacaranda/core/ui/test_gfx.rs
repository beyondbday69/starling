//! A drawing surface that records what it was asked to paint, and a platform
//! with a fixed registry, so the screen can be driven without the game.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::super::color::Argb;
use super::super::config::JacarandaConfig;
use super::super::rules::ItemFacts;
use super::gfx::Gfx;
use super::platform::Platform;
use super::preview::Preview;

/// Six pixels a letter, nine lines high: enough for layout to be measurable.
pub const GLYPH_W: i32 = 6;

#[derive(Clone, Debug)]
pub struct Paint {
    pub rect: [i32; 4],
    pub color: Argb,
}

#[derive(Default)]
pub struct Drawn {
    pub fills: Vec<Paint>,
    pub texts: Vec<(String, i32, i32, Argb)>,
    pub items: Vec<(String, bool, i32, i32)>,
    pub gradients: Vec<([i32; 4], Argb, Argb)>,
    pub clips: Vec<[i32; 4]>,
    pub offsets: Vec<(i32, i32)>,
    pub layers: Vec<i32>,
    pub previews: Vec<[i32; 4]>,
    pub particles: Vec<String>,
    pub shapes: Vec<[i32; 4]>,
}

pub struct TestGfx {
    width: i32,
    height: i32,
    clock: i64,
    ox: i32,
    oy: i32,
    stack: Vec<(i32, i32)>,
    pub drawn: RefCell<Drawn>,
}

impl TestGfx {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            clock: 0,
            ox: 0,
            oy: 0,
            stack: Vec::new(),
            drawn: RefCell::new(Drawn::default()),
        }
    }

    pub fn set_clock(&mut self, millis: i64) {
        self.clock = millis;
    }

    /// Whether anything was painted over the top-left corner of a box.
    pub fn painted(&self, x: i32, y: i32) -> bool {
        self.drawn.borrow().fills.iter().any(|fill| {
            x >= fill.rect[0] && y >= fill.rect[1] && x < fill.rect[2] && y < fill.rect[3]
        })
    }

    pub fn text_y(&self, needle: &str) -> i32 {
        self.drawn
            .borrow()
            .texts
            .iter()
            .find(|(text, ..)| text.contains(needle))
            .map_or(-1, |(_, _, y, _)| *y)
    }

    pub fn text_at(&self, needle: &str) -> Option<(i32, i32)> {
        self.drawn
            .borrow()
            .texts
            .iter()
            .find(|(text, ..)| text.contains(needle))
            .map(|(_, x, y, _)| (*x, *y))
    }

    /// Headings are drawn in capitals, so the match ignores case.
    pub fn has_text(&self, needle: &str) -> bool {
        let needle = needle.to_lowercase();
        self.drawn
            .borrow()
            .texts
            .iter()
            .any(|(text, ..)| text.to_lowercase().contains(&needle))
    }

    /// Where a label was painted, for clicking the row it sits in.
    pub fn text_spot(&self, needle: &str) -> (i32, i32) {
        let needle = needle.to_lowercase();
        self.drawn
            .borrow()
            .texts
            .iter()
            .find(|(text, ..)| text.to_lowercase().contains(&needle))
            .map_or((0, 0), |(_, x, y, _)| (*x, *y))
    }

    /// The same, but the whole label has to match.
    pub fn text_spot_exact(&self, needle: &str) -> (i32, i32) {
        let needle = needle.to_lowercase();
        self.drawn
            .borrow()
            .texts
            .iter()
            .find(|(text, ..)| text.to_lowercase() == needle)
            .map_or((0, 0), |(_, x, y, _)| (*x, *y))
    }

    pub fn item_count(&self) -> usize {
        self.drawn.borrow().items.len()
    }

    pub fn clear(&self) {
        *self.drawn.borrow_mut() = Drawn::default();
    }
}

impl Gfx for TestGfx {
    fn screen_width(&mut self) -> i32 {
        self.width
    }

    fn screen_height(&mut self) -> i32 {
        self.height
    }

    fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Argb) {
        let (dx, dy) = (self.ox, self.oy);
        self.drawn.borrow_mut().fills.push(Paint {
            rect: [x0 + dx, y0 + dy, x1 + dx, y1 + dy],
            color,
        });
    }

    fn gradient_v(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, top: Argb, bottom: Argb) {
        let (dx, dy) = (self.ox, self.oy);
        self.drawn
            .borrow_mut()
            .gradients
            .push(([x0 + dx, y0 + dy, x1 + dx, y1 + dy], top, bottom));
    }

    fn text(&mut self, s: &str, x: i32, y: i32, color: Argb) -> i32 {
        let (dx, dy) = (self.ox, self.oy);
        self.drawn
            .borrow_mut()
            .texts
            .push((s.to_string(), x + dx, y + dy, color));
        self.text_width(s)
    }

    fn text_width(&mut self, s: &str) -> i32 {
        s.chars().count() as i32 * GLYPH_W
    }

    fn logo(&mut self, x: i32, y: i32, size: i32) {
        self.drawn
            .borrow_mut()
            .items
            .push(("jacaranda:logo".into(), false, x, y));
        let _ = size;
    }

    fn item(&mut self, id: &str, enchanted: bool, x: i32, y: i32) {
        let (dx, dy) = (self.ox, self.oy);
        self.drawn
            .borrow_mut()
            .items
            .push((id.to_string(), enchanted, x + dx, y + dy));
    }

    fn glyph(&mut self, codepoint: i32, x: i32, y: i32, size: i32, color: Argb) {
        let _ = (codepoint, size, color);
        self.drawn.borrow_mut().fills.push(Paint {
            rect: [x, y, x + 1, y + 1],
            color,
        });
    }

    fn particle(&mut self, id: &str, x: i32, y: i32, size: i32, color: Argb) {
        let _ = (x, y, size, color);
        self.drawn.borrow_mut().particles.push(id.to_string());
    }

    fn shape(&mut self, key: &super::super::fx::HaloKey, x: i32, y: i32, size: i32, color: Argb) {
        let _ = (key, color);
        self.drawn
            .borrow_mut()
            .shapes
            .push([x, y, x + size, y + size]);
    }

    fn push_clip(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.drawn.borrow_mut().clips.push([x0, y0, x1, y1]);
    }

    fn pop_clip(&mut self) {
        self.drawn.borrow_mut().clips.pop();
    }

    fn push(&mut self, dx: i32, dy: i32) {
        self.stack.push((self.ox, self.oy));
        self.ox += dx;
        self.oy += dy;
        self.drawn.borrow_mut().offsets.push((dx, dy));
    }

    fn pop(&mut self) {
        if let Some((ox, oy)) = self.stack.pop() {
            self.ox = ox;
            self.oy = oy;
        }
        self.drawn.borrow_mut().offsets.pop();
    }

    fn preview(&mut self, preview: &Preview, x0: i32, y0: i32, x1: i32, y1: i32) {
        let _ = preview;
        let (dx, dy) = (self.ox, self.oy);
        self.drawn
            .borrow_mut()
            .previews
            .push([x0 + dx, y0 + dy, x1 + dx, y1 + dy]);
    }

    fn millis(&mut self) -> i64 {
        self.clock
    }

    fn layer(&mut self, level: i32) {
        self.drawn.borrow_mut().layers.push(level);
    }
}

/// Facts about one item: what the rules ask of a stack.
pub struct TestFacts {
    id: String,
    tags: Vec<String>,
    enchanted: bool,
    rarity: i32,
}

impl ItemFacts for TestFacts {
    fn id(&self) -> &str {
        &self.id
    }

    fn has_tag(&self, id: &str) -> bool {
        self.tags.iter().any(|tag| tag == id)
    }

    fn enchanted(&self) -> bool {
        self.enchanted
    }

    fn glint(&self) -> bool {
        self.enchanted
    }

    fn rarity(&self) -> i32 {
        self.rarity
    }

    fn palette_color(&self) -> u32 {
        0xff80_80ff
    }
}

/// A registry with just enough in it to fill every list the screen shows.
pub struct TestPlatform {
    items: Vec<String>,
    tags: HashMap<String, Vec<String>>,
    namespaces: Vec<String>,
    config_dir: PathBuf,
    clipboard: RefCell<String>,
    pub applied: RefCell<Option<JacarandaConfig>>,
    pub closed: RefCell<bool>,
    pub opened_folders: RefCell<Vec<PathBuf>>,
    shader_pack: bool,
}

impl TestPlatform {
    pub fn new(config_dir: impl Into<PathBuf>) -> Self {
        let items = vec![
            "minecraft:diamond_sword",
            "minecraft:iron_sword",
            "minecraft:gold_ingot",
            "minecraft:apple",
            "minecraft:bow",
            "minecraft:iron_pickaxe",
            "minecraft:totem_of_undying",
            "minecraft:book",
            "minecraft:enchanted_book",
            "minecraft:elytra",
            "minecraft:diamond_helmet",
            "minecraft:nether_star",
            "minecraft:golden_apple",
            "minecraft:enchanted_golden_apple",
            "minecraft:heart_of_the_sea",
            "minecraft:dragon_egg",
            "minecraft:trident",
            "minecraft:netherite_chestplate",
            "acme:laser_sword",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        let mut tags = HashMap::new();
        tags.insert(
            "minecraft:swords".to_string(),
            vec![
                "minecraft:diamond_sword".to_string(),
                "minecraft:iron_sword".to_string(),
            ],
        );
        tags.insert(
            "minecraft:head_armor".to_string(),
            vec!["minecraft:diamond_helmet".to_string()],
        );
        tags.insert(
            "minecraft:chest_armor".to_string(),
            vec!["minecraft:netherite_chestplate".to_string()],
        );
        Self {
            items,
            tags,
            namespaces: vec!["minecraft".into(), "acme".into()],
            config_dir: config_dir.into(),
            clipboard: RefCell::new(String::new()),
            applied: RefCell::new(None),
            closed: RefCell::new(false),
            opened_folders: RefCell::new(Vec::new()),
            shader_pack: false,
        }
    }

    pub fn with_shader_pack(mut self, on: bool) -> Self {
        self.shader_pack = on;
        self
    }

    pub fn set_clipboard_text(&self, text: &str) {
        *self.clipboard.borrow_mut() = text.to_string();
    }

    pub fn clipboard_text(&self) -> String {
        self.clipboard.borrow().clone()
    }
}

impl Platform for TestPlatform {
    fn item_ids(&self) -> Vec<String> {
        self.items.clone()
    }

    fn item_name(&self, id: &str) -> String {
        let path = id.split_once(':').map_or(id, |(_, path)| path);
        path.split('_')
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn item_tags(&self) -> Vec<String> {
        self.tags.keys().cloned().collect()
    }

    fn tag_items(&self, tag: &str) -> Vec<String> {
        self.tags.get(tag).cloned().unwrap_or_default()
    }

    fn item_namespaces(&self) -> Vec<String> {
        self.namespaces.clone()
    }

    fn mod_name(&self, namespace: &str) -> String {
        match namespace {
            "minecraft" => "Minecraft".into(),
            other => other.to_uppercase(),
        }
    }

    fn particle_ids(&self) -> Vec<String> {
        vec![
            "minecraft:flame".into(),
            "minecraft:end_rod".into(),
            "minecraft:smoke".into(),
        ]
    }

    fn particle_usable(&self, id: &str) -> bool {
        !id.is_empty()
    }

    fn particle_takes_color(&self, id: &str) -> bool {
        id.starts_with("minecraft:")
    }

    fn facts(&self, item: &str, enchanted: bool) -> Box<dyn ItemFacts> {
        let rarity = if item.contains("totem")
            || item.contains("nether_star")
            || item.contains("golden_apple")
        {
            2
        } else if item.contains("diamond") || item.contains("elytra") {
            1
        } else {
            0
        };
        Box::new(TestFacts {
            id: item.to_string(),
            tags: self
                .tags
                .iter()
                .filter(|(_, items)| items.iter().any(|candidate| candidate == item))
                .map(|(tag, _)| tag.clone())
                .collect(),
            enchanted,
            rarity,
        })
    }

    fn config_dir(&self) -> Option<PathBuf> {
        Some(self.config_dir.clone())
    }

    fn custom_images(&self, kind: &str) -> Vec<String> {
        if kind == "shapes" {
            vec!["star.png".into()]
        } else {
            Vec::new()
        }
    }

    fn mod_loaded(&self, id: &str) -> bool {
        id == "polytone"
    }

    fn shader_pack_on(&self) -> bool {
        self.shader_pack
    }

    fn set_clipboard(&self, text: &str) {
        *self.clipboard.borrow_mut() = text.to_string();
    }

    fn clipboard(&self) -> Option<String> {
        Some(self.clipboard.borrow().clone())
    }

    fn open_folder(&self, path: &Path) {
        self.opened_folders.borrow_mut().push(path.to_path_buf());
    }

    fn apply(&mut self, config: JacarandaConfig) {
        *self.applied.borrow_mut() = Some(config);
    }

    fn close(&mut self) {
        *self.closed.borrow_mut() = true;
    }

    fn text(&self, _key: &str, fallback: &str) -> String {
        fallback.to_string()
    }
}
