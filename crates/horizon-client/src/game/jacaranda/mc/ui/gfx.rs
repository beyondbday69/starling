//! `GfxImpl`: the portable screen's drawing surface, on the game's HUD batch.
//! Fill, gradient, text, sprites, items, clips and the panes' offsets map
//! straight onto `HudBatch`; the item preview in the pane is the item model
//! itself, turned by the pane's yaw and pitch and drawn through the GUI's own
//! 3D path (`HudBatch::quad_3d` plus its depth range), which is what
//! Minecraft's picture-in-picture renderer does with `PreviewState`.

use std::time::Instant;

use horizon_assets::item_model::DisplayContext;
use horizon_client::{
    hud::{HudBatch, Rect, rgba},
    items::ItemStack,
    mesher::Vertex,
    text::{Style as TextStyle, Text},
};
use horizon_core::nbt::Tag;
use horizon_items::item_data::StackData;

use crate::game::Game;
use crate::game::jacaranda::core::{
    color::Argb,
    fx::HaloKey,
    particle::ParticleShape,
    style::GlyphAlphabet,
    ui::{Gfx, Preview, PreviewBackdrop, View},
};

use super::super::batch::FULL_BRIGHT;
use super::preview_state;

/// The screen's body and title fonts, and its logo, as the mod's pack names them.
const BODY_FONT: &str = "jacaranda:body";
const TITLE_FONT: &str = "jacaranda:title";
const BODY_SPRITE: &str = "jacaranda:font/body";
const TITLE_SPRITE: &str = "jacaranda:font/title";
const LOGO: &str = "jacaranda:gui/logo";
/// The built-in particle sheets (`Textures.SHEET` and `SHEET_LIGHT`).
const SHEET: &str = "jacaranda:particle/sheet";
/// Vanilla's enchanting-table letters, in the particle atlas (`Textures.glyph`).
const SGA: &str = "minecraft:particle/sga_";
/// The alphabets the illager runes are cut from (`Textures.ILLAGER_FILE`).
const ILLAGER_SHEET: [&str; 2] = ["minecraft:font/asciillager", "minecraft:asciillager"];
/// `Textures.ILLAGER_ROWS`: the rune sheet's layout, a letter to a cell.
const ILLAGER_ROWS: [&str; 5] = [
    "!,-.0123456789?a",
    "bcdefghijklmnopq",
    "rstuvwxyzABCDEFG",
    "HIJKLMNOPQRSTUVW",
    "XYZ",
];
/// An item with no registry entry stands in as stone, as `GfxImpl.stack` does.
const STAND_IN: &str = "minecraft:stone";

/// A stack of `id` with no components, its glint forced when `enchanted`
/// (`ItemStack` with `DataComponents.ENCHANTMENT_GLINT_OVERRIDE`). An id the
/// registry lacks stands in as stone; air is drawn as nothing.
pub(in crate::game) fn item_stack(game: &Game<'_>, id: &str, enchanted: bool) -> ItemStack {
    item_stack_in(&game.res, id, enchanted)
}

/// [`item_stack`] against a registry the caller already holds.
pub(in crate::game) fn item_stack_in(
    res: &crate::game::Resources,
    id: &str,
    enchanted: bool,
) -> ItemStack {
    let items = res.items();
    let item = if items.get(id).is_some() {
        id
    } else if items.get(STAND_IN).is_some() {
        STAND_IN
    } else {
        "minecraft:air"
    };
    let mut stack = ItemStack::new(item, 1);
    if enchanted {
        let mut data = StackData::default();
        data.set_other("minecraft:enchantment_glint_override", Some(Tag::Byte(1)));
        stack.extra = Some(Box::new(data));
    }
    stack
}

/// A clip the screen pushed: the quads drawn from `mark`, and the rect they
/// are cut to.
struct Clip {
    mark: usize,
    rect: [f32; 4],
}

