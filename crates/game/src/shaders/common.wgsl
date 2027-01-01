// Shared by every scene shader. Positions are relative to the camera, so
// precision is the same at the origin and a million blocks away.

struct Frame {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    // Current clip space to last frame's clip space, for temporal reuse.
    reproject: mat4x4<f32>,
    shadow: array<mat4x4<f32>, 4>,
    shadow_texel: vec4<f32>,
    cam_block: vec4<i32>,
    // xyz fraction of a block, w time in seconds
    cam_frac: vec4<f32>,
    // Direction to the sun; w is its height factor 0..1
    sun_dir: vec4<f32>,
    // Dominant light, sun or moon; w is shadow strength
    light_dir: vec4<f32>,
    // rgb sunlight, w waterline skylight when shadow maps are off
    light_color: vec4<f32>,
    moon_a: vec4<f32>,
    moon_b: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    glow: vec4<f32>,
    ambient_up: vec4<f32>,
    ambient_down: vec4<f32>,
    // x density, y horizon distance, z height falloff, w night 0..1
    fog: vec4<f32>,
    // width, height, 1/width, 1/height
    viewport: vec4<f32>,
    // x wind, y cloud cover, z camera under fluid (1 water, 2 ember), w exposure
    weather: vec4<f32>,
    // x rain, y snow, z lightning, w shadow cascades in use
    storm: vec4<f32>,
    // Noise phase, history age, dimension, flags (bloom 1, sharpen 2, reflected actors 4,
    // hand 8, view through water 16, underwater shafts 32), then the world actor count in bits 8..31.
    frame_index: vec4<u32>,
    // xy sub-pixel offset in texture coordinates, z same eye, w same view
    jitter: vec4<f32>,
    // Full-screen tint: rgb and strength
    wash: vec4<f32>,
    // Line of sight through pixel (x, y), one block deep: r0 + rx * x + ry * y.
    // r0.w holds the vertical distance from the eye to the fluid surface.
    r0: vec4<f32>,
    rx: vec4<f32>,
    ry: vec4<f32>,
    // Rotation and projection of the cached landscape below the water.
    reflection: mat4x4<f32>,
    inv_reflection: mat4x4<f32>,
    // Reflected eye relative to the real eye, and world-space water level.
    mirror_eye: vec4<f32>,
    hand_reproject: mat4x4<f32>,
    // Previous frame's jittered view_proj translated to this frame's eye, for Hi-Z Pass 1.
    prev_view_proj: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_cmp: sampler_comparison;
@group(0) @binding(3) var noise_tex: texture_2d<f32>;
@group(0) @binding(4) var noise_smp: sampler;

const PI: f32 = 3.14159265;

fn sq(x: f32) -> f32 { return x * x; }

// Camera-relative position of the current fragment. Working it out here keeps
// it out of the vertex output, which tile-based GPUs write to memory.
fn rel_of(p: vec4<f32>) -> vec3<f32> {
    return (F.r0.xyz + F.rx.xyz * p.x + F.ry.xyz * p.y) / p.w;
}

// Interleaved gradient noise, shifted every frame so TAA averages it away.
fn dither(p: vec2<f32>) -> f32 {
    let q = p + 5.588238 * f32(F.frame_index.x % 64u);
    return fract(52.9829189 * fract(dot(q, vec2<f32>(0.06711056, 0.00583715))));
}

// Only the opaque pass has a second target. Keep the unblended color
// intact while the water shader refracts it into the main scene.
struct OpaqueOutput {
    @location(0) scene: vec4<f32>,
    @location(1) background: vec4<f32>,
    @location(2) moving: f32,
};

fn opaque_output(color: vec4<f32>) -> OpaqueOutput {
    return OpaqueOutput(color, color, 0.0);
}

// The scene format keeps five or six bits per channel. Noise of one step, which
// temporal smoothing averages away, hides the rounding.
fn settle(c: vec3<f32>, p: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(max(c, vec3<f32>(0.0)) * (1.0 + (dither(p) - 0.5) * vec3<f32>(0.0156, 0.0156, 0.0312)), 1.0);
}

fn hash_block(b: vec3<i32>) -> f32 {
    var h = u32(b.x) * 0x9E3779B1u ^ u32(b.y) * 0x85EBCA77u ^ u32(b.z) * 0xC2B2AE3Du;
    h ^= h >> 15u;
    h *= 0x2C1B3C6Du;
    h ^= h >> 12u;
    return f32(h & 0xFFFFu) / 65535.0;
}

// World x,z wrapped to keep noise lookups precise anywhere.
fn world_xz(rel: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(vec2<i32>(F.cam_block.x & 16383, F.cam_block.z & 16383)) + F.cam_frac.xz + rel.xz;
}
fn world_y(rel: vec3<f32>) -> f32 {
    return f32(F.cam_block.y) + F.cam_frac.y + rel.y;
}

// Sky colour without sun disc, moons, stars or clouds. Also the fog colour.
fn atmosphere(dir: vec3<f32>) -> vec3<HALF> {
    let up = clamp(dir.y, 0.0, 1.0);
    let t = HALF(1.0 - pow(1.0 - up, 3.2));
    var c = mix(vec3<HALF>(F.horizon.rgb), vec3<HALF>(F.zenith.rgb), t);
    let s = clamp(dot(dir, F.sun_dir.xyz), 0.0, 1.0);
    // Warm light gathers low around the sun. Exact multiply chain replaces 3 pow() calls.
    let low = exp(-up * 5.0);
    let s2 = s * s;
    let s4 = s2 * s2;
    let s5 = s4 * s;
    let s8 = s4 * s4;
    let s16 = s8 * s8;
    let s32 = s16 * s16;
    let s40 = s32 * s8;
    let s64 = s32 * s32;
    let s128 = s64 * s64;
    let s256 = s128 * s128;
    let s300 = s256 * s40 * s4;
    c += vec3<HALF>(F.glow.rgb) * HALF(s5 * 0.40 * low + s40 * 0.35 + s300 * 0.5);
    // Below the horizon settle into haze.
    c = mix(c, vec3<HALF>(F.horizon.rgb) * HALF(0.82), HALF(smoothstep(0.0, 0.35, -dir.y)));
    return c;
}

fn cloud_density(p: vec2<f32>) -> f32 {
    let t = F.cam_frac.w * 0.0016;
    let a = textureSampleLevel(noise_tex, noise_smp, p * 0.00038 + vec2<f32>(t, t * 0.3), 0.0).r;
    let b = textureSampleLevel(noise_tex, noise_smp, p * 0.0013 - vec2<f32>(t * 0.6, t * 0.2), 0.0).g;
    let n = a * 0.72 + b * 0.28;
    let cover = 1.0 - F.weather.y;
    return smoothstep(cover, cover + 0.22, n);
}

// Soft moving shade from the cloud layer.
fn cloud_shade(rel: vec3<f32>) -> f32 {
    let l = F.light_dir.xyz;
    let h = (420.0 - world_y(rel)) / max(l.y, 0.12);
    let p = world_xz(rel) + l.xz * h;
    return 1.0 - 0.55 * cloud_density(p);
}

fn sample_shadow(c: i32, uv: vec2<f32>, z: f32) -> f32 {
    return textureSampleCompareLevel(shadow_map, shadow_cmp, uv, c, z);
}

// Keep the matrix index constant at each call site. A dynamic loop can
// force all four matrices into private storage for each shaded pixel.
fn project_shadow(rel: vec3<f32>, n: vec3<f32>, c: i32) -> vec3<f32> {
    let texel = F.shadow_texel[c];
    return (F.shadow[c] * vec4<f32>(rel + n * texel * 1.6 + F.light_dir.xyz * texel * 0.6, 1.0)).xyz;
}

fn outside_map(p: vec3<f32>, limit: f32) -> bool {
    return max(abs(p.x), abs(p.y)) >= limit || p.z <= 0.0 || p.z >= 1.0;
}

fn sun_shadow(rel: vec3<f32>, n: vec3<f32>, px: vec2<f32>) -> f32 {
    if F.light_dir.w <= 0.0 { return 0.0; }
    let count = i32(F.storm.w);
    if count == 0 { return 1.0; }
    let noise = dither(px);
    // Dither the hand-over between cascades.
    let edge = 0.97 - noise * 0.08;
    var p = project_shadow(rel, n, 0);
    var c = 0;
    if outside_map(p, edge) {
        if count <= 1 { return 1.0; }
        p = project_shadow(rel, n, 1);
        c = 1;
        if outside_map(p, edge) {
            if count <= 2 { return 1.0; }
            p = project_shadow(rel, n, 2);
            c = 2;
            if outside_map(p, edge) {
                if count <= 3 { return 1.0; }
                p = project_shadow(rel, n, 3);
                c = 3;
                if outside_map(p, edge) { return 1.0; }
            }
        }
    }
    let uv = p.xy * vec2<f32>(0.5, -0.5) + 0.5;
    let dim = F.zenith.w;
    let a = noise * 6.2831853;
    let r = vec2<f32>(cos(a), sin(a)) * dim * 1.35;
    let q = vec2<f32>(-r.y, r.x);
    var s = sample_shadow(c, uv + r * 0.35, p.z);
    s += sample_shadow(c, uv - r, p.z);
    s += sample_shadow(c, uv + q, p.z);
    s += sample_shadow(c, uv - q * 0.7, p.z);
    return mix(1.0, s * 0.25, F.light_dir.w);
}

// One tap from the widest cascades, for land where softness cannot be seen.
fn far_shadow(rel: vec3<f32>, n: vec3<f32>) -> f32 {
    if F.light_dir.w <= 0.0 { return 0.0; }
    let count = i32(F.storm.w);
    if count <= 2 { return 1.0; }
    var p = project_shadow(rel, n, 2);
    var c = 2;
    if outside_map(p, 0.96) {
        if count <= 3 { return 1.0; }
        p = project_shadow(rel, n, 3);
        c = 3;
        if outside_map(p, 0.96) { return 1.0; }
    }
    return mix(1.0, sample_shadow(c, p.xy * vec2<f32>(0.5, -0.5) + 0.5, p.z), F.light_dir.w);
}

// Light nibbles (sun, r, g, b as 0..1) to brightness.
fn light_curve(l: HALF) -> HALF {
    return l * l * (HALF(0.35) + HALF(0.65) * l);
}

fn light_curve_v3(l: vec3<HALF>) -> vec3<HALF> {
    return l * l * (vec3<HALF>(HALF(0.35)) + HALF(0.65) * l);
}

struct Surface {
    albedo: vec3<HALF>,
    normal: vec3<HALF>,
    flat_normal: vec3<HALF>,
    light: vec4<HALF>,
    ao: HALF,
    gloss: HALF,
    glow: HALF,
    sheer: HALF,
};

// The sun seen from below the water is higher than it is in air.
// March back up that ray to locate the patch of rippling surface which
// focuses light on a sample, whether suspended in water or on the bed.
fn wet_sun() -> vec3<f32> {
    let flat = F.sun_dir.xz * 0.75;
    return vec3<f32>(flat.x, sqrt(1.0 - dot(flat, flat)), flat.y);
}

fn pool_light(p: vec2<f32>) -> vec2<f32> {
    let t = F.cam_frac.w;
    let a = textureSampleLevel(noise_tex, noise_smp, p * (1.0 / 32.0) + t * vec2<f32>(0.0035, -0.0025), 0.0);
    let b = textureSampleLevel(noise_tex, noise_smp, p.yx * (5.0 / 64.0) + t * vec2<f32>(0.0025, -0.0075), 0.0);
    // Intersect two wave trains. B has the fine lines for the seabed,
    // A is a low-pass version for integration with a much wider footprint.
    let focused = a.ba * 0.42 + b.ba * 0.38 + a.ba * b.ba * 1.1;
    return vec2<f32>(focused.x, focused.y * 0.8 + focused.x * 0.2) * (0.55 + a.g);
}

fn shade(s: Surface, rel: vec3<f32>, px: vec2<f32>) -> vec3<HALF> {
    let view = vec3<HALF>(normalize(-rel));
    let sky = light_curve(s.light.x);
    let up = s.normal.y * HALF(0.5) + HALF(0.5);
    var amb = mix(vec3<HALF>(F.ambient_down.rgb), vec3<HALF>(F.ambient_up.rgb), up) * sky;
    // A trace of light so unlit caves are dark, not black.
    amb += vec3<HALF>(HALF(0.0035), HALF(0.0045), HALF(0.0075));

    let l = vec3<HALF>(F.light_dir.xyz);
    let raw = dot(s.normal, l);
    let facing = dot(s.flat_normal, l);
    var direct = max(raw, HALF(0.0)) * HALF(smoothstep(-0.02, 0.08, f32(facing)));
    // Leaves and blades pass some light through.
    direct = mix(direct, HALF(0.42) + HALF(0.45) * max(raw, HALF(0.0)), s.sheer);
    var sun = vec3<HALF>(HALF(0.0));
    var seen = HALF(smoothstep(0.35, 0.85, f32(s.light.x)));
    let under = (F.frame_index.w & 32u) != 0u && rel.y < F.r0.w;
    if under && F.storm.w > 0.0 {
        // The discrete skylight in a water column can run out before
        // direct sunlight does. The shadow map still tests for a roof.
        let depth = F.r0.w - rel.y;
        let penetration = exp(-0.115 * depth) * (1.0 - smoothstep(24.0, 38.0, depth));
        seen = max(seen, HALF(penetration));
    }
    if direct > HALF(0.0) && seen > HALF(0.0) {
        let sh = HALF(sun_shadow(rel, vec3<f32>(s.flat_normal), px) * cloud_shade(rel)) * seen;
        let lc = vec3<HALF>(F.light_color.rgb);
        var spec = HALF(0.0);
        if s.gloss > HALF(0.0) && facing >= HALF(0.0) {
            let h = normalize(l + view);
            let p = exp2(2.0 + f32(s.gloss) * 8.0);
            spec = HALF(pow(max(f32(dot(s.normal, h)), 0.0), p) * (p + 8.0) * 0.012) * s.gloss * s.gloss;
        }
        let bv = max(dot(-view, l), HALF(0.0));
        let bv2 = bv * bv;
        let back = s.sheer * bv2 * bv2 * bv2 * HALF(0.35);
        sun = lc * (direct + spec + back) * sh;
        if under {
            let depth = F.r0.w - rel.y;
            let sun_ray = wet_sun();
            let window = world_xz(rel) + sun_ray.xz * (depth / sun_ray.y);
            let caustic = pool_light(window).x;
            let gain = HALF((caustic * 2.45 - 0.42) * smoothstep(0.0, 0.65, depth) * F.light_color.w
                * (1.0 - smoothstep(8.0, 30.0, depth)) * (1.0 - F.storm.x));
            sun *= vec3<HALF>(HALF(1.0)) + gain * vec3<HALF>(HALF(0.69), HALF(0.92), HALF(1.0));
        }
    }

    let b = light_curve_v3(s.light.yzw);
    let block = b * vec3<HALF>(HALF(1.9), HALF(1.75), HALF(1.8));
    let ao = s.ao;
    var c = s.albedo * (amb * ao + sun * mix(ao, HALF(1.0), HALF(0.6)) + block * mix(ao, HALF(1.0), HALF(0.25)));
    // Polished things mirror a little sky. Skip atmosphere() entirely on matte surfaces.
    if s.gloss > HALF(0.0) {
        let one_m = HALF(1.0) - clamp(dot(view, s.normal), HALF(0.0), HALF(1.0));
        let one_m2 = one_m * one_m;
        let rim = one_m2 * one_m2 * s.gloss;
        c += atmosphere(vec3<f32>(reflect(-view, s.normal))) * (rim * HALF(0.22) * sky * ao);
    }
    // Eyes adapted to daylight barely notice a glowing crystal.
    c += s.albedo * s.glow * mix(HALF(2.6), HALF(1.05), HALF(F.sun_dir.w) * sky);
    return c;
}

fn water_fog(c: vec3<HALF>, path: f32, drop: f32) -> vec3<HALF> {
    let depth = max(F.r0.w - drop * 0.5, 0.0);
    let top = vec3<HALF>(HALF(0.024), HALF(0.235), HALF(0.35));
    let deep = vec3<HALF>(HALF(0.004), HALF(0.021), HALF(0.060));
    let tint = mix(deep, top, HALF(exp(-0.057 * depth))) * (vec3<HALF>(F.ambient_up.rgb) * HALF(0.77) + HALF(0.017));
    // Keep nearby reds and the view through shallow water. At long range
    // the warmer wavelengths disappear first, then the greens.
    return mix(tint, c, vec3<HALF>(exp(-path * vec3<f32>(0.104, 0.042, 0.032))));
}

fn fog(c: vec3<HALF>, rel: vec3<f32>) -> vec3<HALF> {
    let d = length(rel);
    let dir = rel / max(d, 0.001);
    if F.weather.z > 1.5 {
        return mix(vec3<HALF>(HALF(1.6), HALF(0.36), HALF(0.04)), c, HALF(exp(-d * 1.1)));
    }
    if F.weather.z > 0.5 && rel.y <= F.r0.w {
        return water_fog(c, d, rel.y);
    }
    // Haze thins with altitude. Precomputed eye-altitude factor lives in F.horizon.w.
    let k = F.fog.z;
    let dy = rel.y * k;
    let vertical = select(dy, 1.0, abs(dy) < 0.001);
    let fall = F.horizon.w * select((1.0 - exp(-dy)) / vertical, 1.0, abs(dy) < 0.001);
    let air = d * fall;
    var f = 1.0 - exp(-pow(air * F.fog.x, 1.35));
    let islands = F.frame_index.z == 2u;
    let valley = sq(select(air * (1.0 / 900.0), d * (1.0 / 650.0), islands));
    f += (1.0 - f) * select(0.28, 0.94, islands) * valley / (1.0 + valley);
    f = max(f, smoothstep(F.fog.y * 0.80, F.fog.y * 0.985, d));
    let haze = atmosphere(normalize(vec3<f32>(dir.x, max(dir.y, 0.015), dir.z)));
    let lit = mix(c, haze, HALF(clamp(f, 0.0, 1.0)));
    if F.weather.z > 0.5 {
        let rise = sqrt(1.0 - (1.0 - sq(dir.y)) * sq(3.0 / 4.0));
        return water_fog(lit, F.r0.w / rise, F.r0.w);
    }
    return lit;
}

fn settle_half(c: vec3<HALF>, p: vec2<f32>) -> vec4<f32> {
    let d = HALF(dither(p) - 0.5);
    let out = max(c, vec3<HALF>(HALF(0.0))) * (vec3<HALF>(HALF(1.0)) + d * vec3<HALF>(HALF(0.0156), HALF(0.0156), HALF(0.0312)));
    return vec4<f32>(vec3<f32>(out), 1.0);
}

fn mirror_origin() -> vec3<f32> {
    return vec3<f32>(0.0, 2.0 * (F.mirror_eye.w - world_y(vec3<f32>(0.0))), 0.0);
}

fn mirror_visible(rel: vec3<f32>) -> bool {
    let height = world_y(rel) - F.mirror_eye.w;
    return select(height, -height, F.weather.z > 0.5) >= -0.002;
}

fn reflected_fog(color: vec3<HALF>, rel: vec3<f32>, eye: vec3<f32>) -> vec3<HALF> {
    let path = rel - eye;
    if F.weather.z > 0.5 {
        // Both legs of the ray lie in water. Integrate the average depth
        // along the two segments, which meet at the bright surface.
        let start = F.r0.w;
        let end = max(0.0, start - rel.y);
        let rise = rel.y + 2.0 * start * end / max(0.001, start + end);
        return water_fog(color, length(path), rise);
    }
    return fog(color, path);
}
