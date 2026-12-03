//! `ArmorHook`: the alpha a worn armour piece shares between its textures, as
//! one silhouette picture, and the piece's model captured against it. The
//! captured cells grow the outlines and glow around the armour the game draws.

use std::collections::HashMap;

use glam::Mat4;

use super::super::{
    core::fx::Mesh,
    geometry::{Cell, PictureId, Silhouettes},
    stack_facts::StackFacts,
};
use super::batch::Sink;
use super::item_hook;
use super::state::Jacaranda;
use crate::game::Game;
use crate::mobs::{Part, anim::Poses, render::posed};
use horizon_items::items::ItemStack;

/// One armour texture's pixels, as the resource stack decoded them.
pub(in crate::game) struct Texture<'a> {
    pub width: u32,
    pub height: u32,
    /// RGBA8, `width * height * 4`.
    pub rgba: &'a [u8],
}

impl Texture<'_> {
    fn alpha(&self, x: usize, y: usize) -> u8 {
        let (x, y) = (
            x.min(self.width as usize - 1),
            y.min(self.height as usize - 1),
        );
        self.rgba
            .get(y * self.width as usize * 4 + x * 4 + 3)
            .copied()
            .unwrap_or(0)
    }
}

/// `ArmorHook.skin`: the piece's textures combined, each resampled to the
/// first one's size, keeping the brightest alpha at each texel.
pub(in crate::game) fn skin(
    silhouettes: &mut Silhouettes,
    id: PictureId,
    textures: &[Texture<'_>],
) -> Option<Cell> {
    let first = textures.first()?;
    if first.width == 0 || first.height == 0 {
        return None;
    }
    let (w, h) = (first.width as usize, first.height as usize);
    if textures
        .iter()
        .any(|texture| texture.rgba.len() < texture.width as usize * texture.height as usize * 4)
    {
        return None;
    }
    silhouettes.picture(id, [w, h], |x, y| {
        let mut alpha = 0;
        for texture in textures {
            let tx = x * texture.width as usize / w;
            let ty = y * texture.height as usize / h;
            alpha = alpha.max(texture.alpha(tx, ty));
        }
        alpha
    })
}

/// The identity a piece's textures share: the same set in the same order is the
/// same picture (`ArmorHook`'s key).
pub(in crate::game) fn picture_id(textures: &[&str]) -> PictureId {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for texture in textures {
        for byte in texture.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        // The separator keeps ("ab", "c") and ("a", "bc") apart.
        hash ^= b';' as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    PictureId(hash)
}

/// The painted part of one face of a worn piece, in the piece's own texels
/// (`ArmorHook.fill`): how much of the face's rectangle the armour paints, how
/// much of the painted rectangle that fills, and both rectangles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Fill {
    pub coverage: f32,
    pub solid: f32,
    pub painted: [usize; 4],
    pub whole: [usize; 4],
}

/// One worn piece: the combined silhouette of its textures, and those textures
/// for the faces' fills.
pub(in crate::game) struct Piece<'a> {
    pub cell: Cell,
    pub width: usize,
    pub height: usize,
    pub textures: &'a [Texture<'a>],
    fills: HashMap<[usize; 4], Fill>,
}