pub(in crate::game) struct GfxImpl<'g, 'a> {
    game: &'g Game<'a>,
    batch: &'g mut HudBatch,
    /// The atlas the batch paints from, held apart from `game` so a draw
    /// borrows only that field while the batch is borrowed mutably.
    atlas: &'g horizon_client::hud::HudAtlas,
    /// The pane offsets `push`/`pop` move, added to every coordinate drawn.
    ox: i32,
    oy: i32,
    offsets: Vec<(i32, i32)>,
    clips: Vec<Clip>,
    start: Instant,
}

impl<'g, 'a> GfxImpl<'g, 'a> {
    pub(in crate::game) fn new(
        game: &'g Game<'a>,
        batch: &'g mut HudBatch,
        start: Instant,
    ) -> Self {
        Self {
            game,
            batch,
            atlas: &game.gui.atlas,
            ox: 0,
            oy: 0,
            offsets: Vec::new(),
            clips: Vec::new(),
            start,
        }
    }

    /// A colour as the batch takes it (`hud::rgba`'s packing, alpha first).
    fn color(argb: Argb) -> u32 {
        hud_color(argb.0)
    }

    fn has_sprite(&self, name: &str) -> bool {
        self.atlas.sprites.contains_key(name)
    }

    /// A label in `font`, the screen's own when the pack is loaded and the
    /// default font otherwise (a screen opened over the title has no pack).
    fn label(&self, s: &str, font: &str, sprite: &str) -> Text {
        let mut style = TextStyle::default();
        if self.has_sprite(sprite) {
            style.font = Some(font.to_owned());
        }
        Text::styled(s, style)
    }

    fn draw_sprite(&mut self, name: &str, x: i32, y: i32, size: i32, color: u32) -> bool {
        if !self.has_sprite(name) {
            return false;
        }
        self.batch.sprite_scaled(
            self.atlas,
            name,
            x as f32,
            y as f32,
            size as f32,
            size as f32,
            color,
        );
        true
    }
}

impl Gfx for GfxImpl<'_, '_> {
    fn screen_width(&mut self) -> i32 {
        self.batch.width as i32
    }

    fn screen_height(&mut self) -> i32 {
        self.batch.height as i32
    }

    fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Argb) {
        if x1 <= x0 || y1 <= y0 || color.a() == 0 {
            return;
        }
        let (x, y) = ((x0 + self.ox) as f32, (y0 + self.oy) as f32);
        self.batch.fill(
            self.atlas,
            x,
            y,
            (x1 - x0) as f32,
            (y1 - y0) as f32,
            Self::color(color),
        );
    }

    fn gradient_v(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, top: Argb, bottom: Argb) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (x, y) = ((x0 + self.ox) as f32, (y0 + self.oy) as f32);
        self.batch.fill_gradient(
            self.atlas,
            (x, y, (x1 - x0) as f32, (y1 - y0) as f32),
            Self::color(top),
            Self::color(bottom),
        );
    }

    fn text(&mut self, s: &str, x: i32, y: i32, color: Argb) -> i32 {
        let label = self.label(s, BODY_FONT, BODY_SPRITE);
        let (x, y) = ((x + self.ox) as f32, (y + self.oy) as f32);
        let advance = self
            .batch
            .text_styled(self.atlas, &label, x, y, Self::color(color), false);
        advance.round() as i32
    }

    fn text_width(&mut self, s: &str) -> i32 {
        let label = self.label(s, BODY_FONT, BODY_SPRITE);
        self.atlas.font.width_text(&label).round() as i32
    }

    fn title(&mut self, s: &str, x: i32, y: i32, color: Argb) -> i32 {
        let label = self.label(s, TITLE_FONT, TITLE_SPRITE);
        let (x, y) = ((x + self.ox) as f32, (y + self.oy) as f32);
        let advance = self
            .batch
            .text_styled(self.atlas, &label, x, y, Self::color(color), false);
        advance.round() as i32
    }

    fn title_width(&mut self, s: &str) -> i32 {
        let label = self.label(s, TITLE_FONT, TITLE_SPRITE);
        self.atlas.font.width_text(&label).round() as i32
    }

    fn logo(&mut self, x: i32, y: i32, size: i32) {
        self.draw_sprite(LOGO, x + self.ox, y + self.oy, size, u32::MAX);
    }

    fn layer(&mut self, _level: i32) {
        // The batch draws in the order it is filled, and the screen draws its
        // top layer last: the popups and the tooltip are already on top.
    }

    fn item(&mut self, id: &str, enchanted: bool, x: i32, y: i32) {
        let stack = item_stack(self.game, id, enchanted);
        if &*stack.item == "minecraft:air" {
            return;
        }
        let (x, y) = ((x + self.ox) as f32, (y + self.oy) as f32);
        self.game.draw_item_model(self.batch, &stack, x, y);
    }

    /// `GlyphAlphabet`'s rune `codepoint`, drawn `size` pixels square: the
    /// alphabet's own text-font letter, vanilla's enchanting-table sprite, or
    /// the illager runes cut from the illager font's sheet.
    fn glyph(&mut self, codepoint: i32, x: i32, y: i32, size: i32, color: Argb) {
        let (x, y) = (x + self.ox, y + self.oy);
        let alphabet = GlyphAlphabet::of_key(codepoint);
        let letter = GlyphAlphabet::letter_of(codepoint);
        if alphabet.uses_text_font() {
            let points = alphabet.code_points();
            if let Some(ch) = points
                .get(letter % points.len().max(1))
                .and_then(|point| char::from_u32(*point))
            {
                let style = TextStyle {
                    font: Some("minecraft:alt".to_owned()),
                    ..Default::default()
                };
                let text = Text::styled(ch.to_string(), style);
                let start = self.batch.vertices.len();
                self.batch.text_styled(
                    self.atlas,
                    &text,
                    x as f32,
                    y as f32,
                    Self::color(color),
                    false,
                );
                let scale = size as f32 / 8.0;
                let (cx, cy) = (x as f32 + 4.0, y as f32 + 4.0);
                self.batch.scale_since(start, cx, cy, scale, scale);
                return;
            }
        }
        if alphabet == GlyphAlphabet::Illager && self.illager_letter(letter, x, y, size, color) {
            return;
        }
        // `Textures.glyph`: the particle atlas' own `sga_<letter>`.
        let name = format!("{SGA}{}", char::from(b'a' + (letter % 26) as u8));
        self.draw_sprite(&name, x, y, size, Self::color(color));
    }

    fn particle(&mut self, id: &str, x: i32, y: i32, size: i32, color: Argb) {
        let (x, y) = (x + self.ox, y + self.oy);
        let millis = self.millis();
        if !id.starts_with("jacaranda:") && !id.starts_with("custom:") {
            // A vanilla particle type's own sprite, from the particle atlas.
            let path = id.strip_prefix("minecraft:").unwrap_or(id);
            for name in [
                format!("minecraft:particle/{path}"),
                format!("minecraft:{path}"),
            ] {
                if self.draw_sprite(&name, x, y, size, u32::MAX) {
                    return;
                }
            }
            return;
        }
        match id {
            "jacaranda:glyph" => self.glyph((millis / 600 % 26) as i32, x, y, size, color),
            "jacaranda:rune" => {
                let key = GlyphAlphabet::Illager.key((millis / 600 % 26) as i32);
                self.glyph(key, x, y, size, color);
            }
            custom if custom.starts_with("custom:") => {
                let name = format!("jacaranda:custom/particles/{}", &custom["custom:".len()..]);
                self.draw_sprite(&name, x, y, size, Self::color(color));
            }
            _ => {
                // A cell of the built-in four-by-four sheet.
                let path = id.split_once(':').map_or(id, |(_, path)| path);
                let shape = ParticleShape::by_id(path).unwrap_or(ParticleShape::Dot);
                self.sheet_cell(shape, x, y, size, Self::color(color));
            }
        }
    }

    fn shape(&mut self, key: &HaloKey, x: i32, y: i32, size: i32, color: Argb) {
        // The halo's own alpha, rasterised as `Shapes.halo` does, over a grid
        // of quads: the shape, its rays, its thickness and its falloff all
        // come from the key rather than from a stand-in disc.
        let texels = (size.max(1) as usize).min(20);
        let Some(pixels) = key.rasterize(texels) else {
            // A custom image's own texture, when a pack provides it.
            if let Some(name) = key.custom.as_deref() {
                let name = format!("jacaranda:halo/{name}");
                self.draw_sprite(&name, x + self.ox, y + self.oy, size, Self::color(color));
            }
            return;
        };
        let cell = size as f32 / texels as f32;
        let (x, y) = (x + self.ox, y + self.oy);
        for row in 0..texels {
            for column in 0..texels {
                let pixel = pixels[row * texels + column];
                let alpha = pixel.a();
                if alpha == 0 {
                    continue;
                }
                let tinted = color.with_alpha(i32::from(alpha) * i32::from(color.a()) / 255);
                self.batch.fill(
                    self.atlas,
                    x as f32 + column as f32 * cell,
                    y as f32 + row as f32 * cell,
                    cell,
                    cell,
                    Self::color(tinted),
                );
            }
        }
    }

    fn push_clip(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let mut rect = [
            (x0 + self.ox) as f32,
            (y0 + self.oy) as f32,
            (x1.max(x0) + self.ox) as f32,
            (y1.max(y0) + self.oy) as f32,
        ];
        if let Some(outer) = self.clips.last() {
            rect = [
                rect[0].max(outer.rect[0]),
                rect[1].max(outer.rect[1]),
                rect[2].min(outer.rect[2]),
                rect[3].min(outer.rect[3]),
            ];
        }
        self.clips.push(Clip {
            mark: self.batch.vertices.len(),
            rect,
        });
    }

    fn pop_clip(&mut self) {
        let Some(clip) = self.clips.pop() else {
            return;
        };
        if self.batch.vertices.len() <= clip.mark {
            return;
        }
        self.batch.clip_since(
            clip.mark,
            clip.rect[0],
            clip.rect[1],
            clip.rect[2],
            clip.rect[3],
        );
    }

    fn push(&mut self, dx: i32, dy: i32) {
        self.offsets.push((self.ox, self.oy));
        self.ox += dx;
        self.oy += dy;
    }

    fn pop(&mut self) {
        if let Some((ox, oy)) = self.offsets.pop() {
            self.ox = ox;
            self.oy = oy;
        }
    }

    fn preview(&mut self, preview: &Preview, x0: i32, y0: i32, x1: i32, y1: i32) {
        let rect = [x0 + self.ox, y0 + self.oy, x1 + self.ox, y1 + self.oy];
        preview_state::draw(self.game, self.batch, preview, rect, self.start);
    }

    fn millis(&mut self) -> i64 {
        self.start.elapsed().as_millis() as i64
    }
}

