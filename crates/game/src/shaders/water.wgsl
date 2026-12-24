@group(1) @binding(4) var albedo_tex: texture_2d_array<f32>;
@group(1) @binding(5) var surface_tex: texture_2d_array<f32>;
@group(1) @binding(6) var tex_smp: sampler;
@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_depth: texture_depth_2d;
@group(2) @binding(2) var scene_smp: sampler;

struct WOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) light: vec4<f32>,
    @location(3) ao: f32,
    @location(4) @interpolate(flat) id: vec2<u32>,
};

@vertex
fn vs_blend(@builtin(vertex_index) vid: u32) -> WOut {
    let c = unpack(vid);
    var o: WOut;
    o.pos = F.view_proj * vec4<f32>(c.rel, 1.0);
    o.rel = c.rel;
    o.uv = c.uv;
    o.light = c.light;
    o.ao = c.ao;
    o.id = vec2<u32>(c.layer, c.face);
    return o;
}

fn depth_at(uv: vec2<f32>) -> f32 {
    return textureLoad(scene_depth, vec2<i32>(uv * F.viewport.xy), 0);
}

fn rel_at(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let h = F.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(depth, 1e-7), 1.0);
    return h.xyz / h.w;
}

fn waves(p: vec2<f32>, d: f32) -> vec2<f32> {
    let t = F.cam_frac.w;
    let layer = i32(LAYER_WATER);
    var n = (textureSample(surface_tex, tex_smp, p * 0.11 + vec2<f32>(t * 0.018, t * 0.011), layer).xy - 0.5) * 1.1;
    n += (textureSample(surface_tex, tex_smp, p * 0.31 - vec2<f32>(t * 0.021, t * -0.026), layer).xy - 0.5) * 0.8;
    n += (textureSample(surface_tex, tex_smp, p * 0.027 + vec2<f32>(t * -0.004, t * 0.006), layer).xy - 0.5) * 0.9;
    return n * (0.5 + 0.5 * F.weather.x) / (1.0 + d * 0.004);
}

// March the depth buffer for reflections of nearby land.
fn mirror(rel: vec3<f32>, dir: vec3<f32>, noise: f32) -> vec4<f32> {
    var t = 0.6 + noise * 0.8;
    var step = 1.4;
    for (var i = 0; i < 18; i++) {
        let p = rel + dir * t;
        t += step;
        let gap = step;
        step *= 1.32;
        let c = F.view_proj * vec4<f32>(p, 1.0);
        if c.w <= 0.05 { break; }
        let uv = c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5;
        if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) { break; }
        let d = depth_at(uv);
        let z = c.z / c.w;
        if d > z {
            let hit = rel_at(uv, d);
            if length(hit) > length(p) - gap * 1.6 - 0.5 {
                let e = smoothstep(0.0, 0.12, uv.x) * smoothstep(1.0, 0.88, uv.x) * smoothstep(0.0, 0.12, uv.y);
                return vec4<f32>(textureSampleLevel(scene_color, scene_smp, uv, 0.0).rgb, e);
            }
        }
    }
    return vec4<f32>(0.0);
}