impl<'a> Piece<'a> {
    pub fn new(width: usize, height: usize, textures: &'a [Texture<'a>]) -> Self {
        Self {
            cell: Cell {
                bounds: [[0.0, 0.0], [1.0, 1.0]],
                see_through: false,
                generation: 0,
            },
            width,
            height,
            textures,
            fills: HashMap::new(),
        }
    }

    /// The brightest alpha the piece's textures give one texel, as [`skin`]
    /// merged them.
    fn alpha(&self, x: usize, y: usize) -> u8 {
        let (w, h) = (self.width.max(1), self.height.max(1));
        let mut alpha = 0;
        for texture in self.textures {
            let tx = x * texture.width as usize / w;
            let ty = y * texture.height as usize / h;
            alpha = alpha.max(texture.alpha(tx, ty));
        }
        alpha
    }

    /// `ArmorHook.fill`: how much of the face `u0..u1`, `v0..v1` the piece
    /// paints, in the piece's own texels.
    pub fn fill(&mut self, [u0, v0, u1, v1]: [f32; 4]) -> Fill {
        let (w, h) = (self.width.max(1), self.height.max(1));
        let x0 = ((u0 * w as f32 + 0.001).floor() as isize).max(0) as usize;
        let y0 = ((v0 * h as f32 + 0.001).floor() as isize).max(0) as usize;
        let x1 = ((u1 * w as f32 - 0.001).ceil() as usize).min(w).max(x0 + 1);
        let y1 = ((v1 * h as f32 - 0.001).ceil() as usize).min(h).max(y0 + 1);
        let whole = [x0, y0, x1, y1];
        if let Some(&known) = self.fills.get(&whole) {
            return known;
        }
        let mut filled = 0;
        let mut painted = [x1, y1, x0, y0];
        for y in y0..y1 {
            for x in x0..x1 {
                if self.alpha(x, y) >= 26 {
                    filled += 1;
                    painted[0] = painted[0].min(x);
                    painted[1] = painted[1].min(y);
                    painted[2] = painted[2].max(x + 1);
                    painted[3] = painted[3].max(y + 1);
                }
            }
        }
        let total = (x1 - x0) * (y1 - y0);
        let fill = if filled == 0 {
            Fill {
                coverage: 0.0,
                solid: 0.0,
                painted: whole,
                whole,
            }
        } else {
            Fill {
                coverage: filled as f32 / total as f32,
                solid: filled as f32
                    / ((painted[2] - painted[0]) * (painted[3] - painted[1])).max(1) as f32,
                painted,
                whole,
            }
        };
        if self.fills.len() <= 4096 {
            self.fills.insert(whole, fill);
        } else {
            self.fills.clear();
            self.fills.insert(whole, fill);
        }
        fill
    }
}

/// `ArmorHook.collect`: the piece's part of `part`'s model captured as quads,
/// under `base` and the part's own animation (`poses`). Quads the armour does
/// not paint become covers, so the outline takes their shape out.
pub(in crate::game) fn worn(
    part: &Part,
    base: Mat4,
    poses: &Poses,
    piece: &mut Piece<'_>,
    mesh: &mut Mesh,
) {
    if poses.is_hidden(part) {
        return;
    }
    let pose = poses.pose(part);
    let matrix = posed(base, pose);
    let skip = poses.skips(part) || (pose[6] == 0.0 && pose[7] == 0.0 && pose[8] == 0.0);
    if !skip {
        let fills: Vec<Fill> = part
            .polygons
            .iter()
            .map(|polygon| piece.fill(uv_rect(&polygon.vertices.map(|v| [v[3], v[4]]))))
            .collect();
        // A part the armour never paints draws none of its faces: `ArmorHook`
        // makes the same check per cube, and this capture keeps no cube
        // grouping, so a part whose faces are all unpainted is skipped whole.
        if fills.iter().any(|fill| fill.coverage > 0.05) {
            for (polygon, fill) in part.polygons.iter().zip(fills) {
                let corners = polygon.vertices.map(|v| {
                    matrix
                        .transform_point3(glam::Vec3::new(v[0], v[1], v[2]) / 16.0)
                        .to_array()
                });
                if fill.coverage <= 0.05 {
                    cover(mesh, corners, polygon, matrix);
                    continue;
                }
                let mut corners = corners;
                let mut uv = polygon.vertices.map(|v| [v[3], v[4]]);
                let see_through = fill.solid < 0.92;
                if fill.painted != fill.whole {
                    remap(&mut corners, &mut uv, fill, piece);
                }
                if opposes(&corners, polygon, matrix) {
                    corners.swap(1, 3);
                    uv.swap(1, 3);
                }
                mesh.add(
                    corners,
                    uv.map(|[u, v]| piece.cell.map_uv([u, v])),
                    [0.0, 1.0, 0.0],
                    see_through,
                    0,
                );
            }
        }
    }
    for child in &part.children {
        worn(child, base, poses, piece, mesh);
    }
}

