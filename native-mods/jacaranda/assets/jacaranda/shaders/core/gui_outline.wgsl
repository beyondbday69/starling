// Jacaranda 1.0.7 gui_outline.vsh / gui_outline.fsh: retained flat icon outlines.
@vertex
fn vs_gui_outline(v: Vertex) -> Fragment {
    var out = base_vertex(v);
    out.color = vertex_color(v.color);
    out.band = (v.band - draw.effect.x) * draw.effect.y;
    return out;
}

@fragment
fn fs_gui_outline(in: Fragment) -> @location(0) vec4<f32> {
    let texel = textureSample(image, image_sampler, in.uv);
    if texel.a < draw.effect.z {
        discard;
    }
    let color = texel * in.color * draw.color;
    let rgb = select(color.rgb, whiten(color.rgb, in.band), feature(BAND));
    return vec4<f32>(rgb, color.a);
}
