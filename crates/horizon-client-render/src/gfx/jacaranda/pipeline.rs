//! Jacaranda's four shaders and the pipeline state each material draws with.

use std::num::NonZeroU64;

use super::super::reuse;

use super::render::View;
use super::{Draw, Material, Vertex};
use horizon_vk::{BlendFactor as Factor, CompareFunction as Compare, TextureFormat};

const COMMON: &str = include_str!("common.wgsl");
macro_rules! shader {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../native-mods/jacaranda/assets/jacaranda/shaders/core/",
            $name,
            ".wgsl"
        ))
    };
}
const EFFECT_WGSL: &str = shader!("effect");
const GLINT_WGSL: &str = shader!("glint");
const GUI_OUTLINE_WGSL: &str = shader!("gui_outline");
const SHIMMER_WGSL: &str = shader!("shimmer");
const SHADERS: [&str; 4] = [EFFECT_WGSL, GLINT_WGSL, GUI_OUTLINE_WGSL, SHIMMER_WGSL];

/// The depth buffer a draw tests against.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Depth {
    /// The world pass's reversed depth: nearer is greater.
    Reversed,
    /// The hand and HUD passes: nearer is smaller.
    Forward,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Key {
    pub material: Material,
    /// The depth buffer the pass draws against; `None` for the HUD's draws,
    /// whose pass has no depth attachment and whose items write no depth.
    pub depth: Option<Depth>,
    pub format: TextureFormat,
    pub coverage: bool,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Uniform {
    view_proj: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
    texture_matrix: [[f32; 4]; 4],
    fog_limits: [f32; 4],
    fog_color: [f32; 4],
    color: [f32; 4],
    effect: [f32; 4],
    state: [u32; 4],
}

/// `common.wgsl`'s feature bits, which must stay in step with it.
const LIT: u32 = 1;
const ADDED_LIGHT: u32 = 2;
const PREMULTIPLIED: u32 = 4;
const GLINT: u32 = 8;
const BAND: u32 = 16;
const FRAME_LINEAR: u32 = 32;

impl Uniform {
    pub fn new(draw: Draw, view: View) -> Self {
        let Draw {
            material,
            light,
            foil,
            band,
            ..
        } = draw;
        let bits = (u32::from(light.is_some()) * LIT)
            | (u32::from(material.additive() && !material.projected()) * ADDED_LIGHT)
            | (u32::from(material == Material::Premultiplied) * PREMULTIPLIED)
            | (u32::from(foil.is_some() && material != Material::Glint) * GLINT)
            | (u32::from(band.is_some()) * BAND)
            | (u32::from(view.linear) * FRAME_LINEAR);
        let [center, scale] = band.unwrap_or([0.0; 2]);
        Self {
            view_proj: view.projection.to_cols_array_2d(),
            model: draw.model.to_cols_array_2d(),
            texture_matrix: foil
                .map_or(glam::Mat4::IDENTITY, |f| f.transform)
                .to_cols_array_2d(),
            // A projected pass darkens what it lands on and never fogs: `LightPass`
            // draws without one.
            fog_limits: if material.projected() {
                [f32::MAX; 4]
            } else {
                view.fog
            },
            fog_color: view.fog_color,
            color: draw.color,
            effect: [
                center,
                scale,
                material.cutout(),
                foil.map_or(0.0, |f| f.strength),
            ],
            state: [bits, light.unwrap_or_default(), 0, 0],
        }
    }
}

impl Material {
    fn projected(self) -> bool {
        matches!(self, Self::LightBrighten | Self::LightFill)
    }

    fn additive(self) -> bool {
        matches!(
            self,
            Self::Add
                | Self::AddCulled
                | Self::Premultiplied
                | Self::Glint
                | Self::Shimmer
                | Self::LightBrighten
                | Self::LightFill
        )
    }

    /// `ALPHA_CUTOUT`'s threshold in `Materials`.
    fn cutout(self) -> f32 {
        match self {
            Self::Cutout | Self::BodyTranslucent | Self::Outline | Self::GuiOutline => 0.1,
            _ => 0.0,
        }
    }

    pub fn write_depth(self) -> bool {
        matches!(self, Self::Cutout | Self::BodyTranslucent | Self::Outline)
    }

    fn cull(self) -> Option<horizon_vk::Face> {
        matches!(
            self,
            Self::AddCulled | Self::Shimmer | Self::LightBrighten | Self::LightFill
        )
        .then_some(horizon_vk::Face::Back)
    }

    fn compare(self, depth: Depth) -> Compare {
        match (self, depth) {
            // `Glints`' and `Materials::shimmer`'s depth-equal state.
            (Self::Glint | Self::Shimmer, _) => Compare::Equal,
            (_, Depth::Reversed) => Compare::GreaterEqual,
            (_, Depth::Forward) => Compare::LessEqual,
        }
    }

    fn blend(self) -> Option<horizon_vk::BlendState> {
        let over = |src_factor, dst_factor| horizon_vk::BlendComponent {
            src_factor,
            dst_factor,
            operation: horizon_vk::BlendOperation::Add,
        };
        Some(match self {
            // `ColorTargetState.DEFAULT` is alpha blending, and the cutout passes are opaque.
            Self::Cutout | Self::Outline => return None,
            Self::BodyTranslucent | Self::Edge | Self::Painted | Self::GuiOutline => {
                horizon_vk::BlendState::ALPHA_BLENDING
            }
            // `BlendFunction.GLINT`.
            Self::Glint => horizon_vk::BlendState {
                color: over(Factor::Src, Factor::One),
                alpha: over(Factor::Zero, Factor::One),
            },
            // `ADD_PREMULTIPLIED` (`shimmer`), `ADD_LIGHT` (glow, trails, particles).
            Self::Shimmer | Self::Premultiplied => horizon_vk::BlendState {
                color: over(Factor::One, Factor::One),
                alpha: over(Factor::One, Factor::One),
            },
            _ => horizon_vk::BlendState {
                color: over(
                    if self == Self::LightBrighten {
                        // `DST_COLOR, ONE`: the destination is darkened by what lands on it.
                        Factor::Dst
                    } else {
                        Factor::SrcAlpha
                    },
                    Factor::One,
                ),
                // The two projected passes leave the destination's alpha alone.
                alpha: over(
                    if self.projected() {
                        Factor::Zero
                    } else {
                        Factor::One
                    },
                    Factor::One,
                ),
            },
        })
    }

    fn shader(self) -> (usize, &'static str, &'static str) {
        match self {
            Self::Glint => (1, "vs_glint", "fs_glint"),
            Self::GuiOutline => (2, "vs_gui_outline", "fs_gui_outline"),
            Self::Shimmer => (3, "vs_shimmer", "fs_shimmer"),
            _ => (0, "vs_effect", "fs_effect"),
        }
    }
}

pub(super) struct Pipelines {
    pub uniforms: horizon_vk::BindGroupLayout,
    pub images: horizon_vk::BindGroupLayout,
    layout: horizon_vk::PipelineLayout,
    shaders: [horizon_vk::ShaderModule; 4],
}

impl Pipelines {
    pub fn new(kept: &reuse::On<'_>) -> Self {
        use horizon_vk::{BindingType as Binding, ShaderStages as Visibility};
        let uniforms = kept.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Jacaranda draws"),
            entries: &[horizon_vk::BindGroupLayoutEntry {
                binding: 0,
                visibility: Visibility::VERTEX_FRAGMENT,
                ty: Binding::Buffer {
                    ty: horizon_vk::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(size_of::<Uniform>() as u64),
                },
                count: None,
            }],
        });
        let texture = Binding::Texture {
            sample_type: horizon_vk::TextureSampleType::Float { filterable: true },
            view_dimension: horizon_vk::TextureViewDimension::D2,
            multisampled: false,
        };
        let entry = |binding, visibility, ty| horizon_vk::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let images = kept.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Jacaranda images"),
            entries: &[
                entry(0, Visibility::FRAGMENT, texture),
                entry(
                    1,
                    Visibility::FRAGMENT,
                    Binding::Sampler(horizon_vk::SamplerBindingType::Filtering),
                ),
                entry(2, Visibility::VERTEX_FRAGMENT, texture),
                entry(3, Visibility::FRAGMENT, texture),
                entry(
                    4,
                    Visibility::FRAGMENT,
                    Binding::Sampler(horizon_vk::SamplerBindingType::Filtering),
                ),
            ],
        });
        Self {
            shaders: SHADERS.map(|body| {
                kept.create_shader_module(horizon_vk::ShaderModuleDescriptor {
                    label: Some("Jacaranda"),
                    source: horizon_vk::ShaderSource::Wgsl((COMMON.to_owned() + body).into()),
                })
            }),
            layout: kept.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
                label: Some("Jacaranda"),
                bind_group_layouts: &[Some(&uniforms), Some(&images)],
                ..Default::default()
            }),
            images,
            uniforms,
        }
    }

    pub fn make(
        &self,
        device: &horizon_vk::Device,
        kept: &reuse::On<'_>,
        key: Key,
    ) -> horizon_vk::RenderPipeline {
        let material = key.material;
        let (shader, vs, fs) = material.shader();
        let module = &self.shaders[shader];
        let attributes = horizon_vk::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x2, 3 => Float32, 4 => Float32x2];
        let desc = horizon_vk::RenderPipelineDescriptor {
            label: Some("Jacaranda"),
            layout: Some(&self.layout),
            vertex: horizon_vk::VertexState {
                module,
                entry_point: Some(vs),
                compilation_options: Default::default(),
                buffers: &[Some(horizon_vk::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: horizon_vk::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            fragment: Some(horizon_vk::FragmentState {
                module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(horizon_vk::ColorTargetState {
                    format: key.format,
                    blend: material.blend(),
                    write_mask: horizon_vk::ColorWrites::ALL,
                })],
            }),
            primitive: horizon_vk::PrimitiveState {
                cull_mode: material.cull(),
                ..Default::default()
            },
            depth_stencil: key.depth.map(|depth| horizon_vk::DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(material.write_depth()),
                depth_compare: Some(material.compare(depth)),
                stencil: Default::default(),
                // `LightPass`'s `DepthStencilState(_, false, 1.0, 1.0)`.
                bias: if material.projected() {
                    horizon_vk::DepthBiasState {
                        constant: 1,
                        slope_scale: 1.0,
                        clamp: 0.0,
                    }
                } else {
                    Default::default()
                },
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        };
        if key.coverage {
            let source =
                horizon_vk::ShaderSource::Wgsl((COMMON.to_owned() + SHADERS[shader]).into());
            super::super::hud_coverage::pipeline(device, &desc, source)
                .expect("Jacaranda HUD coverage output")
        } else {
            kept.create_render_pipeline(&desc)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(depth: Depth, linear: bool) -> View {
        View::clear(glam::Mat4::IDENTITY, depth, linear)
    }

    fn draw(material: Material) -> Draw {
        Draw {
            material,
            ..Default::default()
        }
    }

    #[test]
    fn each_shader_validates_with_the_shared_draw_inputs() {
        for body in SHADERS {
            let source = COMMON.to_owned() + body;
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        }
    }

    /// The bits `common.wgsl` reads, and nothing else set: a lit, fogged, textured body.
    #[test]
    fn uniform_sets_only_the_feature_bits_the_shaders_read() {
        let plain = Uniform::new(draw(Material::Cutout), view(Depth::Reversed, false));
        assert_eq!(plain.state[0], 0);
        assert_eq!(plain.fog_limits, [f32::MAX; 4]);

        let mut lit = draw(Material::Cutout);
        lit.light = Some(0x00f0_00f0);
        let lit = Uniform::new(
            lit,
            view(Depth::Reversed, false).with_fog([1.0, 2.0, 3.0, 4.0]),
        );
        assert_eq!(lit.state[0] & (LIT | ADDED_LIGHT), LIT);
        assert_eq!(lit.state[1], 0x00f0_00f0);
        assert_eq!(lit.fog_limits, [1.0, 2.0, 3.0, 4.0]);

        let additive = Uniform::new(draw(Material::Add), view(Depth::Reversed, true));
        assert_eq!(additive.state[0] & ADDED_LIGHT, ADDED_LIGHT);
        assert_eq!(additive.state[0] & FRAME_LINEAR, FRAME_LINEAR);

        let premultiplied =
            Uniform::new(draw(Material::Premultiplied), view(Depth::Reversed, false));
        assert_eq!(
            premultiplied.state[0] & (ADDED_LIGHT | PREMULTIPLIED),
            ADDED_LIGHT | PREMULTIPLIED
        );

        let mut foil = draw(Material::Cutout);
        foil.foil = Some(super::super::Foil {
            image: super::super::Image::White,
            transform: glam::Mat4::IDENTITY,
            strength: 0.5,
        });
        let foil = Uniform::new(foil, view(Depth::Reversed, false));
        assert_eq!(foil.state[0] & GLINT, GLINT);
        assert_eq!(foil.effect[3], 0.5);

        let mut band = draw(Material::Edge);
        band.band = Some([0.25, 0.5]);
        let band = Uniform::new(band, view(Depth::Reversed, false));
        assert_eq!(band.state[0] & BAND, BAND);
        assert_eq!(band.effect[..2], [0.25, 0.5]);
    }

    /// `LightPass`'s projected passes never fog and are lifted off the surface they
    /// darken; every other material keeps the frame's fog.
    #[test]
    fn projected_materials_disable_fog_and_take_a_depth_bias() {
        for material in [Material::LightBrighten, Material::LightFill] {
            let uniform = Uniform::new(
                draw(material),
                view(Depth::Reversed, false).with_fog([1.0; 4]),
            );
            assert_eq!(uniform.fog_limits, [f32::MAX; 4]);
            // `fog_color`'s alpha still scales `ADDED_LIGHT`'s fog, as the sensor pass sets it.
            assert!(material.projected());
            assert!(material.cull().is_some());
            assert!(!material.write_depth());
        }
        assert!(Material::Cutout.write_depth());
        assert!(Material::BodyTranslucent.write_depth());
        assert!(!Material::Edge.write_depth());
    }

    /// `Glints` and `Materials::shimmer` test equal against the depth they were drawn at;
    /// the world is reversed and the hand and HUD are not.
    #[test]
    fn materials_compare_against_the_depth_buffer_of_their_pass() {
        assert_eq!(
            Material::Cutout.compare(Depth::Reversed),
            Compare::GreaterEqual
        );
        assert_eq!(Material::Cutout.compare(Depth::Forward), Compare::LessEqual);
        assert_eq!(Material::Glint.compare(Depth::Forward), Compare::Equal);
        assert_eq!(Material::Shimmer.compare(Depth::Reversed), Compare::Equal);
        assert_eq!(Material::GuiOutline.cull(), None);
        assert_eq!(Material::Glint.cull(), None);
        assert_eq!(Material::Painted.cull(), None);
    }

    /// `BlendFunction`'s factors, including the destination alpha each pass leaves.
    #[test]
    fn materials_blend_as_their_vanilla_blend_functions_do() {
        let component = |blend: horizon_vk::BlendState| {
            let c = blend.color;
            let a = blend.alpha;
            ((c.src_factor, c.dst_factor), (a.src_factor, a.dst_factor))
        };
        assert_eq!(Material::Cutout.blend(), None);
        assert_eq!(Material::Outline.blend(), None);
        assert_eq!(
            component(Material::BodyTranslucent.blend().unwrap()),
            (
                (Factor::SrcAlpha, Factor::OneMinusSrcAlpha),
                (Factor::One, Factor::OneMinusSrcAlpha)
            )
        );
        // `BlendFunction.GLINT`: `SRC_COLOR, ONE, ZERO, ONE`.
        assert_eq!(
            component(Material::Glint.blend().unwrap()),
            ((Factor::Src, Factor::One), (Factor::Zero, Factor::One))
        );
        // `ADD_LIGHT`: `SRC_ALPHA, ONE, ONE, ONE`.
        assert_eq!(
            component(Material::Add.blend().unwrap()),
            ((Factor::SrcAlpha, Factor::One), (Factor::One, Factor::One))
        );
        // `ADD_PREMULTIPLIED`: `ONE, ONE, ONE, ONE`.
        assert_eq!(
            component(Material::Shimmer.blend().unwrap()),
            ((Factor::One, Factor::One), (Factor::One, Factor::One))
        );
        // `LightPass`'s `brighten`: `DST_COLOR, ONE, ZERO, ONE`.
        assert_eq!(
            component(Material::LightBrighten.blend().unwrap()),
            ((Factor::Dst, Factor::One), (Factor::Zero, Factor::One))
        );
        // `LightPass`'s `fill`: `SRC_ALPHA, ONE, ZERO, ONE`.
        assert_eq!(
            component(Material::LightFill.blend().unwrap()),
            ((Factor::SrcAlpha, Factor::One), (Factor::Zero, Factor::One))
        );
    }
}
