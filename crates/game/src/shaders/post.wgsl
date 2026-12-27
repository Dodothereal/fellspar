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
    if F.frame_index.y == 0u { return vec4<f32>(cur, 1.0); }

    let x0 = max(px.x - 1, 0);
    let y0 = max(px.y - 1, 0);
    let x1 = min(px.x + 1, hi.x);
    let y1 = min(px.y + 1, hi.y);
    var here = i.uv;
    var prev: vec3<f32>;
    if F.jitter.w > 0.5 {
        // With identical views, the cubic filter lands on the texel centre.
        prev = textureLoad(aux, px, 0).rgb;
    } else {
        var near = textureLoad(depth_tex, px, 0);
        // Translation causes parallax. Follow the closest surface on
        // silhouettes. Pure rotation only needs to separate the hand.
        if F.jitter.z < 0.5 {
            near = max(near, textureLoad(depth_tex, vec2<i32>(x0, y0), 0));
            near = max(near, textureLoad(depth_tex, vec2<i32>(x1, y0), 0));
            near = max(near, textureLoad(depth_tex, vec2<i32>(x0, y1), 0));
            near = max(near, textureLoad(depth_tex, vec2<i32>(x1, y1), 0));
        }
        if near > 0.9 {
            prev = textureLoad(aux, px, 0).rgb;
        } else {
            let ndc = i.uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
            let q = F.reproject * vec4<f32>(ndc, max(near, 1e-7), 1.0);
            here = q.xy / q.w * vec2<f32>(0.5, -0.5) + 0.5 + F.jitter.xy;
            if q.w <= 0.0 || any(here < vec2<f32>(0.0)) || any(here > vec2<f32>(1.0)) {
                return vec4<f32>(cur, 1.0);
            }
            prev = history(here);
        }
    }

    // Fixed taps keep the nine samples in registers. Reuse the centre.
    let c = squash(cur);
    let a0 = ycocg(c);
    let a1 = ycocg(squash(textureLoad(src, vec2<i32>(x1, px.y), 0).rgb));
    let a2 = ycocg(squash(textureLoad(src, vec2<i32>(x0, px.y), 0).rgb));
    let a3 = ycocg(squash(textureLoad(src, vec2<i32>(px.x, y1), 0).rgb));
    let a4 = ycocg(squash(textureLoad(src, vec2<i32>(px.x, y0), 0).rgb));
    let a5 = ycocg(squash(textureLoad(src, vec2<i32>(x1, y1), 0).rgb));
    let a6 = ycocg(squash(textureLoad(src, vec2<i32>(x0, y1), 0).rgb));
    let a7 = ycocg(squash(textureLoad(src, vec2<i32>(x1, y0), 0).rgb));
    let a8 = ycocg(squash(textureLoad(src, vec2<i32>(x0, y0), 0).rgb));
    let m1 = (a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8) / 9.0;
    let m2 = a0*a0 + a1*a1 + a2*a2 + a3*a3 + a4*a4 + a5*a5 + a6*a6 + a7*a7 + a8*a8;
    let dev = sqrt(max(m2 / 9.0 - m1 * m1, vec3<f32>(0.0)));
    var old = ycocg(squash(prev));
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
    var c: vec3<f32>;
    if (F.frame_index.w & 2u) == 0u {
        // At native resolution without TAA, keep the exact source texel.
        // No neighbour reads or artificial halos on fine details.
        c = textureLoad(src, vec2<i32>(i.pos.xy), 0).rgb;
    } else {
        let px = vec2<i32>(i.uv * F.viewport.xy);
        let hi = vec2<i32>(F.viewport.xy) - 1;
        c = textureSampleLevel(src, src_smp, i.uv, 0.0).rgb;
        let n = textureLoad(src, vec2<i32>(px.x, max(px.y - 1, 0)), 0).rgb;
        let s = textureLoad(src, vec2<i32>(px.x, min(px.y + 1, hi.y)), 0).rgb;
        let e = textureLoad(src, vec2<i32>(min(px.x + 1, hi.x), px.y), 0).rgb;
        let w = textureLoad(src, vec2<i32>(max(px.x - 1, 0), px.y), 0).rgb;
        let lo = min(c, min(min(n, s), min(e, w)));
        let up = max(c, max(max(n, s), max(e, w)));
        c = clamp(c + (c * 4.0 - n - s - e - w) * 0.16, lo, up);
    }
    if (F.frame_index.w & 1u) != 0u {
        let bloom = textureSampleLevel(aux, src_smp, i.uv, 0.0).rgb;
        c = mix(c, bloom, 0.055);
    }
    c *= F.weather.w;
    let v = i.uv - 0.5;
    c *= 1.0 - dot(v, v) * 0.34;
    // Wash gathers at the edges of sight first.
    if F.wash.w > 0.0 {
        let ring = smoothstep(0.05, 0.75, length(v) * 1.2);
        c = mix(c, F.wash.rgb, F.wash.w * mix(ring, 1.0, smoothstep(0.6, 1.0, F.wash.w)));
    }
    c = film(max(c, vec3<f32>(0.0)));
    // A touch of dither hides banding in the evening sky.
    c += (dither(i.pos.xy) - 0.5) / 255.0;
    return vec4<f32>(c, 1.0);
}
