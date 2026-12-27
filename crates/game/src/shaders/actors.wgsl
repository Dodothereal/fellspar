// Boxes with their own transforms: creatures, held things, debris, outlines.

struct Actor {
    r0: vec4<f32>,
    r1: vec4<f32>,
    r2: vec4<f32>,
    light: vec4<f32>,
    // tint rgba8, flags, six 10-bit layers
    tint: u32,
    flags: u32,
    layers: vec2<u32>,
    // offset and scale of the texture window
    uv: vec4<f32>,
};
// Flags: 1 card (front and back only), 2 first person, 4 unlit, 8 full-face
// texture, 16 extruded icon, bits 8..16 added glow, bits 16..24 hurt flash.

@group(1) @binding(0) var<storage, read> actors: array<Actor>;
@group(1) @binding(1) var art_tex: texture_2d_array<f32>;
@group(1) @binding(2) var sur_tex: texture_2d_array<f32>;
@group(1) @binding(3) var art_smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) @interpolate(flat) id: u32,
    @location(4) @interpolate(flat) layer: u32,
    @location(5) tangent: vec3<f32>,
};

struct Corner { p: vec3<f32>, n: vec3<f32>, t: vec3<f32>, uv: vec2<f32>, face: u32 };

fn corner(v: u32) -> Corner {
    let face = v / 6u;
    // Two triangles: 0 1 2, 2 1 3
    var idx = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let c = idx[v % 6u];
    let u = f32(c & 1u);
    let w = f32(c >> 1u);
    let s = select(-1.0, 1.0, (face & 1u) == 0u);
    var o: Corner;
    o.face = face;
    // Mirror so every face winds outward.
    let flip = face == 0u || face == 2u || face == 5u;
    let a = select(u, w, flip) - 0.5;
    let b = select(w, u, flip) - 0.5;
    switch face >> 1u {
        case 0u: { o.p = vec3<f32>(s * 0.5, b, a); o.n = vec3<f32>(s, 0.0, 0.0); o.t = vec3<f32>(0.0, 0.0, 1.0); o.uv = vec2<f32>(a, -b); }
        case 1u: { o.p = vec3<f32>(a, s * 0.5, b); o.n = vec3<f32>(0.0, s, 0.0); o.t = vec3<f32>(1.0, 0.0, 0.0); o.uv = vec2<f32>(a, b); }
        default: { o.p = vec3<f32>(a, b, s * 0.5); o.n = vec3<f32>(0.0, 0.0, s); o.t = vec3<f32>(1.0, 0.0, 0.0); o.uv = vec2<f32>(a, -b); }
    }
    return o;
}

fn layer_of(a: Actor, f: u32) -> u32 {
    if f < 3u { return a.layers.x >> (f * 10u) & 1023u; }
    return a.layers.y >> ((f - 3u) * 10u) & 1023u;
}

fn place(a: Actor, c: Corner) -> vec3<f32> {
    let p = vec4<f32>(c.p, 1.0);
    return vec3<f32>(dot(a.r0, p), dot(a.r1, p), dot(a.r2, p));
}

