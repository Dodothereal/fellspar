struct VOut { @builtin(position) pos: vec4<f32>, @location(0) ndc: vec2<f32> };

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    var o: VOut;
    // Depth zero is infinitely far with reversed depth.
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

fn hash3(p: vec3<f32>) -> vec3<f32> {
    var q = vec3<f32>(dot(p, vec3<f32>(127.1, 311.7, 74.7)), dot(p, vec3<f32>(269.5, 183.3, 246.1)), dot(p, vec3<f32>(113.5, 271.9, 124.6)));
    return fract(sin(q) * 43758.547);
}

fn stars(dir: vec3<f32>) -> vec3<f32> {
    var out = vec3<f32>(0.0);
    for (var k = 0; k < 2; k++) {
        let s = 90.0 + f32(k) * 70.0;
        let p = dir * s;
        let c = floor(p);
        let h = hash3(c + f32(k) * 17.0);
        if h.x > 0.965 {
            let d = length(p - c - 0.5 - (h - 0.5) * 0.5);
            let tw = 0.7 + 0.3 * sin(F.cam_frac.w * (1.0 + h.y * 3.0) + h.z * 40.0);
            let tint = mix(vec3<f32>(0.75, 0.85, 1.3), vec3<f32>(1.3, 0.95, 0.75), h.y);
            out += tint * (1.0 - smoothstep(0.0, 0.16, d)) * tw * (0.5 + h.z * 1.8);
        }
    }
    // A pale river of dust across the sky.
    let band = exp(-sq(dot(dir, normalize(vec3<f32>(0.5, 0.35, -0.79))) * 3.6));
    let dust = textureSampleLevel(noise_tex, noise_smp, dir.xz * 0.35 + dir.y * 0.2, 0.0).rg;
    out += vec3<f32>(0.14, 0.16, 0.30) * band * dust.x * dust.x * 0.9;
    out += vec3<f32>(0.26, 0.12, 0.24) * band * max(dust.y - 0.52, 0.0) * 0.9;
    return out;
}

// A lit sphere with craters. Returns colour and coverage.
fn moon(dir: vec3<f32>, m: vec4<f32>, tint: vec3<f32>, seed: f32) -> vec4<f32> {
    let c = dot(dir, m.xyz);
    if c < 0.9 { return vec4<f32>(0.0); }
    let r = sqrt(max(1.0 - c * c, 0.0)) / m.w;
    if r > 1.0 { return vec4<f32>(0.0); }
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.01), m.xyz));
    let up = cross(m.xyz, right);
    let x = dot(dir, right) / m.w;
    let y = dot(dir, up) / m.w;
    let z = sqrt(max(1.0 - r * r, 0.0));
    let n = normalize(right * x + up * y - m.xyz * z);
    let lit = smoothstep(-0.08, 0.35, dot(n, F.sun_dir.xyz));
    let uv = vec2<f32>(x, y) * (0.10 + 0.05 * r) + seed;
    let mare = textureSampleLevel(noise_tex, noise_smp, uv, 0.0).r;
    let pock = textureSampleLevel(noise_tex, noise_smp, uv * 4.0, 0.0).g;
    let c3 = tint * (0.55 + 0.65 * mare + 0.25 * pock) * (lit * 1.25 + 0.012);
    return vec4<f32>(c3, (1.0 - smoothstep(0.965, 1.0, r)) * mix(0.35, 1.0, lit));
}

// Curtains of light over cold country at night.
fn aurora(dir: vec3<f32>) -> vec3<f32> {
    if dir.y < 0.05 { return vec3<f32>(0.0); }
    let t = F.cam_frac.w * 0.012;
    var out = vec3<f32>(0.0);
    for (var i = 0; i < 6; i++) {
        let h = 1.0 + f32(i) * 0.09;
        let p = dir.xz / dir.y * h * 0.055;
        let w = textureSampleLevel(noise_tex, noise_smp, p + vec2<f32>(t, -t * 0.4), 0.0).r;
        let line = exp(-sq((w - 0.52) * 22.0));
        let tint = mix(vec3<f32>(0.10, 1.0, 0.62), vec3<f32>(0.55, 0.25, 1.0), f32(i) / 5.0);
        out += tint * line * (1.0 - f32(i) * 0.13);
    }
    return out * 0.16 * smoothstep(0.05, 0.30, dir.y);
}