/// The part's matrix under `base`, as the model draws it
/// (`ModelPart.translateAndRotate`).
/// The face's UV rectangle, as `min u, min v, max u, max v`.
fn uv_rect(uv: &[[f32; 2]; 4]) -> [f32; 4] {
    let mut rect = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [u, v] in uv {
        rect[0] = rect[0].min(*u);
        rect[1] = rect[1].min(*v);
        rect[2] = rect[2].max(*u);
        rect[3] = rect[3].max(*v);
    }
    rect
}

/// `ArmorHook.cut`: shrink a face to the painted part of its own rectangle,
/// moving each corner with the UV it moves to.
fn remap(corners: &mut [[f32; 3]; 4], uv: &mut [[f32; 2]; 4], fill: Fill, piece: &Piece<'_>) {
    let whole = fill.whole.map(|v| v as f32);
    let [u0, v0, u1, v1] = uv_rect(uv);
    let (du, dv) = (u1 - u0, v1 - v0);
    if du.abs() < 1e-6 || dv.abs() < 1e-6 {
        return;
    }
    // The corner of the quad each UV pair belongs to, before it moves.
    let source = *corners;
    let across =
        (0..4).find(|&k| (uv[k][1] - uv[0][1]).abs() < 1e-6 && (uv[k][0] - uv[0][0]).abs() >= 1e-6);
    let down =
        (0..4).find(|&k| (uv[k][0] - uv[0][0]).abs() < 1e-6 && (uv[k][1] - uv[0][1]).abs() >= 1e-6);
    let (Some(across), Some(down)) = (across, down) else {
        return;
    };
    let to_u = |texel: usize, size: usize| {
        if texel as f32 == whole[0] {
            u0
        } else if texel as f32 == whole[2] {
            u1
        } else {
            texel as f32 / size as f32
        }
    };
    let to_v = |texel: usize, size: usize| {
        if texel as f32 == whole[1] {
            v0
        } else if texel as f32 == whole[3] {
            v1
        } else {
            texel as f32 / size as f32
        }
    };
    let umid = (u0 + u1) * 0.5;
    let vmid = (v0 + v1) * 0.5;
    for k in 0..4 {
        let u = if uv[k][0] < umid {
            to_u(fill.painted[0], piece.width)
        } else {
            to_u(fill.painted[2], piece.width)
        };
        let v = if uv[k][1] < vmid {
            to_v(fill.painted[1], piece.height)
        } else {
            to_v(fill.painted[3], piece.height)
        };
        let s = (u - u0) / du;
        let t = (v - v0) / dv;
        corners[k] = std::array::from_fn(|axis| {
            source[k][axis]
                + (source[across][axis] - source[k][axis]) * s
                + (source[down][axis] - source[k][axis]) * t
        });
        uv[k] = [u, v];
    }
}

/// Whether the quad's own winding faces away from the polygon's normal.
fn opposes(corners: &[[f32; 3]; 4], polygon: &crate::mobs::Polygon, matrix: Mat4) -> bool {
    let [a, b, _, d] = *corners;
    let ab = glam::Vec3::from_array(b) - glam::Vec3::from_array(a);
    let ad = glam::Vec3::from_array(d) - glam::Vec3::from_array(a);
    let winding = ab.cross(ad);
    let normal = matrix.transform_vector3(glam::Vec3::from_array(polygon.normal));
    winding.dot(normal) < 0.0
}

