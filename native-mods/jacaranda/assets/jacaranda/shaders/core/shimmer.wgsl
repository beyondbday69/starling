// Jacaranda 1.0.7 shimmer.vsh / shimmer.fsh: moving band on retained outline depth.
@vertex
fn vs_shimmer(v: Vertex) -> Fragment {
    var out = base_vertex(v);
    out.uv = vec2<f32>((v.uv.x - draw.effect.x) * draw.effect.y + 0.5, 0.5);
    return out;
}

@fragment
fn fs_shimmer(in: Fragment) -> @location(0) vec4<f32> {
    let band = textureSample(image, image_sampler, in.uv).r;
    if band <= 0.0 {
        discard;
    }
    let fog = fog_amount(in.distance) * draw.fog_color.a;
    return frame_color(in.color.rgb * band * (1.0 - fog), 1.0);
}