impl GfxImpl<'_, '_> {
    /// The illager runes carry no code points: `Textures.makeIllagerSheet` cuts
    /// each letter's cell out of the illager font's own sheet by its row.
    fn illager_letter(&mut self, letter: usize, x: i32, y: i32, size: i32, color: Argb) -> bool {
        let mut at = None;
        for (row, cells) in ILLAGER_ROWS.iter().enumerate() {
            let wanted = [
                char::from(b'a' + (letter % 26) as u8),
                char::from(b'A' + (letter % 26) as u8),
            ];
            for wanted in wanted {
                if let Some(column) = cells.chars().position(|c| c == wanted) {
                    at = Some((row, column));
                }
            }
            if at.is_some() {
                break;
            }
        }
        let Some((row, column)) = at else {
            return false;
        };
        let Some(sheet) = ILLAGER_SHEET
            .iter()
            .find_map(|name| self.atlas.sprites.get(*name).copied())
        else {
            return false;
        };
        let columns = ILLAGER_ROWS
            .iter()
            .map(|row| row.chars().count())
            .max()
            .unwrap_or(1);
        let rows = ILLAGER_ROWS.len();
        let (du, dv) = (
            (sheet.u1 - sheet.u0) / columns as f32,
            (sheet.v1 - sheet.v0) / rows as f32,
        );
        let cell = Rect {
            u0: sheet.u0 + du * column as f32,
            v0: sheet.v0 + dv * row as f32,
            u1: sheet.u0 + du * (column + 1) as f32,
            v1: sheet.v0 + dv * (row + 1) as f32,
            w: (sheet.w / columns as u32).max(1),
            h: (sheet.h / rows as u32).max(1),
        };
        self.batch.rect_uv(
            x as f32,
            y as f32,
            size as f32,
            size as f32,
            cell,
            Self::color(color),
        );
        true
    }