/// A face the armour does not paint: a cover quad, which the outline cuts out
/// of the silhouette instead of drawing.
fn cover(
    mesh: &mut Mesh,
    mut corners: [[f32; 3]; 4],
    polygon: &crate::mobs::Polygon,
    matrix: Mat4,
) {
    if opposes(&corners, polygon, matrix) {
        corners.swap(1, 3);
    }
    let [a, b, _, d] = corners;
    let normal = (glam::Vec3::from_array(b) - glam::Vec3::from_array(a))
        .cross(glam::Vec3::from_array(d) - glam::Vec3::from_array(a))
        .normalize_or_zero()
        .to_array();
    mesh.add_cover(corners, normal);
}

/// The equipment slots `HumanoidArmorLayer` draws, head to feet, with the
/// model layer each takes.
const WORN: [&str; 4] = ["helmet", "chestplate", "leggings", "boots"];

impl Game<'_> {
    /// Capture and draw Jacaranda's effects for the armour `m` wears
    /// (`ArmorHook.worn`): each piece's model as its own silhouette, with the
    /// style's outline and glow drawn where the armour layer draws.
    pub(in crate::game) fn jacaranda_worn(
        &self,
        m: &crate::mobs::Mob,
        alpha: f32,
        camera: glam::DVec3,
    ) {
        let (Some(batch_cell), Some(images_cell)) = (
            self.jacaranda_batch.as_ref(),
            self.jacaranda_images.as_ref(),
        ) else {
            return;
        };
        let local = self
            .player
            .as_ref()
            .is_some_and(|p| p.entity_id == m.id as i32);
        let (_, poses, _) = crate::mobs::render::posed_body_of(m, alpha, self.res.mob_data());
        let base = crate::mobs::render::base_transform(m, alpha, camera);
        let orientation = self.camera_orientation();
        let forward = (orientation * glam::Vec3::NEG_Z).to_array();
        let up = (orientation * glam::Vec3::Y).to_array();
        let dir = crate::game::jacaranda::config_dir();
        Jacaranda::with(&dir, |j| {
            if !j.config.enabled || !j.config.contexts.armor {
                return;
            }
            let atlas = &self.gui.atlas;
            // The worn pieces copy their textures out of the atlas every draw,
            // so share the one decompressed copy the item draws keep
            // (`HudAtlas::pixels` lz4-decompresses the whole atlas per call).
            if j.atlas_pixels
                .as_ref()
                .is_none_or(|(revision, _)| *revision != atlas.revision)
            {
                j.atlas_pixels = Some((atlas.revision, atlas.pixels().into_owned()));
            }
            j.atlas_pixels_used = true;
            let pixels = j
                .atlas_pixels
                .as_ref()
                .map_or(&[][..], |(_, pixels)| &pixels[..]);
            let mut batch = batch_cell.borrow_mut();
            let mut images = images_cell.borrow_mut();
            for (index, layer) in WORN.into_iter().enumerate() {
                let stack = if local {
                    self.armor[index].as_ref()
                } else {
                    m.extra.slot_stack(horizon_items::equipment::ARMOR[index])
                };
                let (Some(stack), Some(part)) = (stack, self.armor_stand_assets.player.get(layer))
                else {
                    continue;
                };
                let facts = StackFacts::new(stack, self.res.items());
                let Some(look) = j.resolver.look_for(&facts) else {
                    continue;
                };
                if !look.outline.enabled && !look.glow.enabled {
                    continue;
                }
                let Some((asset, names)) = self.worn_layer_names(stack, layer) else {
                    continue;
                };
                let [width, height] = [atlas.width as usize, atlas.height as usize];
                let mut rects = Vec::new();
                for name in &names {
                    let Some(rect) = horizon_client::cit_armor::worn_layer(
                        None,
                        &asset,
                        if layer == "leggings" {
                            "humanoid_leggings"
                        } else {
                            "humanoid"
                        },
                        name,
                        |s| atlas.sprites.get(s),
                    ) else {
                        break;
                    };
                    rects.push(rect);
                }
                if rects.is_empty() {
                    continue;
                }
                // One allocation holds every layer's pixels: the piece's
                // textures borrow slices of it.
                let mut buffer =
                    Vec::with_capacity(rects.iter().map(|r| r.w as usize * r.h as usize * 4).sum());
                let mut spans = Vec::with_capacity(rects.len());
                for rect in &rects {
                    let (w, h) = (rect.w as usize, rect.h as usize);
                    let start = buffer.len();
                    for y in 0..h {
                        let from = ((rect.v0 * height as f32).round() as usize + y) * width * 4
                            + (rect.u0 * width as f32).round() as usize * 4;
                        match pixels.get(from..from + w * 4) {
                            Some(row) => buffer.extend_from_slice(row),
                            None => break,
                        }
                    }
                    spans.push((w, h, start, buffer.len()));
                }
                let textures: Vec<Texture<'_>> = spans
                    .iter()
                    .map(|&(w, h, start, end)| Texture {
                        width: w as u32,
                        height: h as u32,
                        rgba: &buffer[start..end],
                    })
                    .collect();
                let wanted: Vec<&str> = names.iter().map(String::as_str).collect();
                let Some(cell) = skin(&mut j.silhouettes, picture_id(&wanted), &textures) else {
                    continue;
                };
                let mut piece = Piece::new(spans[0].0, spans[0].1, &textures);
                piece.cell = cell;
                let mut mesh = Mesh::default();
                worn(part, base, &poses, &mut piece, &mut mesh);
                if mesh.is_empty() {
                    continue;
                }
                let distance = posed(base, poses.pose(part))
                    .transform_point3(glam::Vec3::ZERO)
                    .length();
                if distance > j.config.performance.outline_distance {
                    continue;
                }
                let near = distance <= j.config.performance.effect_distance;
                let mut frame = j.frame.clone();
                frame.context = crate::game::jacaranda::core::fx::Where::OtherEntity;
                frame.worn = true;
                frame.time = j.time;
                frame.dt = j.dt;
                frame.instance = Some(std::sync::Arc::from(
                    format!("worn|{}|{}", stack.item, part.name).as_str(),
                ));
                frame.view(forward, up);
                frame.distance = distance;
                frame.outline = look.outline.enabled && look.outline.opacity > 0.0;
                frame.glow = near && look.glow.enabled && look.glow.intensity > 0.0;
                frame.halo = false;
                frame.glyphs = false;
                frame.particles = false;
                batch.set_light(super::batch::FULL_BRIGHT, look.outline.emissive);
                // The captured mesh is already in the camera's space.
                batch.set_model(glam::Mat4::IDENTITY);
                batch.set_target(super::batch::Target::World);
                let mut sink = Sink {
                    batch: &mut batch,
                    images: &mut images,
                    source: None,
                };
                item_hook::effects_on_mesh(
                    &mut mesh,
                    &look,
                    &frame,
                    &mut j.fx,
                    &mut j.cache,
                    j.silhouettes.generation(),
                    &mut sink,
                );
            }
        });
    }

    /// The equipment asset and armour layer texture names a worn piece draws
    /// with (`HumanoidArmorLayer.renderArmorPiece`).
    fn worn_layer_names(&self, stack: &ItemStack, layer: &str) -> Option<(String, Vec<String>)> {
        let equippable = horizon_client::item_sync::equippable(stack, self.res.items())?;
        let asset = equippable.asset_id?;
        let kind = if layer == "leggings" {
            "humanoid_leggings"
        } else {
            "humanoid"
        };
        let names = self
            .armor_stand_assets
            .equipment_layers
            .get(&asset)?
            .get(kind)?
            .iter()
            .map(|(texture, _)| texture.clone())
            .collect::<Vec<_>>();
        (!names.is_empty()).then_some((asset, names))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texture(width: u32, height: u32, alpha: &[u8]) -> Vec<u8> {
        alpha.iter().flat_map(|&a| [255, 255, 255, a]).collect()
    }

    #[test]
    fn the_skin_keeps_the_brightest_alpha_of_every_texture() {
        let mut silhouettes = Silhouettes::default();
        let a = texture(2, 2, &[0, 64, 0, 0]);
        let b = texture(4, 4, &[0; 16]);
        let mut b = b;
        // B's second texel is opaque and lands on A's second.
        b[4 * 4 + 3] = 200;
        let textures = [
            Texture {
                width: 2,
                height: 2,
                rgba: &a,
            },
            Texture {
                width: 4,
                height: 4,
                rgba: &b,
            },
        ];
        let cell = skin(&mut silhouettes, PictureId(7), &textures).expect("a 2x2 picture");
        assert!(cell.bounds[1][0] > cell.bounds[0][0]);
        assert!(cell.bounds[1][1] > cell.bounds[0][1]);
        // The same picture identity is the same cell, not a second copy.
        let again = skin(&mut silhouettes, PictureId(7), &textures).expect("still there");
        assert_eq!(cell.bounds, again.bounds);
    }

    #[test]
    fn a_piece_with_no_textures_has_no_picture() {
        let mut silhouettes = Silhouettes::default();
        assert!(skin(&mut silhouettes, PictureId(1), &[]).is_none());
        let empty = texture(0, 0, &[]);
        let zero = [Texture {
            width: 0,
            height: 0,
            rgba: &empty,
        }];
        assert!(skin(&mut silhouettes, PictureId(1), &zero).is_none());
    }

    fn face(cells: [[f32; 5]; 4]) -> crate::mobs::model::Polygon {
        crate::mobs::model::Polygon {
            normal: [0.0, 0.0, 1.0],
            vertices: cells,
            cull_back: false,
        }
    }

    /// A part whose texture paints half its face captures that half, and a part
    /// nothing paints contributes no quads at all.
    #[test]
    fn a_worn_piece_captures_only_what_its_texture_paints() {
        // A 2x2 texture, its left column painted.
        let pixels = vec![
            255, 255, 255, 255, 255, 255, 255, 0, 255, 255, 255, 255, 255, 255, 255, 0,
        ];
        let texture = Texture {
            width: 2,
            height: 2,
            rgba: &pixels,
        };
        let textures = [texture];
        let mut silhouettes = Silhouettes::default();
        let cell = skin(&mut silhouettes, PictureId(11), &textures).expect("a picture");
        let mut piece = Piece::new(2, 2, &textures);
        piece.cell = cell;
        let fill = piece.fill([0.0, 0.0, 1.0, 1.0]);
        assert!((fill.coverage - 0.5).abs() < 1e-6);
        assert_eq!(fill.painted, [0, 0, 1, 2]);

        let painted = crate::mobs::model::Part {
            name: "body".into(),
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: vec![face([
                [0.0, 0.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0, 1.0],
                [0.0, 1.0, 1.0, 1.0, 1.0],
                [0.0, 0.0, 1.0, 1.0, 0.0],
            ])],
            children: Vec::new(),
        };
        let poses = Poses::new(&painted);
        let mut mesh = Mesh::default();
        worn(&painted, Mat4::IDENTITY, &poses, &mut piece, &mut mesh);
        assert_eq!(mesh.count(), 1);

        let bare = crate::mobs::model::Part {
            name: "hat".into(),
            pose: painted.pose,
            polygons: vec![face([
                [0.0, 0.0, 1.0, 0.5, 0.5],
                [0.0, 1.0, 1.0, 0.5, 1.0],
                [0.0, 1.0, 2.0, 1.0, 1.0],
                [0.0, 0.0, 2.0, 1.0, 0.5],
            ])],
            children: Vec::new(),
        };
        let poses = Poses::new(&bare);
        let mut none = Mesh::default();
        worn(&bare, Mat4::IDENTITY, &poses, &mut piece, &mut none);
        assert!(none.is_empty());
    }

    #[test]
    fn the_picture_identity_separates_different_texture_sets() {
        assert_eq!(
            picture_id(&["a:armor/a", "a:armor/b"]),
            picture_id(&["a:armor/a", "a:armor/b"])
        );
        assert_ne!(picture_id(&["ab", "c"]), picture_id(&["a", "bc"]));
    }
}
