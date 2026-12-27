@group(1) @binding(4) var albedo_tex: texture_2d_array<f32>;
@group(1) @binding(5) var surface_tex: texture_2d_array<f32>;
@group(1) @binding(6) var tex_smp: sampler;
// Filter the moving surface normal continuously. The glass and ice
// beneath it still use the nearest-neighbour pixel art sampler.
@group(1) @binding(7) var wave_smp: sampler;
@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_depth: texture_depth_2d;
@group(2) @binding(2) var scene_smp: sampler;

struct WOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) light: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) id: u32,
};

@vertex
fn vs_blend(@builtin(vertex_index) vid: u32) -> WOut {
    let c = unpack(vid);
    var o: WOut;
    o.pos = F.view_proj * vec4<f32>(c.rel, 1.0);
    o.uv = c.uv;
    if c.layer == LAYER_WATER {
        // All wave and foam scales repeat after 1000 blocks. Wrap the camera
        // by that period so crossing zero never shifts the whole surface.
        let xz = vec2<f32>(F.cam_block.xz % vec2<i32>(1000)) + F.cam_frac.xz + c.rel.xz;
        o.uv = xz;
        if c.face != 2u {
            o.uv = vec2<f32>(select(xz.x, xz.y, c.face < 2u), world_y(c.rel));
        }
    }
    o.light = c.light;
    o.id = c.layer | c.face << 10u;
    return o;
}

fn depth_at(uv: vec2<f32>) -> f32 {
    return textureLoad(scene_depth, vec2<i32>(uv * F.viewport.xy), 0);
}

fn waves(p: vec2<f32>, d: f32, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let t = F.cam_frac.w;
    let layer = i32(LAYER_WATER);
    var n = (textureSampleGrad(surface_tex, wave_smp, p * 0.11 + vec2<f32>(t * 0.018, t * 0.011), layer, dx * 0.11, dy * 0.11).xy - 0.5) * 1.1;
    n += (textureSampleGrad(surface_tex, wave_smp, p * 0.31 - vec2<f32>(t * 0.021, t * -0.026), layer, dx * 0.31, dy * 0.31).xy - 0.5) * 0.8;
    n += (textureSampleGrad(surface_tex, wave_smp, p * 0.027 + vec2<f32>(t * -0.004, t * 0.006), layer, dx * 0.027, dy * 0.027).xy - 0.5) * 0.9;
    return n * (0.5 + 0.5 * F.weather.x) / (1.0 + d * 0.004);
}

// March the depth buffer for reflections of nearby land.
fn mirror(rel: vec3<f32>, dir: vec3<f32>, pos: vec4<f32>) -> vec4<f32> {
    // March (u*w, v*w, w). The rasterized origin already includes TAA jitter.
    let origin = vec3<f32>(pos.xy * F.viewport.zw, 1.0) / pos.w;
    let delta = F.view_proj * vec4<f32>(dir, 0.0);
    let slope = vec3<f32>(delta.xy * vec2<f32>(0.5, -0.5) + delta.w * 0.5, delta.w);
    let near = F.view_proj[3].z;
    let noise = dither(pos.xy);
    var t = 0.6 + noise * 0.8;
    var gap = 1.4;
    for (var i = 0; i < 18; i++) {
        let c = origin + slope * t;
        if c.z <= 0.05 || any(c.xy < vec2<f32>(0.0)) || any(c.xy >= vec2<f32>(c.z)) { break; }
        let uv = c.xy / c.z;
        // Reversed depth = near / w. The hit and sample share a sight line,
        // so their distance ratio is near / (depth * w), even off-axis.
        let dw = depth_at(uv) * c.z;
        if dw > near {
            let p = rel + dir * t;
            if length(p) * (dw - near) < (gap * 1.6 + 0.5) * dw {
                let e = smoothstep(0.0, 0.12, min(uv.x, 1.0 - uv.x)) * smoothstep(0.0, 0.12, uv.y);
                return vec4<f32>(textureSampleLevel(scene_color, scene_smp, uv, 0.0).rgb, e);
            }
        }
        t += gap;
        gap *= 1.32;
    }
    return vec4<f32>(0.0);
}