fn sky_full(dir: vec3<f32>, detail: bool) -> vec3<f32> {
    var c = atmosphere(dir);
    let night = F.fog.w;
    let above = smoothstep(-0.02, 0.06, dir.y);
    let cinder = F.frame_index.z == 1u;
    let skyreach = F.frame_index.z == 2u;
    // Looking down between islands reveals a rolling cloud sea. Sample it
    // in world space so it moves past the player during flight.
    if skyreach && dir.y < -0.01 {
        let depth = max(80.0, world_y(vec3<f32>(0.0)) + 155.0);
        let under = world_xz(vec3<f32>(0.0)) + dir.xz * depth / max(-dir.y, 0.02);
        let swell = textureSampleLevel(noise_tex, noise_smp, under * 0.00052 + F.cam_frac.w * 0.0009, 0.0).r;
        let billow = textureSampleLevel(noise_tex, noise_smp, under * 0.002 - F.cam_frac.w * 0.0012, 0.0).g;
        let layer = smoothstep(0.31, 0.77, swell * 0.74 + billow * 0.26);
        let below = mix(F.zenith.rgb * 0.65, F.horizon.rgb * 1.26, layer);
        c = mix(c, below, smoothstep(0.01, 0.45, -dir.y));
    }
    if detail && night > 0.01 {
        c += stars(dir) * night * above;
        if skyreach { c += aurora(dir) * night; }
    }
    if detail && cinder {
        let s = dot(dir, F.sun_dir.xyz);
        let ring = smoothstep(0.991, 0.996, s) - smoothstep(0.997, 0.998, s);
        c = mix(c, vec3<f32>(0.045, 0.008, 0.02), smoothstep(0.996, 0.998, s) * above);
        c += vec3<f32>(2.8, 0.75, 0.14) * ring * above;
    } else if detail {
        let a = moon(dir, F.moon_a, vec3<f32>(0.86, 0.90, 1.0), 0.31);
        c = mix(c, c * 0.25 + a.rgb * mix(0.55, 1.5, night), a.a * above * mix(0.55, 1.0, night));
        let b = moon(dir, F.moon_b, vec3<f32>(1.0, 0.62, 0.60), 0.77);
        c = mix(c, c * 0.25 + b.rgb * mix(0.55, 1.5, night), b.a * above * mix(0.5, 1.0, night));
        let s = dot(dir, F.sun_dir.xyz);
        let disc = smoothstep(0.99955, 0.99975, s);
        c += F.glow.rgb * disc * 22.0 * smoothstep(-0.03, 0.02, dir.y);
    }
    // Two cloud decks on a gently curved ceiling.
    if dir.y > 0.012 {
        let base = 420.0 - (f32(F.cam_block.y) + F.cam_frac.y);
        if base > 20.0 {
            let t = base / (dir.y + 0.035 * (1.0 - dir.y));
            let p = world_xz(vec3<f32>(0.0)) + dir.xz * t;
            let d = cloud_density(p);
            if d > 0.0 {
                let toward = normalize(F.sun_dir.xz + vec2<f32>(0.0001)) * 95.0;
                let lit = clamp(1.0 - cloud_density(p + toward) * 0.75, 0.0, 1.0);
                let rim = pow(max(dot(dir, F.sun_dir.xyz), 0.0), 8.0);
                let day = F.light_color.rgb * 0.30 * F.sun_dir.w;
                var cc = F.ambient_up.rgb * 0.62 + F.horizon.rgb * 0.22 + day * (0.35 + 0.9 * lit) + F.glow.rgb * rim * lit * 0.55;
                cc *= 1.0 - 0.45 * F.storm.x;
                cc += vec3<f32>(0.7, 0.75, 1.0) * F.storm.z;
                let fade = smoothstep(0.012, 0.16, dir.y) * (1.0 - smoothstep(3500.0, 9000.0, t));
                c = mix(c, cc, d * fade * 0.92);
            }
        }
    }
    return c;
}

@fragment
fn fs_sky(i: VOut) -> @location(0) vec4<f32> {
    let h = F.inv_view_proj * vec4<f32>(i.ndc, 0.5, 1.0);
    let dir = normalize(h.xyz / h.w);
    if F.weather.z > 0.5 {
        return settle(fog(vec3<f32>(0.0), dir * 400.0), i.pos.xy);
    }
    return settle(sky_full(dir, true), i.pos.xy);
}
