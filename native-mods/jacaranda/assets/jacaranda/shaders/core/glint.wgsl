// Jacaranda 1.0.7 glint.vsh / glint.fsh: an additive, depth-equal glint.
@vertex
fn vs_glint(v: Vertex) -> Fragment {
    var out = base_vertex(v);
    out.uv = out.glint_uv;
    return out;
}

@fragment
fn fs_glint(in: Fragment) -> @location(0) vec4<f32> {
    let color = textureSample(image, image_sampler, in.uv) * draw.color;
    if color.a < 0.1 {
        discard;
    }
    let fade = (1.0 - fog_amount(in.distance)) * draw.effect.w;
    return frame_color(color.rgb * in.color.rgb * fade, color.a);
}
