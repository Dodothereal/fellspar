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
@group(1) @binding(4) var moving_tex: texture_2d<f32>;

fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
fn ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(c, vec3<f32>(0.25, 0.5, 0.25)), dot(c, vec3<f32>(0.5, 0.0, -0.5)), dot(c, vec3<f32>(-0.25, 0.5, -0.25)));
}
// A neighbour only needs YCoCg. Fold the highlight compression into
// the common scale of its three channels.
fn neighbour(p: vec2<i32>) -> vec3<f32> {
    let c = textureLoad(src, p, 0).rgb;
    let rb = c.r + c.b;
    let g = c.g + c.g;
    return vec3<f32>(g + rb, 2.0 * (c.r - c.b), g - rb) * (0.25 / (1.0 + lum(c)));
}
fn rgb(c: vec3<f32>) -> vec3<f32> {
    let t = c.x - c.z;
    return vec3<f32>(t + c.y, c.x + c.z, t - c.y);
}
// Compress highlights so one bright sample cannot dominate the average.
fn squash(c: vec3<f32>) -> vec3<f32> { return c / (1.0 + lum(c)); }
fn unsquash(c: vec3<f32>) -> vec3<f32> { return c / max(1.0 - lum(c), 1e-4); }

// Sharper than bilinear history lookup, five taps.
fn history(uv: vec2<f32>, subject: bool) -> vec4<f32> {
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
    let up = textureSampleLevel(aux, src_smp, vec2<f32>(t12.x, t0.y), 0.0);
    let left = textureSampleLevel(aux, src_smp, vec2<f32>(t0.x, t12.y), 0.0);
    let center = textureSampleLevel(aux, src_smp, t12, 0.0);
    let right = textureSampleLevel(aux, src_smp, vec2<f32>(t3.x, t12.y), 0.0);
    let down = textureSampleLevel(aux, src_smp, vec2<f32>(t12.x, t3.y), 0.0);
    var s = vec4<f32>(0.0);
    s += vec4<f32>(up.rgb, 1.0) * w12.x * w0.y;
    s += vec4<f32>(left.rgb, 1.0) * w0.x * w12.y;
    s += vec4<f32>(center.rgb, 1.0) * w12.x * w12.y;
    s += vec4<f32>(right.rgb, 1.0) * w3.x * w12.y;
    s += vec4<f32>(down.rgb, 1.0) * w12.x * w3.y;
    // Keep the depth tag free of the cubic filter's negative lobes.
    // Reject a landscape sample if any tap touched a hand or animal.
    let outer = max(max(left.a, right.a), max(up.a, down.a));
    let tag = select(max(center.a, outer), center.a, subject);
    return vec4<f32>(max(s.rgb / s.w, vec3<f32>(0.0)), tag);
}

