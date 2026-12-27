@group(1) @binding(4) var albedo_tex: texture_2d_array<f32>;
@group(1) @binding(5) var surface_tex: texture_2d_array<f32>;
@group(1) @binding(6) var tex_smp: sampler;
// Filter the moving surface normal continuously. The glass and ice
// beneath it still use the nearest-neighbour pixel art sampler.
@group(1) @binding(7) var wave_smp: sampler;
@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_depth: texture_depth_2d;
@group(2) @binding(2) var scene_smp: sampler;
@group(2) @binding(3) var reflected_scene: texture_2d<f32>;
@group(2) @binding(4) var reflected_actors: texture_2d<f32>;
@group(2) @binding(5) var upper_land: texture_2d<f32>;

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

// Project a reflection ray into the cached, wider view. The reflected eye
// can move between captures. One depth-guided correction keeps the shore
// attached to the waterline without dragging the sky along with it.
fn landscape(dir: vec3<f32>) -> vec3<f32> {
    let clip = F.reflection * vec4<f32>(dir, 0.0);
    let scale = vec2<f32>(0.5, -0.5);
    let uv = clip.xy * scale / max(clip.w, 0.001) + 0.5;
    if clip.w <= 0.0 || any(abs(uv - 0.5) > vec2<f32>(0.5)) {
        if F.weather.z > 0.5 { return water_fog(vec3<f32>(0.0), 240.0, F.r0.w); }
        return atmosphere(dir);
    }
    var hit = textureSampleLevel(reflected_scene, scene_smp, uv, 0.0);
    let shift = mirror_origin() - F.mirror_eye.xyz;
    if hit.a > 0.0 && dot(shift, shift) > 0.00001 {
        // Depth is measured from the saved eye. Travel along today's
        // ray only as far as that depth plane, including forward motion.
        let delta = F.reflection * vec4<f32>(shift, 0.0);
        let along = 1.0 - delta.w * hit.a;
        let corrected = (clip.xy * (along / clip.w) + delta.xy * hit.a) * scale + 0.5;
        if along > 0.0 && all(abs(corrected - 0.5) < vec2<f32>(0.5)) {
            hit = textureSampleLevel(reflected_scene, scene_smp, corrected, 0.0);
            hit.a /= max(1.0 - delta.w * hit.a, 0.001);
        }
    }
    if (F.frame_index.w & 4u) != 0u {
        // A silhouette already uses the moving eye. Compare a single
        // depth sample so thin wings do not bleed through the riverbank.
        let size = textureDimensions(reflected_actors);
        let pixel = min(vec2<u32>(uv * vec2<f32>(size)), size - 1u);
        let actor = textureLoad(reflected_actors, pixel, 0);
        if actor.a > hit.a { return actor.rgb; }
    }
    return hit.rgb;
}

fn in_air(uv: vec2<f32>, depth: f32) -> bool {
    let p = uv * F.viewport.xy;
    let rise = (F.r0.y + F.rx.y * p.x + F.ry.y * p.y) * F.view_proj[3].z;
    return depth > 0.0 && depth < 0.92 && rise > depth * F.r0.w;
}

// Unpolarized Fresnel transmission from water into air. Outside the
// critical angle no light passes through. Sampling a clamped horizontal
// ray there would stretch one row of shoreline into vertical stripes.
fn transmission(incident: f32, emerging: f32) -> f32 {
    if incident <= 0.0 || emerging <= 0.0 { return 0.0; }
    let a = vec2<f32>(4.0, 3.0) * incident;
    let b = vec2<f32>(3.0, 4.0) * emerging;
    let r = (a - b) / (a + b);
    // Normalize to the straight-up view, avoiding a mirror sample
    // where the reflected contribution is below two percent.
    return min(1.0, (1.0 - 0.5 * dot(r, r)) * 1.022);
}

