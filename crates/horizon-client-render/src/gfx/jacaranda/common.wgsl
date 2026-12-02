// Shared vertex format and draw inputs for the four Jacaranda shaders.
// Positions may be retained in model space; fog uses camera-relative positions.
struct Draw {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    texture_matrix: mat4x4<f32>,
    fog_limits: vec4<f32>,
    fog_color: vec4<f32>,
    color: vec4<f32>,
    // Band center, band scale, alpha cutout threshold, glint strength.
    effect: vec4<f32>,
    // Feature bits, packed lightmap coordinates, reserved, reserved.
    state: vec4<u32>,
}

@group(0) @binding(0) var<uniform> draw: Draw;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
@group(1) @binding(2) var lightmap: texture_2d<f32>;
@group(1) @binding(3) var glint_image: texture_2d<f32>;
@group(1) @binding(4) var glint_sampler: sampler;

const LIT: u32 = 1u;
const ADDED_LIGHT: u32 = 2u;
const PREMULTIPLIED: u32 = 4u;
const GLINT: u32 = 8u;
const BAND: u32 = 16u;
const FRAME_LINEAR: u32 = 32u;

struct Vertex {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) band: f32,
    @location(4) foil_uv: vec2<f32>,
}

struct Fragment {
    @builtin(position) @invariant pos: vec4<f32>,
    @location(0) distance: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) band: f32,
    @location(4) glint_uv: vec2<f32>,
}

fn feature(mask: u32) -> bool {
    return (draw.state.x & mask) != 0u;
}

fn vertex_color(color: vec4<f32>) -> vec4<f32> {
    if feature(LIT) {
        // Vanilla's packed light coordinates: block light in bits 0..8, sky light
        // in 16..24, each 0..240, so a 16x16 lightmap texel is that over 16.
        let light = draw.state.y;
        let xy = vec2<i32>(i32((light >> 4u) & 15u), i32((light >> 20u) & 15u));
        return color * textureLoad(lightmap, xy, 0);
    }
    return color;
}

fn base_vertex(v: Vertex) -> Fragment {
    let at = draw.model * vec4<f32>(v.pos, 1.0);
    let cylindrical = max(length(at.xz), abs(at.y));
    return Fragment(draw.view_proj * at, vec2<f32>(length(at.xyz), cylindrical), v.color,
                    v.uv, v.band, (draw.texture_matrix * vec4<f32>(v.foil_uv, 0.0, 1.0)).xy);
}

fn fog_ramp(d: f32, start: f32, end: f32) -> f32 {
    if d <= start {
        return 0.0;
    }
    if d >= end {
        return 1.0;
    }
    return (d - start) / (end - start);
}

fn fog_amount(d: vec2<f32>) -> f32 {
    let f = draw.fog_limits;
    return max(fog_ramp(d.x, f.x, f.y), fog_ramp(d.y, f.z, f.w));
}

fn whiten(rgb: vec3<f32>, coord: f32) -> vec3<f32> {
    let k = max(0.0, 1.0 - 2.0 * abs(coord));
    return rgb + (vec3<f32>(1.0) - rgb) * (0.75 * k * k);
}

fn frame_color(rgb: vec3<f32>, alpha: f32) -> vec4<f32> {
    if feature(FRAME_LINEAR) {
        return vec4<f32>(pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(2.2)), alpha);
    }
    return vec4<f32>(rgb, alpha);
}
