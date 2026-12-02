// Jacaranda 1.0.7 effect.vsh / effect.fsh: outline, body and particle materials.
@vertex
fn vs_effect(v: Vertex) -> Fragment {
    var out = base_vertex(v);
    out.color = vertex_color(v.color);
    out.band = (v.band - draw.effect.x) * draw.effect.y;
    return out;
}

@fragment
fn fs_effect(in: Fragment) -> @location(0) vec4<f32> {
    let texel = textureSample(image, image_sampler, in.uv);
    if texel.a < draw.effect.z {
        discard;
    }
    let color = texel * in.color * draw.color;
    var rgb = color.rgb;
    var alpha = color.a;
    if feature(BAND) {
        rgb = whiten(rgb, in.band);
    }
    if feature(GLINT) {
        let glint = draw.effect.w * textureSampleLevel(glint_image, glint_sampler, in.glint_uv, 0.0).rgb;
        alpha = max(alpha, draw.effect.w);
        rgb += glint * glint;
    }
    let fog = fog_amount(in.distance) * draw.fog_color.a;
    if feature(ADDED_LIGHT) {
        if feature(PREMULTIPLIED) {
            rgb *= in.color.a * draw.color.a;
        }
        rgb *= 1.0 - fog;
    } else {
        rgb = mix(rgb, draw.fog_color.rgb, fog);
    }
    return frame_color(rgb, alpha);
}