// The sky pass already evaluates the bent ray. Bring visible land and
// animals onto that same ray. Start it at the surface, since its far
// direction can point past an entire bridge above a submerged camera.
fn through_surface(uv: vec2<f32>, rel: vec3<f32>, air: vec3<f32>, original: vec3<f32>, original_depth: f32) -> vec3<f32> {
    let ray = F.view_proj * vec4<f32>(air, 0.0);
    let scale = vec2<f32>(0.5, -0.5);
    if ray.w > 0.0 {
        let origin = F.view_proj * vec4<f32>(rel, 1.0);
        var depth = select(0.0, original_depth, in_air(uv, original_depth));
        if depth == 0.0 {
            // Probe just above the waterline for short overhangs.
            let near = origin + ray / max(air.y, 0.12);
            let p = near.xy * scale / near.w + 0.5;
            if all(abs(p - 0.5) < vec2<f32>(0.5)) {
                let z = depth_at(p);
                if in_air(p, z) { depth = z; }
            }
        }
        let at = ray.xy * scale / ray.w + 0.5;
        if depth == 0.0 && all(abs(at - 0.5) < vec2<f32>(0.5)) {
            depth = depth_at(at);
        }
        if depth > 0.0 {
            let along = (F.view_proj[3].z / depth - origin.w) / ray.w;
            let hit = origin + ray * max(0.0, along);
            let sample_uv = hit.xy * scale / hit.w + 0.5;
            if along > 0.0 && all(abs(sample_uv - 0.5) < vec2<f32>(0.5)) {
                if in_air(sample_uv, depth_at(sample_uv)) {
                    return textureSampleLevel(scene_color, scene_smp, sample_uv, 0.0).rgb;
                }
            }
        }
    }
    var sky = original;
    if original_depth != 0.0 { sky = water_fog(sky_full(air, true, rel), length(rel), rel.y); }
    if (F.frame_index.w & 16u) != 0u {
        // Match the four projections in vs_window. The whole hemisphere
        // fits into the same allocation as one mirrored view. Clamp to
        // pixel centres to avoid bleeding across the edge of a sector.
        let z = abs(air.z) > abs(air.x);
        let basis = select(air.xz, vec2<f32>(air.z, -air.x), z);
        let local = select(basis, -basis, basis.x < 0.0);
        let tile = vec2<f32>(select(0.0, 1.0, basis.x < 0.0), select(0.0, 1.0, z));
        let size = vec2<f32>(textureDimensions(upper_land));
        let extent = floor(size * 0.5);
        let xy = vec2<f32>(0.5, 0.0) + vec2<f32>(local.y * 0.5, local.x) / (local.x + air.y);
        let pos = tile * extent + clamp(xy * extent, vec2<f32>(0.5), extent - 0.5);
        let land = textureSampleLevel(upper_land, scene_smp, pos / size, 0.0);
        return land.rgb + sky * (1.0 - land.a);
    }
    return sky;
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
    if blocked { bd = depth_at(uv); }
    let behind = textureSampleLevel(scene_color, scene_smp, buv, 0.0).rgb;

    let sky = light_curve(i.light.x);
    if F.weather.z > 1.5 { return fog(behind, rel); }
    if F.weather.z > 0.5 {
        // The opaque scene and sky already include absorption up to this
        // surface. Beyond the critical angle it reflects the water below.
        let up = clamp(abs(dot(view, n)), 0.0, 1.0);
        var window = smoothstep(0.596, 0.71, up);
        var transmitted = behind;
        if face == 2u {
            // Use the very same displaced ray for the rim, clouds and
            // distant terrain, including when a foreground object blocks it.
            let px = buv * F.viewport.xy;
            let dir = normalize(F.r0.xyz + F.rx.xyz * px.x + F.ry.xyz * px.y);
            let air = air_ray(dir);
            window = transmission(dir.y, air.y);
            if window > 0.0 { transmitted = through_surface(buv, rel, air, behind, bd); }
        }
        if F.cam_block.w == 2 && face == 2u && abs(world_y(rel) - F.mirror_eye.w) < 0.08 {
            if window == 1.0 { return transmitted; }
            let flat = vec3<f32>(view.x, -view.y, view.z);
            let bounce = landscape(normalize(mix(flat, reflect(view, n), 0.58)));
            return mix(bounce, transmitted, window);
        }
        let glint = pow(max(dot(reflect(view, n), -F.light_dir.xyz), 0.0), 22.0);
        let inside = vec3<f32>(0.02, 0.15, 0.20) * (F.ambient_up.rgb + F.light_color.rgb * glint * 0.24) * (sky + 0.06);
        return mix(water_fog(inside, d, rel.y), transmitted, window * 0.965);
    }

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
    let fres = 0.044 + 0.956 * sq(rim) * rim * (0.50 + 0.50 * rim);
    var r = reflect(view, n);
    r.y = min(abs(r.y) + 0.005, 1.0);
    var refl: vec3<f32>;
    if F.cam_block.w == 2 && face == 2u && abs(world_y(rel) - F.mirror_eye.w) < 0.08 {
        let flat = vec3<f32>(view.x, -view.y, view.z);
        refl = landscape(normalize(mix(flat, r, 0.38)));
    } else {
        refl = sky_full(normalize(r), true, vec3<f32>(0.0, 2.0 * rel.y, 0.0));
        if F.cam_block.w >= 1 && face == 2u && d < 260.0 {
            let m = mirror(rel, r, i.pos);
            refl = mix(refl, m.rgb, m.a * (1.0 - smoothstep(180.0, 260.0, d)));
        }
    }
    c = mix(c, refl * mix(0.12, 1.0, smoothstep(0.015, 0.55, sky)), fres);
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
    // Frozen lakes have both a top and a bottom face. Blending the back
    // face as well changes the layer order where two sections touch.
    if layer == ICE_LAYERu && !front { discard; }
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