fn water(i: WOut, front: bool) -> vec4<f32> {
    let d = length(i.rel);
    let view = i.rel / d;
    let n0 = face_normal(i.id.y);
    let p = world_xz(i.rel);
    var n = n0;
    if i.id.y == 2u {
        let w = waves(p, d);
        n = normalize(vec3<f32>(w.x, 1.0, -w.y));
    } else if i.id.y != 3u {
        let q = select(vec2<f32>(p.x, world_y(i.rel) + F.cam_frac.w * 2.6), vec2<f32>(p.y, world_y(i.rel) + F.cam_frac.w * 2.6), i.id.y < 2u);
        let w = (textureSample(surface_tex, tex_smp, q * vec2<f32>(0.7, 0.25), i32(LAYER_WATER)).xy - 0.5) * 0.9;
        n = normalize(n0 + axis_u(i.id.y) * w.x + vec3<f32>(0.0, w.y, 0.0));
    }
    if !front { n = -n; }
    let uv = i.pos.xy * F.viewport.zw;

    // What lies behind, bent by the surface.
    let bend = n.xz * 0.045 / (1.0 + d * 0.06);
    var buv = clamp(uv + vec2<f32>(bend.x, bend.y), vec2<f32>(0.001), vec2<f32>(0.999));
    var bd = depth_at(buv);
    if bd > i.pos.z { buv = uv; bd = depth_at(uv); }
    let floor_rel = rel_at(buv, bd);
    var thick = select(length(floor_rel) - d, 400.0, bd <= 0.0);
    thick = max(thick, 0.0);
    let behind = textureSampleLevel(scene_color, scene_smp, buv, 0.0).rgb;

    let sky = light_curve(i.light.x);
    let l = F.light_dir.xyz;
    let sh = sun_shadow(i.rel, vec3<f32>(0.0, 1.0, 0.0), i.pos.xy) * cloud_shade(i.rel) * smoothstep(0.35, 0.85, i.light.x);
    let glow = vec3<f32>(light_curve(i.light.y), light_curve(i.light.z), light_curve(i.light.w));
    var c: vec3<f32>;
    if F.weather.z > 0.5 {
        // Seen from below: a bright window overhead, mirror-dark elsewhere.
        let up = clamp(abs(dot(view, n)), 0.0, 1.0);
        let window = smoothstep(0.55, 0.75, up);
        c = mix(vec3<f32>(0.02, 0.16, 0.20) * (sky + 0.05), behind * 0.9 + F.ambient_up.rgb * 0.10, window);
        return vec4<f32>(fog(c, i.rel), 1.0);
    }
    let absorb = exp(-thick * vec3<f32>(0.42, 0.115, 0.085));
    let body = (F.ambient_up.rgb * sky + F.light_color.rgb * max(l.y, 0.0) * 0.30 * sh + glow * 0.9) * vec3<f32>(0.018, 0.135, 0.150);
    c = behind * absorb + body * (1.0 - absorb);

    let cosv = clamp(dot(-view, n), 0.0, 1.0);
    let fres = 0.02 + 0.98 * pow(1.0 - cosv, 5.0);
    var r = reflect(view, n);
    r.y = abs(r.y) + 0.005;
    var refl = atmosphere(r) * mix(0.12, 1.0, sky);
    if i.id.y == 2u && d < 260.0 {
        let m = mirror(i.rel, r, dither(i.pos.xy));
        refl = mix(refl, m.rgb, m.a * (1.0 - smoothstep(180.0, 260.0, d)));
    }
    c = mix(c, refl, fres);
    let h = normalize(l - view);
    c += F.light_color.rgb * pow(max(dot(n, h), 0.0), 480.0) * 5.0 * sh;

    // Foam where the water is thin, breaking with the swell.
    if i.id.y == 2u && d < 220.0 {
        let f = textureSampleLevel(noise_tex, noise_smp, p * 0.11 + F.cam_frac.w * 0.012, 0.0).g;
        let edge = smoothstep(0.75, 0.0, thick + f * 0.9 - 0.35);
        c = mix(c, (F.ambient_up.rgb * sky + F.light_color.rgb * 0.35 * sh + glow) * 0.75, edge * 0.55);
    }
    return vec4<f32>(fog(c, i.rel), 1.0);
}

@fragment
fn fs_blend(i: WOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Sampled up front so derivatives stay well defined.
    let col = textureSample(albedo_tex, tex_smp, i.uv, i.id.x);
    let sur = textureSample(surface_tex, tex_smp, i.uv, i.id.x);
    let w = water(i, front);
    if i.id.x == LAYER_WATER { return settle(w.rgb, i.pos.xy); }
    var s: Surface;
    s.albedo = col.rgb;
    s.flat_normal = face_normal(i.id.y) * select(-1.0, 1.0, front);
    s.normal = normalize(s.flat_normal + vec3<f32>(sur.x - 0.5, sur.y - 0.5, 0.0) * 0.3);
    s.light = i.light;
    s.ao = 1.0;
    s.gloss = sur.z;
    s.glow = 0.0;
    s.sheer = 0.35;
    let c = fog(shade(s, i.rel, i.pos.xy), i.rel);
    let view = normalize(i.rel);
    let a = clamp(col.a + pow(1.0 - abs(dot(view, s.normal)), 4.0) * 0.35, 0.0, 1.0);
    return vec4<f32>(c * a, a);
}
