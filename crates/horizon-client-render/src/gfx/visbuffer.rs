//! A visibility buffer for solid terrain, opt-in with `HORIZON_VISBUFFER=1` (read once, at
//! startup): pass 1 rasterises the solid flat draws (near sections and far tiles, phase 1 and,
//! with occlusion culling, phase 2) writing only depth and the ID of the quad each pixel shows
//! (`visbuffer.wgsl`'s `vis_id`: arena page and quad); cutout and fading
//! quads keep their alpha test and dither there, the rest never discard. Pass 2 is one
//! full-screen draw with up to `PAGE_SLOTS` arena pages bound at once (more pages, more draws)
//! that reads the quad back from its page and its section's origin (through a copy of every
//! drawn page's block table in one buffer), and runs terrain.wgsl's
//! vertex work and solid shading once per pixel with analytic screen gradients. Every solid
//! pixel is shaded once, however many quads were drawn over it and however small they are.
//! A draw per page instead made each GPU thread group run the shading once for every page
//! among its pixels, with most lanes idle: the pages' sections lie all over the screen.
//!
//! It runs only in frames drawn flat (`flat`: Metal past `flat::MIN_SECTIONS`, or
//! `HORIZON_FLAT_DRAWS=1`) and falls back to the normal solid passes in frames with a shader
//! pack drawing terrain, one of Horizon's own packs with a material stage or a shadow pass, a
//! pack's surface target, and on the title screen. The water mirror's own pass stays as it is.
use super::arena::Arena;
use super::flat::Flat;
use super::pack_timing::PassTiming;

/// Arena pages one resolve draw reads (`visbuffer.wgsl`'s `vis_page_0`...).
pub const PAGE_SLOTS: u32 = 16;
/// Arena pages an ID names (`visbuffer.wgsl`'s `vis_id`): frames with more draw without it.
pub const MAX_PAGES: u32 = 64;
/// The resolve binds that many pages, the block tables and the origins by section id.
const STORAGE_BUFFERS: u32 = PAGE_SLOTS + 2;
const IDS: horizon_vk::TextureFormat = horizon_vk::TextureFormat::R32Uint;

/// Whether the visibility buffer is asked for, and the device binds storage buffers enough.
pub fn wanted(device: &horizon_vk::Device) -> bool {
    std::env::var("HORIZON_VISBUFFER").as_deref() == Ok("1")
        && device.limits().max_storage_buffers_per_shader_stage >= STORAGE_BUFFERS
}

pub struct Visbuffer {
    /// Pass 1 over the quads `fs_opaque` draws (no discard) and the rest.
    opaque: horizon_vk::RenderPipeline,
    cutout: horizon_vk::RenderPipeline,
    resolve: horizon_vk::RenderPipeline,
    /// Pass 2's group 1: the block tables (binding 0), the origins by section id (1),
    /// `PAGE_SLOTS` pages' vertices (from 2), the IDs (after them).
    page_layout: horizon_vk::BindGroupLayout,
    /// Every page's block table, page after page (`Flat::blocks_per_page` entries each),
    /// copied each frame from the drawn pages' own, and its size in pages.
    blocks: Option<(horizon_vk::Buffer, u32)>,
    blocks_per_page: u64,
    /// The IDs, the size of the world's depth.
    ids: Option<(horizon_vk::TextureView, [u32; 2])>,
}