@vertex
fn vs_actor(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> VOut {
    let a = actors[i];
    let c = corner(v);
    var o: VOut;
    o.rel = place(a, c);
    // Columns carry the box size, so dividing by length squared undoes stretch.
    let x = vec3<f32>(a.r0.x, a.r1.x, a.r2.x);
    let y = vec3<f32>(a.r0.y, a.r1.y, a.r2.y);
    let z = vec3<f32>(a.r0.z, a.r1.z, a.r2.z);
    let sx = length(x);
    let sy = length(y);
    let sz = length(z);
    o.normal = normalize(x / max(sx * sx, 1e-9) * c.n.x + y / max(sy * sy, 1e-9) * c.n.y + z / max(sz * sz, 1e-9) * c.n.z);
    o.tangent = normalize(x * c.t.x + y * c.t.y + z * c.t.z + vec3<f32>(1e-6, 0.0, 0.0));
    var span = vec2<f32>(1.0);
    if (a.flags & 8u) == 0u {
        // Texture density follows real size instead of stretching.
        if c.face < 2u { span = vec2<f32>(sz, sy); } else if c.face < 4u { span = vec2<f32>(sx, sz); } else { span = vec2<f32>(sx, sy); }
    }
    o.uv = a.uv.xy + (c.uv * span) * a.uv.zw;
    if (a.flags & 8u) != 0u { o.uv = a.uv.xy + (c.uv + 0.5) * a.uv.zw; }
    o.id = i;
    o.layer = layer_of(a, c.face);
    if (a.flags & 2u) != 0u {
        if (a.flags & 16u) != 0u && c.face < 4u {
            // Project the cut face onto the icon, just inside the last
            // opaque texel. The colour continues around the entire rim.
            let edge = vec2<f32>(c.p.x, -c.p.y) - vec2<f32>(c.n.x, -c.n.y) * 0.008;
            o.uv = a.uv.xy + (edge + 0.5) * a.uv.zw;
        }
        o.pos = H.hand_proj * vec4<f32>(o.rel, 1.0);
        // Always in front of the world.
        o.pos.z = o.pos.z * 0.08 + o.pos.w * 0.92;
        o.rel = (H.hand_to_world * vec4<f32>(o.rel, 0.0)).xyz;
        o.normal = (H.hand_to_world * vec4<f32>(o.normal, 0.0)).xyz;
        o.tangent = (H.hand_to_world * vec4<f32>(o.tangent, 0.0)).xyz;
    } else {
        o.pos = F.view_proj * vec4<f32>(o.rel, 1.0);
    }
    if (a.flags & 1u) != 0u && c.face < 4u { o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}

struct Hand { hand_proj: mat4x4<f32>, hand_to_world: mat4x4<f32> };
@group(1) @binding(4) var<uniform> H: Hand;

@fragment
fn fs_actor(i: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let col = textureSample(art_tex, art_smp, i.uv, i.layer);
    let sur = textureSample(sur_tex, art_smp, i.uv, i.layer);
    let a = actors[i.id];
    let tint = unpack4x8unorm(a.tint);
    if col.a * tint.a < 0.42 { discard; }
    let base = col.rgb * pow(tint.rgb, vec3<f32>(2.2));
    if (a.flags & 4u) != 0u { return settle(fog(base, i.rel), i.pos.xy); }
    var s: Surface;
    s.albedo = base;
    s.flat_normal = normalize(i.normal) * select(-1.0, 1.0, front);
    let bit = cross(s.flat_normal, normalize(i.tangent));
    let nm = (sur.xy * 2.0 - 1.0) * 0.8;
    s.normal = normalize(s.flat_normal + i.tangent * nm.x - bit * nm.y);
    s.light = a.light;
    s.ao = 0.82 + 0.18 * s.flat_normal.y;
    s.gloss = sur.z;
    s.glow = sur.w + f32(a.flags >> 8u & 255u) / 255.0;
    s.sheer = 0.0;
    var c = shade(s, i.rel, i.pos.xy);
    let hurt = f32(a.flags >> 16u & 255u) / 255.0;
    c = mix(c, vec3<f32>(1.0, 0.12, 0.08) * (0.25 + lum1(c)), hurt * 0.65);
    if (a.flags & 2u) != 0u {
        // A little sky bounce keeps the near side of the grip legible
        // when the sun is behind it, without illuminating a dark cave.
        let bounce = F.ambient_up.rgb * light_curve(s.light.x) * 0.21;
        return settle(c + base * bounce, i.pos.xy);
    }
    return settle(fog(c, i.rel), i.pos.xy);
}

fn lum1(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }

struct Cascade { matrix: mat4x4<f32> };
@group(2) @binding(0) var<uniform> C: Cascade;
struct SOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) layer: u32 };

@vertex
fn vs_actor_shadow(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> SOut {
    let a = actors[i];
    let c = corner(v);
    var o: SOut;
    o.pos = C.matrix * vec4<f32>(place(a, c), 1.0);
    o.pos.z = max(o.pos.z, 0.0);
    o.uv = a.uv.xy + (c.uv + select(0.0, 0.5, (a.flags & 8u) != 0u)) * a.uv.zw;
    o.layer = layer_of(a, c.face);
    // Hands, outlines and flat edges throw no shadow.
    if (a.flags & 6u) != 0u || ((a.flags & 1u) != 0u && c.face < 4u) { o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}

@fragment
fn fs_actor_shadow(i: SOut) {
    if textureSample(art_tex, art_smp, i.uv, i.layer).a < 0.42 { discard; }
}
