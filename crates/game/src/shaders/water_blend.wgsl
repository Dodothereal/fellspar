fn blend_color(i: WOut, front: bool) -> vec4<f32> {
    let rel = rel_of(i.pos);
    let layer = i.id & 1023u;
    let face = i.id >> 10u;
    // Differentiate before the material split and before adding wave scroll.
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    if layer == LAYER_WATER {
        return settle_half(water(i, front, rel, face, dx, dy), i.pos.xy);
    }
    // Frozen lakes have both a top and a bottom face. Blending the back
    // face as well changes the layer order where two sections touch.
    if layer == ICE_LAYERu && !front { discard; }
    let col = vec4<HALF>(textureSampleGrad(albedo_tex, tex_smp, i.uv, layer, dx, dy));
    let sur = vec4<HALF>(textureSampleGrad(surface_tex, tex_smp, i.uv, layer, dx, dy));
    var s: Surface;
    s.albedo = col.rgb;
    if layer == ICE_LAYERu {
        let age = HALF(textureSampleLevel(noise_tex, noise_smp, world_xz(rel) * 0.014, 0.0).r);
        s.albedo *= vec3<HALF>(HALF(0.36), HALF(0.47), HALF(0.59)) * (HALF(0.50) + age * HALF(0.85));
    }
    s.flat_normal = vec3<HALF>(face_normal(face) * select(-1.0, 1.0, front));
    let tangent = axis_u(face) * (f32(sur.x) - 0.5) + axis_v(face) * (f32(sur.y) - 0.5);
    s.normal = vec3<HALF>(normalize(vec3<f32>(s.flat_normal) + tangent * 0.3));
    s.light = i.light;
    s.ao = HALF(1.0);
    s.gloss = sur.z;
    s.glow = HALF(0.0);
    s.sheer = HALF(0.35);
    let c = fog(shade(s, rel, i.pos.xy), rel);
    let view = normalize(rel);
    let a = HALF(clamp(f32(col.a) + sq(sq(1.0 - abs(dot(view, vec3<f32>(s.normal))))) * 0.35, 0.0, 1.0));
    return vec4<f32>(vec3<f32>(c * a), f32(a));
}

@fragment
fn fs_blend(i: WOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return blend_color(i, front);
}

// A reflective/refractive surface cannot use the opaque floor's motion.
// Mark real water, while glass and ice leave the underlying semantic mask
// alone. Premultiplied blending makes alpha=0 preserve the previous byte.
struct BlendTracked {
    @location(0) color: vec4<f32>,
    @location(1) marker: vec4<f32>,
}

@fragment
fn fs_blend_track(i: WOut, @builtin(front_facing) front: bool) -> BlendTracked {
    let c = blend_color(i, front);
    let water = (i.id & 1023u) == LAYER_WATER;
    return BlendTracked(c, select(vec4<f32>(0.0), vec4<f32>(0.25, 0.0, 0.0, 1.0), water));
}
