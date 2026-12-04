// Spatial GUI 3D world-space screen & gizmo shader (gfx/spatial_gui.rs).

struct Globals {
    view_proj: mat4x4<f32>,
    textured: u32,
    _pad: vec3<u32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var screen_tex: texture_2d<f32>;
@group(0) @binding(2) var screen_sampler: sampler;

struct VertOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
) -> VertOut {
    var out: VertOut;
    out.clip = globals.view_proj * vec4(pos, 1.0);
    out.uv = uv;
    out.color = color;
    return out;
}

@fragment
fn fs_main(in: VertOut) -> @location(0) vec4<f32> {
    var base = in.color;
    if globals.textured != 0u {
        base = textureSample(screen_tex, screen_sampler, in.uv) * in.color;
    }
    if base.a <= 0.001 {
        discard;
    }
    return frame_stored(base);
}
