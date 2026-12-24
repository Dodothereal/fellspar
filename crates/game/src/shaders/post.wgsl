struct POut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> POut {
    let p = vec2<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    var o: POut;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.uv = p * vec2<f32>(0.5, -0.5) + 0.5;
    return o;
}

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var src_smp: sampler;
@group(1) @binding(2) var aux: texture_2d<f32>;
@group(1) @binding(3) var depth_tex: texture_depth_2d;

fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
fn ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(c, vec3<f32>(0.25, 0.5, 0.25)), dot(c, vec3<f32>(0.5, 0.0, -0.5)), dot(c, vec3<f32>(-0.25, 0.5, -0.25)));
}
fn rgb(c: vec3<f32>) -> vec3<f32> {
    let t = c.x - c.z;
    return vec3<f32>(t + c.y, c.x + c.z, t - c.y);
}
// Compress highlights so one bright sample cannot dominate the average.
fn squash(c: vec3<f32>) -> vec3<f32> { return c / (1.0 + lum(c)); }
fn unsquash(c: vec3<f32>) -> vec3<f32> { return c / max(1.0 - lum(c), 1e-4); }

// Sharper than bilinear history lookup, five taps.
fn history(uv: vec2<f32>) -> vec3<f32> {
    let size = F.viewport.xy;
    let p = uv * size;
    let c = floor(p - 0.5) + 0.5;
    let f = p - c;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t0 = (c - 1.0) / size;
    let t3 = (c + 2.0) / size;
    let t12 = (c + w2 / w12) / size;
    var s = vec4<f32>(0.0);
    s += vec4<f32>(textureSampleLevel(aux, src_smp, vec2<f32>(t12.x, t0.y), 0.0).rgb, 1.0) * w12.x * w0.y;
    s += vec4<f32>(textureSampleLevel(aux, src_smp, vec2<f32>(t0.x, t12.y), 0.0).rgb, 1.0) * w0.x * w12.y;
    s += vec4<f32>(textureSampleLevel(aux, src_smp, t12, 0.0).rgb, 1.0) * w12.x * w12.y;
    s += vec4<f32>(textureSampleLevel(aux, src_smp, vec2<f32>(t3.x, t12.y), 0.0).rgb, 1.0) * w3.x * w12.y;
    s += vec4<f32>(textureSampleLevel(aux, src_smp, vec2<f32>(t12.x, t3.y), 0.0).rgb, 1.0) * w12.x * w3.y;
    return max(s.rgb / s.w, vec3<f32>(0.0));
}

@fragment
fn fs_taa(i: POut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.pos.xy);
    let hi = vec2<i32>(F.viewport.xy) - 1;
    let cur = textureLoad(src, px, 0).rgb;
    // Neighbourhood from a cross plus corners; depth from the corners alone.
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var at = array<vec2<i32>, 9>(
        vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1),
        vec2<i32>(1, 1), vec2<i32>(-1, 1), vec2<i32>(1, -1), vec2<i32>(-1, -1));
    var near = textureLoad(depth_tex, px, 0);
    for (var k = 0; k < 9; k++) {
        let q = clamp(px + at[k], vec2<i32>(0), hi);
        let c = ycocg(squash(textureLoad(src, q, 0).rgb));
        m1 += c;
        m2 += c * c;
        // Follow the nearest surface so edges keep their history.
        if k > 4 { near = max(near, textureLoad(depth_tex, q, 0)); }
    }
    m1 /= 9.0;
    let dev = sqrt(max(m2 / 9.0 - m1 * m1, vec3<f32>(0.0)));
    let ndc = vec2<f32>(i.uv.x * 2.0 - 1.0, 1.0 - i.uv.y * 2.0);
    let h = F.inv_view_proj * vec4<f32>(ndc, max(near, 1e-7), 1.0);
    let q = F.reproject * vec4<f32>(h.xyz / h.w, 1.0);
    let puv = q.xy / q.w * vec2<f32>(0.5, -0.5) + 0.5 + F.jitter.xy;
    // The hand moves with the eye, so its history is where it already is.
    let here = select(puv, i.uv, near > 0.9);
    let c = squash(cur);
    if F.frame_index.y == 0u || q.w <= 0.0 || any(here < vec2<f32>(0.0)) || any(here > vec2<f32>(1.0)) {
        return vec4<f32>(cur, 1.0);
    }
    var old = ycocg(squash(history(here)));
    let ext = dev * 1.35 + 0.0015;
    // Pull stale history toward the current neighbourhood instead of clamping hard.
    let off = old - m1;
    let k = max(max(abs(off.x) / ext.x, abs(off.y) / ext.y), max(abs(off.z) / ext.z, 1.0));
    old = m1 + off / k;
    let speed = length((here - i.uv) * F.viewport.xy);
    let a = mix(0.07, 0.22, clamp(speed * 0.08, 0.0, 1.0));
    return vec4<f32>(unsquash(mix(rgb(old), c, a)), 1.0);
}

