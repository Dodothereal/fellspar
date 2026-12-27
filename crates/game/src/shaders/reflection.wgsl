// The reflected camera has its own frustum on the other side of the
// surface. Alpha stores reciprocal distance along its view axis. Reproject
// the capture with it as the real eye moves between updates.
@group(1) @binding(4) var reflect_tex: texture_2d_array<f32>;
@group(1) @binding(5) var reflect_sur: texture_2d_array<f32>;
@group(1) @binding(7) var reflect_smp: sampler;

struct Reflected {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) light: vec4<HALF>,
    @location(2) ao: HALF,
    @location(3) @interpolate(flat) id: u32,
};

fn land_vertex(vid: u32, side: u32) -> Reflected {
    let c = unpack_quad(vid, false);
    var o: Reflected;
    if side < 4u {
        // Four 90 degree sectors from the horizon to the zenith. Keep
        // each projection linear in homogeneous coordinates. Even the
        // longest merged face then projects as a straight line.
        let p = c.rel - F.mirror_eye.xyz * 0.5;
        let basis = select(p.xz, vec2<f32>(p.z, -p.x), side >= 2u);
        let local = select(basis, -basis, (side & 1u) != 0u);
        o.pos = vec4<f32>(local.y, p.y - local.x, 0.04, p.y + local.x);
    } else {
        o.pos = F.reflection * vec4<f32>(c.rel - F.mirror_eye.xyz, 1.0);
    }
    o.light = vec4<HALF>(c.light);
    o.ao = HALF(c.ao);
    o.rel = c.rel;
    o.id = c.layer | c.face << 10u;
    return o;
}

@vertex
fn vs_reflect(@builtin(vertex_index) vid: u32) -> Reflected {
    return land_vertex(vid, 4u);
}

@vertex
fn vs_window(@builtin(vertex_index) vid: u32, @builtin(instance_index) side: u32) -> Reflected {
    return land_vertex(vid, side);
}

fn land_color(i: Reflected, window: bool) -> vec4<f32> {
    let layer = i.id & 1023u;
    let face = i.id >> 10u;
    let n = face_normal(face);
    let b = i.rel + F.cam_frac.xyz + vec3<f32>(F.cam_block.xyz & vec3<i32>(63));
    let uv = select(select(vec2<f32>(b.x, -b.y), b.xz, face == 2u || face == 3u), vec2<f32>(b.z, -b.y), face < 2u) * materials[layer].x;
    let col = textureSample(reflect_tex, reflect_smp, uv, layer);
    let glow = textureSample(reflect_sur, reflect_smp, uv, layer).a;
    let visible = select(mirror_visible(i.rel), i.rel.y > F.r0.w, window);
    if !visible || col.a < 0.35 { discard; }

    let light = vec4<f32>(i.light);
    let ao = f32(i.ao);
    let sky = light_curve(light.x);
    let diffuse = mix(F.ambient_down.rgb, F.ambient_up.rgb, n.y * 0.5 + 0.5) * sky;
    let lit = max(dot(n, F.light_dir.xyz), 0.0);
    let direct = mix(lit, 0.42 + 0.45 * lit, materials[layer].z);
    let sun = F.light_color.rgb * direct * smoothstep(0.35, 0.85, light.x) * far_shadow(i.rel, n) * cloud_shade(i.rel);
    let lamps = vec3<f32>(light_curve(light.y), light_curve(light.z), light_curve(light.w));
    let color = col.rgb * ((diffuse + 0.004) * ao + sun * mix(ao, 1.0, 0.6) + lamps * 1.8 + glow * mix(2.6, 1.05, F.sun_dir.w * sky));
    if window { return vec4<f32>(fog(color, i.rel), 1.0); }
    return vec4<f32>(reflected_fog(color, i.rel, F.mirror_eye.xyz), i.pos.w);
}

@fragment
fn fs_reflect(i: Reflected) -> @location(0) vec4<f32> {
    return land_color(i, false);
}

@fragment
fn fs_window(i: Reflected) -> @location(0) vec4<f32> {
    return land_color(i, true);
}

@fragment
fn fs_reflect_sky(i: VOut) -> @location(0) vec4<f32> {
    if F.weather.z > 0.5 { return vec4<f32>(water_fog(vec3<f32>(0.0), 240.0, F.r0.w), 0.0); }
    let h = F.inv_reflection * vec4<f32>(i.ndc, 0.5, 1.0);
    return vec4<f32>(sky_full(normalize(h.xyz), true, F.mirror_eye.xyz), 0.0);
}