    /// One cell of the built-in particle sheet, by the shape's four-by-four
    /// place in it (`Textures.sheet`).
    fn sheet_cell(&mut self, shape: ParticleShape, x: i32, y: i32, size: i32, color: u32) {
        let Some(sheet) = self.atlas.sprites.get(SHEET).copied() else {
            return;
        };
        let [[u0, v0], [u1, v1]] = shape.uv();
        let (fu, fv) = (sheet.u1 - sheet.u0, sheet.v1 - sheet.v0);
        let cell = Rect {
            u0: sheet.u0 + fu * u0,
            v0: sheet.v0 + fv * v0,
            u1: sheet.u0 + fu * u1,
            v1: sheet.v0 + fv * v1,
            w: (sheet.w as f32 * (u1 - u0)) as u32,
            h: (sheet.h as f32 * (v1 - v0)) as u32,
        };
        self.batch
            .rect_uv(x as f32, y as f32, size as f32, size as f32, cell, color);
    }
}

/// Draw `verts` — an item model already posed into GUI pixels — as the GUI's
/// 3D quads, its foil faces on the glint pipeline over them, with per-face
/// depth resolved inside `clip`'s rect.
pub(in crate::game) fn emit_posed(batch: &mut HudBatch, verts: Vec<Vertex>, clip: [f32; 4]) {
    let start = batch.vertices.len();
    let mut foil = Vec::new();
    for quad in verts.as_chunks::<4>().0 {
        let pos: [[f32; 3]; 4] = std::array::from_fn(|index| quad[index].pos);
        let uv: [[f32; 2]; 4] = std::array::from_fn(|index| quad[index].uv);
        if quad[0].glint_uv != [0.0, 0.0] {
            let glint: [[f32; 2]; 4] = std::array::from_fn(|index| quad[index].glint_uv);
            foil.push((pos, uv, glint));
        } else {
            batch.quad_3d(pos, uv, quad[0].color);
        }
    }
    let glint = batch.vertices.len();
    for (pos, uv, glint_uv) in foil {
        batch.quad_3d_glint(pos, uv, glint_uv, false);
    }
    batch.depth_glint_since(start, glint, clip);
}

/// A packed `0xAARRGGBB` as the batch takes it (`hud::rgba`'s alpha-first
/// packing, which the GUI's own colours already use).
pub(in crate::game) fn hud_color(argb: u32) -> u32 {
    let [a, r, g, b] = argb.to_be_bytes();
    rgba(r, g, b, a)
}

/// The item context the pane's view shows (`PreviewState.of`).
pub(in crate::game) fn view_context(view: View) -> DisplayContext {
    match view {
        View::Hand => DisplayContext::ThirdPersonRightHand,
        View::Ground => DisplayContext::Ground,
        View::Slot | View::Worn => DisplayContext::Gui,
    }
}

/// The pane's own light: every preview is drawn fully lit, as
/// `PreviewRenderer` sets `15728880` for the item.
pub(in crate::game) const PREVIEW_LIGHT: u32 = FULL_BRIGHT;

/// The backdrop a preview pane paints behind its item: its fill (or its
/// gradient's top and bottom) and, for the lit one, its grid lines
/// (`GfxImpl.preview`'s three cases).
pub(in crate::game) fn backdrop_color(backdrop: PreviewBackdrop) -> (u32, u32) {
    match backdrop {
        // `fill(-526853)` under `fill(257642608)` grid lines every 16 pixels.
        PreviewBackdrop::Light => (0xfff7_f5fb, 0x0f5b_5070),
        // `fillGradient(-14016707, -15594467)`.
        PreviewBackdrop::Dark => (0xff2a_1f3d, 0xff12_0c1d),
        // `fillGradient(-16315617, -14805968)`, over its star field.
        PreviewBackdrop::Night => (0xff07_0b1f, 0xff1e_1430),
    }
}