impl Visbuffer {
    /// `terrain_layout`: terrain.wgsl's group 0; `flat_layout`: the flat draws' group 1;
    /// `color`: the world pass's colour format; `constants`: the sprite arrays' pipeline
    /// constants.
    pub fn new(
        device: &horizon_vk::Device,
        terrain_layout: &horizon_vk::BindGroupLayout,
        flat: &Flat,
        (color, linear): (horizon_vk::TextureFormat, bool),
        constants: &[(&str, f64)],
    ) -> Self {
        let flat_layout = &flat.draw_layout;
        let blocks_per_page = flat.blocks_per_page();
        let resolve_constants: Vec<(&str, f64)> = constants
            .iter()
            .copied()
            .chain([("VIS_BLOCKS_PER_PAGE", blocks_per_page as f64)])
            .chain(super::linear_blend::frame_constants(color, linear))
            .collect();
        let module = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
            label: Some("Horizon visibility buffer"),
            source: horizon_vk::ShaderSource::Wgsl(
                (super::terrain_shader() + include_str!("../visbuffer.wgsl")).into(),
            ),
        });
        let fragment = horizon_vk::ShaderStages::FRAGMENT;
        let storage = |binding| horizon_vk::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty: horizon_vk::BindingType::Buffer {
                ty: horizon_vk::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let entries: Vec<_> = (0..2 + PAGE_SLOTS)
            .map(storage)
            .chain([horizon_vk::BindGroupLayoutEntry {
                binding: 2 + PAGE_SLOTS,
                visibility: fragment,
                ty: horizon_vk::BindingType::Texture {
                    sample_type: horizon_vk::TextureSampleType::Uint,
                    view_dimension: horizon_vk::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }])
            .collect();
        let page_layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Visibility buffer pages"),
            entries: &entries,
        });
        let id_layout = device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
            label: Some("Visibility buffer IDs"),
            bind_group_layouts: &[Some(terrain_layout), Some(flat_layout)],
            ..Default::default()
        });
        let resolve_layout = device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
            label: Some("Visibility buffer resolve"),
            bind_group_layouts: &[Some(terrain_layout), Some(&page_layout)],
            ..Default::default()
        });
        let ids = |label: &'static str, vertex: &'static str, fragment: &'static str| {
            device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&id_layout),
                vertex: horizon_vk::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    // `section_corner` reads the arena page (`flat::ARENA_BINDING`).
                    buffers: &[],
                },
                primitive: horizon_vk::PrimitiveState {
                    topology: horizon_vk::PrimitiveTopology::TriangleList,
                    cull_mode: Some(horizon_vk::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(horizon_vk::DepthStencilState {
                    format: horizon_vk::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(horizon_vk::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(horizon_vk::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: horizon_vk::PipelineCompilationOptions {
                        constants,
                        ..Default::default()
                    },
                    targets: &[Some(horizon_vk::ColorTargetState {
                        format: IDS,
                        blend: None,
                        write_mask: horizon_vk::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let opaque = ids("Visibility buffer opaque", "vs_vis_opaque", "fs_vis_id");
        let cutout = ids("Visibility buffer cutout", "vs_vis_cutout", "fs_vis_cutout");
        let resolve = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
            label: Some("Visibility buffer resolve"),
            layout: Some(&resolve_layout),
            vertex: horizon_vk::VertexState {
                module: &module,
                entry_point: Some("vs_vis_resolve"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(horizon_vk::FragmentState {
                module: &module,
                entry_point: Some("fs_vis_resolve"),
                compilation_options: horizon_vk::PipelineCompilationOptions {
                    constants: &resolve_constants,
                    ..Default::default()
                },
                targets: &[Some(horizon_vk::ColorTargetState {
                    format: color,
                    blend: None,
                    write_mask: horizon_vk::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            opaque,
            cutout,
            resolve,
            page_layout,
            blocks: None,
            blocks_per_page,
            ids: None,
        }
    }

    /// Makes the IDs the world depth's `size`, and the block tables hold the pages `flat`
    /// draws this frame.
    pub fn fit(&mut self, device: &horizon_vk::Device, size: [u32; 2], flat: &Flat) {
        let pages = flat.calls[..flat.solid_calls]
            .iter()
            .map(|c| c.page + 1)
            .max()
            .unwrap_or(1);
        if self.blocks.as_ref().is_none_or(|(_, n)| *n < pages) {
            let pages = pages.next_power_of_two();
            let buffer = device.create_buffer(&horizon_vk::BufferDescriptor {
                label: Some("Visibility buffer block tables"),
                size: u64::from(pages) * self.blocks_per_page * 4,
                usage: horizon_vk::BufferUsages::STORAGE | horizon_vk::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.blocks = Some((buffer, pages));
        }
        if self.ids.as_ref().is_some_and(|(_, s)| *s == size) {
            return;
        }
        let texture = device.create_texture(&horizon_vk::TextureDescriptor {
            label: Some("Visibility buffer IDs"),
            size: horizon_vk::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: horizon_vk::TextureDimension::D2,
            format: IDS,
            usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT
                | horizon_vk::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        self.ids = Some((texture.create_view(&Default::default()), size));
    }

    /// Pass 1's render pass over the world's `depth`: the IDs cleared (`clear`, phase 1) or
    /// kept (phase 2 of occlusion culling).
    pub fn id_pass<'e>(
        &self,
        encoder: &'e mut horizon_vk::CommandEncoder,
        depth: &horizon_vk::TextureView,
        clear: bool,
        mut timing: Option<&mut PassTiming>,
    ) -> super::pack_timing::CountedPass<'e> {
        let (ids, _) = self.ids.as_ref().expect("fitted before the world pass");
        let name = if clear {
            "Visibility IDs"
        } else {
            "Visibility IDs after culling"
        };
        let pass = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            label: Some("Horizon visibility buffer"),
            timestamp_writes: timing.as_deref_mut().and_then(|t| t.writes(name)),
            color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                view: ids,
                resolve_target: None,
                depth_slice: None,
                ops: horizon_vk::Operations {
                    load: if clear {
                        horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT)
                    } else {
                        horizon_vk::LoadOp::Load
                    },
                    store: horizon_vk::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(horizon_vk::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Load,
                    store: horizon_vk::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        super::pack_timing::counted(timing, pass, super::pixel_count(depth), name)
    }

    /// Phase 1's solid calls into the IDs, as the normal passes draw them: the opaque
    /// pipeline over `calls[..pass_calls[0]]`, the cutout one over
    /// `calls[pass_calls[1]..phase1_calls]` (each leaves out the other's quads).
    pub fn draw_ids<'a>(
        &self,
        pass: &mut horizon_vk::RenderPass<'_>,
        flat: &Flat,
        vertices: impl Fn(u32) -> horizon_vk::BufferSlice<'a> + Copy,
    ) {
        let [opaque, cutout, _] = flat.pass_calls;
        pass.set_pipeline(&self.opaque);
        flat.draw_paged(pass, &flat.calls[..opaque], vertices);
        pass.set_pipeline(&self.cutout);
        flat.draw_paged(pass, &flat.calls[cutout..flat.phase1_calls], vertices);
    }

    /// Phase 2's calls as `Flat::flatten_phase2` left them (their first instance is their
    /// page: `Flat::page_instances`), through both pipelines.
    pub fn draw_ids_phase2<'a>(
        &self,
        pass: &mut horizon_vk::RenderPass<'_>,
        flat: &Flat,
        vertices: impl Fn(u32) -> horizon_vk::BufferSlice<'a> + Copy,
    ) {
        // Phase 2 lists each section's opaque runs first, its cutout runs after.
        let split = flat.pass_calls[2] - flat.phase1_calls;
        let total = flat.solid_calls - flat.phase1_calls;
        pass.set_pipeline(&self.opaque);
        flat.draw_phase2(pass, 0..split, vertices);
        pass.set_pipeline(&self.cutout);
        flat.draw_phase2(pass, split..total, vertices);
    }

    /// Bytes of its block tables and IDs.
    pub fn bytes(&self) -> u64 {
        let blocks = self.blocks.as_ref().map_or(0, |(b, _)| b.size());
        let ids = self
            .ids
            .as_ref()
            .map_or(0, |(_, [w, h])| u64::from(*w) * u64::from(*h) * 4);
        blocks + ids
    }

    /// Pass 2: shades the solid terrain the IDs show into `target`, the world's colour,
    /// over the sky drawn before. `terrain`: terrain.wgsl's group 0.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve(
        &self,
        device: &horizon_vk::Device,
        encoder: &mut horizon_vk::CommandEncoder,
        target: &horizon_vk::TextureView,
        terrain: &horizon_vk::BindGroup,
        flat: &Flat,
        arena: &Arena,
        timing: Option<&mut PassTiming>,
    ) {
        let (Some((ids, _)), Some((blocks, _))) = (&self.ids, &self.blocks) else {
            return;
        };
        let mut pages: Vec<u32> = flat.calls[..flat.solid_calls]
            .iter()
            .map(|c| c.page)
            .collect();
        pages.sort_unstable();
        pages.dedup();
        let Some(&any) = pages.first() else {
            return;
        };
        let table = self.blocks_per_page * 4;
        for &page in &pages {
            if let Some(from) = flat.block_table(page) {
                encoder.copy_buffer_to_buffer(from, 0, blocks, u64::from(page) * table, table);
            }
        }
        // Pages in groups of `PAGE_SLOTS` by number: a page's slot is its number's remainder.
        // Slots no drawn page fills take one that is, which no pixel's ID names.
        let mut chunks: Vec<u32> = pages.iter().map(|p| p / PAGE_SLOTS).collect();
        chunks.dedup();
        let groups: Vec<(u32, horizon_vk::BindGroup)> = chunks
            .into_iter()
            .map(|chunk| {
                let mut entries = vec![
                    horizon_vk::BindGroupEntry {
                        binding: 0,
                        resource: blocks.as_entire_binding(),
                    },
                    horizon_vk::BindGroupEntry {
                        binding: 1,
                        resource: flat.origins().as_entire_binding(),
                    },
                ];
                entries.extend((0..PAGE_SLOTS).map(|slot| {
                    let page = chunk * PAGE_SLOTS + slot;
                    let page = if pages.binary_search(&page).is_ok() {
                        page
                    } else {
                        any
                    };
                    horizon_vk::BindGroupEntry {
                        binding: 2 + slot,
                        resource: arena.buffer(page).as_entire_binding(),
                    }
                }));
                entries.push(horizon_vk::BindGroupEntry {
                    binding: 2 + PAGE_SLOTS,
                    resource: horizon_vk::BindingResource::TextureView(ids),
                });
                let group = device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                    label: Some("Visibility buffer pages"),
                    layout: &self.page_layout,
                    entries: &entries,
                });
                (chunk, group)
            })
            .collect();
        let mut pass = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            label: Some("Horizon visibility buffer resolve"),
            timestamp_writes: timing.and_then(|t| t.writes("Visibility resolve")),
            color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Load,
                    store: horizon_vk::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            ..Default::default()
        });
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, terrain, &[]);
        // The group of pages goes as the instance: each draw shades the pixels whose quad is
        // in one of its pages (one draw, up to `PAGE_SLOTS` pages).
        for (chunk, group) in &groups {
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, *chunk..*chunk + 1);
        }
    }
}