@fragment
fn fs_down(i: POut) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    var c = textureSampleLevel(src, src_smp, i.uv, 0.0).rgb * 4.0;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(-1.0, -1.0), 0.0).rgb;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(1.0, -1.0), 0.0).rgb;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(-1.0, 1.0), 0.0).rgb;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(1.0, 1.0), 0.0).rgb;
    return vec4<f32>(min(c / 8.0, vec3<f32>(24.0)), 1.0);
}

@fragment
fn fs_up(i: POut) -> @location(0) vec4<f32> {
    let t = 0.5 / vec2<f32>(textureDimensions(src));
    var c = textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(-2.0, 0.0), 0.0).rgb;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(2.0, 0.0), 0.0).rgb;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(0.0, -2.0), 0.0).rgb;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(0.0, 2.0), 0.0).rgb;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(-1.0, -1.0), 0.0).rgb * 2.0;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(1.0, -1.0), 0.0).rgb * 2.0;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(-1.0, 1.0), 0.0).rgb * 2.0;
    c += textureSampleLevel(src, src_smp, i.uv + t * vec2<f32>(1.0, 1.0), 0.0).rgb * 2.0;
    return vec4<f32>(c / 12.0, 1.0);
}

// Filmic curve with a straight middle, so painted colours survive.
fn film(x: vec3<f32>) -> vec3<f32> {
    let p = 1.0;
    let a = 1.02;
    let m = 0.24;
    let l = 0.42;
    let c = 1.24;
    let l0 = (p - m) * l / a;
    let s0 = m + l0;
    let s1 = m + a * l0;
    let c2 = a * p / (p - s1);
    let w0 = 1.0 - smoothstep(vec3<f32>(0.0), vec3<f32>(m), x);
    let w2 = step(vec3<f32>(s0), x);
    let w1 = 1.0 - w0 - w2;
    let toe = m * pow(x / m, vec3<f32>(c));
    let shoulder = p - (p - s1) * exp(-c2 * (x - s0) / p);
    let mid = m + a * (x - m);
    return toe * w0 + mid * w1 + shoulder * w2;
}

@fragment
fn fs_final(i: POut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.uv * F.viewport.xy);
    let hi = vec2<i32>(F.viewport.xy) - 1;
    var c = textureSampleLevel(src, src_smp, i.uv, 0.0).rgb;
    // Restore the bite that temporal smoothing takes away.
    let n = textureLoad(src, clamp(px + vec2<i32>(0, -1), vec2<i32>(0), hi), 0).rgb;
    let s = textureLoad(src, clamp(px + vec2<i32>(0, 1), vec2<i32>(0), hi), 0).rgb;
    let e = textureLoad(src, clamp(px + vec2<i32>(1, 0), vec2<i32>(0), hi), 0).rgb;
    let w = textureLoad(src, clamp(px + vec2<i32>(-1, 0), vec2<i32>(0), hi), 0).rgb;
    let lo = min(c, min(min(n, s), min(e, w)));
    let up = max(c, max(max(n, s), max(e, w)));
    c = clamp(c + (c * 4.0 - n - s - e - w) * 0.16, lo, up);
    let bloom = textureSampleLevel(aux, src_smp, i.uv, 0.0).rgb;
    c = mix(c, bloom, 0.055);
    c *= F.weather.w;
    let v = i.uv - 0.5;
    c *= 1.0 - dot(v, v) * 0.34;
    // Wash gathers at the edges of sight first.
    let ring = smoothstep(0.05, 0.75, length(v) * 1.2);
    c = mix(c, F.wash.rgb, F.wash.w * mix(ring, 1.0, smoothstep(0.6, 1.0, F.wash.w)));
    c = film(max(c, vec3<f32>(0.0)));
    // A touch of dither hides banding in the evening sky.
    c += (dither(i.pos.xy) - 0.5) / 255.0;
    return vec4<f32>(c, 1.0);
}