@fragment
fn fs_taa(i: POut) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(floor(i.pos.xy));
    let hi = vec2<i32>(F.viewport.xy) - 1;
    // A helper fragment just outside an odd-width target contributes
    // the repeated edge texel, but retains its own pixel parity.
    let px = clamp(pixel, vec2<i32>(0), hi);
    let cur = textureLoad(src, px, 0).rgb;
    // Hand vertices occupy the top 8% of the depth range (vs_actor).
    // Save their uncompressed reverse depth in spare history alpha, so
    // vacated pixels can't drag the blade across the landscape.
    let has_hand = (F.frame_index.w & 8u) != 0u;
    var depth = 0.0;
    if has_hand || F.jitter.w < 0.5 { depth = textureLoad(depth_tex, px, 0); }
    // The marker for moving world geometry sits outside both the hand's
    // depth interval (0, 1] and the background (0). Keep the old tags
    // readable even if the last moving object left the screen this frame.
    let moving = (F.frame_index.w >> 8u) != 0u && textureLoad(moving_tex, px, 0).r > 0.5;
    let grip = select(0.0, max(0.0, (depth - 0.92) * 12.5), has_hand && !moving);
    let tag = select(grip, 2.0, moving);
    if F.frame_index.y == 0u { return vec4<f32>(cur, tag); }

    let x0 = max(px.x - 1, 0);
    let y0 = max(px.y - 1, 0);
    let x1 = min(px.x + 1, hi.x);
    let y1 = min(px.y + 1, hi.y);
    var blend = 0.07;
    var valid = true;
    var prev: vec4<f32>;
    if F.jitter.w > 0.5 && grip == 0.0 {
        // With identical views, the cubic filter lands on the texel centre.
        prev = textureLoad(aux, px, 0);
    } else {
        let ndc = i.uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
        var q: vec4<f32>;
        if grip > 0.0 {
            q = F.hand_reproject * vec4<f32>(ndc, grip, 1.0);
        } else {
            // Translation causes parallax. Follow the closest surface on
            // silhouettes, excluding the moving first-person model.
            var near = depth;
            if F.jitter.z < 0.5 {
                near = max(near, textureLoad(depth_tex, vec2<i32>(x0, y0), 0));
                near = max(near, textureLoad(depth_tex, vec2<i32>(x1, y0), 0));
                near = max(near, textureLoad(depth_tex, vec2<i32>(x0, y1), 0));
                near = max(near, textureLoad(depth_tex, vec2<i32>(x1, y1), 0));
                near = select(near, depth, near > 0.92 && has_hand);
            }
            q = F.reproject * vec4<f32>(ndc, max(near, 1e-7), 1.0);
        }
        let here = q.xy / max(1e-7, q.w) * vec2<f32>(0.5, -0.5) + 0.5 + F.jitter.xy;
        if q.w <= 0.0 || any(here < vec2<f32>(0.0)) || any(here > vec2<f32>(1.0)) {
            valid = false;
        } else {
            prev = history(here, tag > 0.0);
            let speed = length((here - i.uv) * F.viewport.xy);
            if grip > 0.0 {
                let expected = q.z / q.w;
                valid = prev.a > 0.0 && abs(prev.a - expected) < max(0.001, 0.035 * expected);
                blend = mix(0.10, 0.48, clamp(speed * 0.10, 0.0, 1.0));
            } else {
                blend = mix(0.07, 0.22, clamp(speed * 0.08, 0.0, 1.0));
            }
        }
    }
    if moving {
        // Keep a short history on moving plumage and fur, only when
        // the centre tap still covers the subject.
        valid = valid && prev.a > 1.95;
        blend = 0.45;
    } else if tag == 0.0 && prev.a > 0.0 {
        valid = false;
    }

    // Two horizontally adjacent pixels share two columns of their
    // 3x3 neighbourhoods. Alternating signs turn a fine difference
    // into the sum of the two columns, regardless of pair alignment.
    // Even a rejected pixel must supply its column to a valid partner.
    let phase = f32(pixel.x & 1) * 2.0 - 1.0;
    let pair = dpdxFine(select(0.0, phase, valid));
    // The pair is zero only when both reject. Its sign is the right pixel's phase.
    let direction = select(-1.0, 1.0, pair > 0.0);
    let c = squash(cur);
    var column = vec3<f32>(0.0);
    var squares = vec3<f32>(0.0);
    if pair != 0.0 {
        let middle = ycocg(c);
        let top = neighbour(vec2<i32>(px.x, y0));
        let bottom = neighbour(vec2<i32>(px.x, y1));
        column = middle + top + bottom;
        squares = middle*middle + top*top + bottom*bottom;
    }
    let sum = dpdxFine(column * phase) * direction;
    let sum2 = dpdxFine(squares * phase) * direction;
    if !valid { return vec4<f32>(cur, tag); }

    // Only the outside column is private to this pixel.
    let edge = select(x0, x1, phase * direction > 0.0);
    let middle = neighbour(vec2<i32>(edge, px.y));
    let top = neighbour(vec2<i32>(edge, y0));
    let bottom = neighbour(vec2<i32>(edge, y1));
    let m1 = (sum + middle + top + bottom) / 9.0;
    let m2 = sum2 + middle*middle + top*top + bottom*bottom;
    let dev = sqrt(max(m2 / 9.0 - m1 * m1, vec3<f32>(0.0)));
    var old = ycocg(squash(prev.rgb));
    let ext = dev * 1.35 + 0.0015;
    // Pull stale history toward the current neighbourhood instead of clamping hard.
    let off = old - m1;
    let k = max(max(abs(off.x) / ext.x, abs(off.y) / ext.y), max(abs(off.z) / ext.z, 1.0));
    old = m1 + off / k;
    return vec4<f32>(unsquash(mix(rgb(old), c, blend)), tag);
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
    // The four diagonals share a half-texel origin.
    let uv = i.uv - 0.5 / vec2<f32>(textureDimensions(src));
    var c = textureSampleLevel(src, src_smp, i.uv, 0.0, vec2<i32>(-1, 0)).rgb;
    c += textureSampleLevel(src, src_smp, i.uv, 0.0, vec2<i32>(1, 0)).rgb;
    c += textureSampleLevel(src, src_smp, i.uv, 0.0, vec2<i32>(0, -1)).rgb;
    c += textureSampleLevel(src, src_smp, i.uv, 0.0, vec2<i32>(0, 1)).rgb;
    c += textureSampleLevel(src, src_smp, uv, 0.0).rgb * 2.0;
    c += textureSampleLevel(src, src_smp, uv, 0.0, vec2<i32>(1, 0)).rgb * 2.0;
    c += textureSampleLevel(src, src_smp, uv, 0.0, vec2<i32>(0, 1)).rgb * 2.0;
    c += textureSampleLevel(src, src_smp, uv, 0.0, vec2<i32>(1, 1)).rgb * 2.0;
    return vec4<f32>(c / 12.0, 1.0);
}