fn water(i: WOut, front: bool, rel: vec3<f32>, face: u32, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    let d = length(rel);
    let view = rel / d;
    var n = face_normal(face);
    if face == 2u {
        let w = waves(i.uv, d, dx, dy);
        n = normalize(vec3<f32>(w.x, 1.0, -w.y));
    } else if face != 3u {
        let q = i.uv + vec2<f32>(0.0, F.cam_frac.w * 2.6);
        let scale = vec2<f32>(0.7, 0.25);
        let w = (textureSampleGrad(surface_tex, wave_smp, q * scale, i32(LAYER_WATER), dx * scale, dy * scale).xy - 0.5) * 0.9;
        n = normalize(n + axis_u(face) * w.x + vec3<f32>(0.0, w.y, 0.0));
    }
    if !front { n = -n; }
    let uv = i.pos.xy * F.viewport.zw;

    // What lies behind, bent by the surface.
    let bend = n.xz * 0.045 / (1.0 + d * 0.06);
    let bent = clamp(uv + bend, vec2<f32>(0.001), vec2<f32>(0.999));
    var bd = depth_at(bent);
    let blocked = bd > i.pos.z;
    let buv = select(bent, uv, blocked);
    let behind = textureSampleLevel(scene_color, scene_smp, buv, 0.0).rgb;

    let sky = light_curve(i.light.x);
    if F.weather.z > 0.5 {
        // Seen from below: a bright window overhead, mirror-dark elsewhere.
        let up = clamp(abs(dot(view, n)), 0.0, 1.0);
        let window = smoothstep(0.55, 0.75, up);
        let c = mix(vec3<f32>(0.02, 0.16, 0.20) * (sky + 0.05), behind * 0.9 + F.ambient_up.rgb * 0.10, window);
        return fog(c, rel);
    }

    if blocked { bd = depth_at(uv); }
    let px = buv * F.viewport.xy;
    let ray = F.r0.xyz + F.rx.xyz * px.x + F.ry.xyz * px.y;
    let floor_d = length(ray) * (F.view_proj[3].z / max(bd, 1e-7));
    let thick = select(max(floor_d - d, 0.0), 400.0, bd <= 0.0);
    let l = F.light_dir.xyz;
    var sh = 0.0;
    if i.light.x > 0.35 {
        sh = sun_shadow(rel, vec3<f32>(0.0, 1.0, 0.0), i.pos.xy) * cloud_shade(rel) * smoothstep(0.35, 0.85, i.light.x);
    }
    let glow = vec3<f32>(light_curve(i.light.y), light_curve(i.light.z), light_curve(i.light.w));
    let absorb = exp(-thick * vec3<f32>(0.42, 0.115, 0.085));
    let body = (F.ambient_up.rgb * sky + F.light_color.rgb * max(l.y, 0.0) * 0.30 * sh + glow * 0.9) * vec3<f32>(0.018, 0.135, 0.150);
    var c = behind * absorb + body * (1.0 - absorb);

    let cosv = clamp(dot(-view, n), 0.0, 1.0);
    let rim = 1.0 - cosv;
    let fres = 0.02 + 0.98 * sq(sq(rim)) * rim;
    var r = reflect(view, n);
    r.y = min(abs(r.y) + 0.005, 1.0);
    var refl = atmosphere(r) * mix(0.12, 1.0, sky);
    if face == 2u && d < 260.0 {
        let m = mirror(rel, r, i.pos);
        refl = mix(refl, m.rgb, m.a * (1.0 - smoothstep(180.0, 260.0, d)));
    }
    c = mix(c, refl, fres);
    let h = normalize(l - view);
    c += F.light_color.rgb * pow(max(dot(n, h), 0.0), 480.0) * 5.0 * sh;

    // Foam where the water is thin, breaking with the swell.
    if face == 2u && d < 220.0 && thick < 1.1 {
        let f = textureSampleLevel(noise_tex, noise_smp, i.uv * 0.11 + F.cam_frac.w * 0.012, 0.0).g;
        let edge = 1.0 - smoothstep(0.0, 0.75, thick + f * 0.9 - 0.35);
        c = mix(c, (F.ambient_up.rgb * sky + F.light_color.rgb * 0.35 * sh + glow) * 0.75, edge * 0.55);
    }
    return fog(c, rel);
}

@fragment
fn fs_blend(i: WOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let rel = rel_of(i.pos);
    let layer = i.id & 1023u;
    let face = i.id >> 10u;
    // Differentiate before the material split and before adding wave scroll.
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    if layer == LAYER_WATER {
        return settle(water(i, front, rel, face, dx, dy), i.pos.xy);
    }
    let col = textureSampleGrad(albedo_tex, tex_smp, i.uv, layer, dx, dy);
    let sur = textureSampleGrad(surface_tex, tex_smp, i.uv, layer, dx, dy);
    var s: Surface;
    s.albedo = col.rgb;
    if layer == ICE_LAYERu {
        // Cold water under a translucent shelf absorbs most of the red.
        // Patches of old and new ice should read even beyond the last mip.
        let age = textureSampleLevel(noise_tex, noise_smp, world_xz(rel) * 0.014, 0.0).r;
        s.albedo *= vec3<f32>(0.36, 0.47, 0.59) * (0.50 + age * 0.85);
    }
    s.flat_normal = face_normal(face) * select(-1.0, 1.0, front);
    let tangent = axis_u(face) * (sur.x - 0.5) + axis_v(face) * (sur.y - 0.5);
    s.normal = normalize(s.flat_normal + tangent * 0.3);
    s.light = i.light;
    s.ao = 1.0;
    s.gloss = sur.z;
    s.glow = 0.0;
    s.sheer = 0.35;
    let c = fog(shade(s, rel, i.pos.xy), rel);
    let view = normalize(rel);
    let a = clamp(col.a + sq(sq(1.0 - abs(dot(view, s.normal)))) * 0.35, 0.0, 1.0);
    return vec4<f32>(c * a, a);
}