// Filmic curve with a straight middle, so painted colours survive.
fn film(x: vec3<f32>) -> vec3<f32> {
    const p = 1.0;
    const a = 1.02;
    const m = 0.24;
    const l = 0.42;
    const c = 1.24;
    const l0 = (p - m) * l / a;
    const s0 = m + l0;
    const s1 = m + a * l0;
    const c2 = a * p / (p - s1);
    // Fold the constant factors into the toe scale and shoulder exponent.
    const toe_scale = pow(m, 1.0 - c);
    const slope = -c2 / p;
    const bias = log(p - s1) - slope * s0;
    let w = smoothstep(vec3<f32>(0.0), vec3<f32>(m), x);
    let toe = toe_scale * pow(x, vec3<f32>(c));
    let shoulder = p - exp(slope * x + bias);
    let mid = a * x + (m - a * m);
    return select(mix(toe, mid, w), shoulder, x >= vec3<f32>(s0));
}

@fragment
fn fs_final(i: POut) -> @location(0) vec4<f32> {
    var c: vec3<f32>;
    if (F.frame_index.w & 2u) == 0u {
        // At native resolution without TAA, keep the exact source texel.
        // No neighbour reads or artificial halos on fine details.
        c = textureLoad(src, vec2<i32>(i.pos.xy), 0).rgb;
    } else {
        // Keep the centre bilinear at fractional scales. Offsets from
        // the containing texel centre use the sampler's edge clamp.
        let centre = (floor(i.uv * F.viewport.xy) + 0.5) * F.viewport.zw;
        c = textureSampleLevel(src, src_smp, i.uv, 0.0).rgb;
        let n = textureSampleLevel(src, src_smp, centre, 0.0, vec2<i32>(0, -1)).rgb;
        let s = textureSampleLevel(src, src_smp, centre, 0.0, vec2<i32>(0, 1)).rgb;
        let e = textureSampleLevel(src, src_smp, centre, 0.0, vec2<i32>(1, 0)).rgb;
        let w = textureSampleLevel(src, src_smp, centre, 0.0, vec2<i32>(-1, 0)).rgb;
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
