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
// texture, 16 extruded icon, 32 framed panel, bits 8..16 added glow,
// bits 16..24 hurt flash.

@group(1) @binding(0) var<storage, read> actors: array<Actor>;
@group(1) @binding(1) var art_tex: texture_2d_array<f32>;
@group(1) @binding(2) var sur_tex: texture_2d_array<f32>;
@group(1) @binding(3) var art_smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) normal: vec3<f32>,
    @location(3) @interpolate(flat) id: u32,
    @location(4) @interpolate(flat) layer: u32,
    @location(5) @interpolate(flat) tangent: vec3<f32>,
    // Extent of a framed panel in tiles, or zero for everything else.
    @location(6) @interpolate(flat) span: vec2<f32>,
};

struct Corner { p: vec3<f32>, n: vec3<f32>, uv: vec2<f32>, face: u32 };

fn corner(v: u32) -> Corner {
    let face = v >> 2u;
    let c = v & 3u;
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
        case 0u: { o.p = vec3<f32>(s * 0.5, b, a); o.n = vec3<f32>(s, 0.0, 0.0); o.uv = vec2<f32>(a, -b); }
        case 1u: { o.p = vec3<f32>(a, s * 0.5, b); o.n = vec3<f32>(0.0, s, 0.0); o.uv = vec2<f32>(a, b); }
        default: { o.p = vec3<f32>(a, b, s * 0.5); o.n = vec3<f32>(0.0, 0.0, s); o.uv = vec2<f32>(a, -b); }
    }
    return o;
}

fn layer_of(a: Actor, f: u32) -> u32 {
    if f < 3u { return a.layers.x >> (f * 10u) & 1023u; }
    return a.layers.y >> ((f - 3u) * 10u) & 1023u;
}

fn place(a: Actor, point: vec3<f32>) -> vec3<f32> {
    let p = vec4<f32>(point, 1.0);
    return vec3<f32>(dot(a.r0, p), dot(a.r1, p), dot(a.r2, p));
}

fn actor_vertex(v: u32, i: u32, reflected: bool) -> VOut {
    let a = actors[i];
    var o: VOut;
    if (a.flags & 1u) != 0u && v < 16u {
        o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        return o;
    }
    let c = corner(v);
    o.rel = place(a, c.p);
    // Exactly one column contributes to a face normal. Normalization
    // removes that column's scale, including for non-uniform boxes.
    let x = vec3<f32>(a.r0.x, a.r1.x, a.r2.x);
    let y = vec3<f32>(a.r0.y, a.r1.y, a.r2.y);
    let z = vec3<f32>(a.r0.z, a.r1.z, a.r2.z);
    o.normal = normalize(x * c.n.x + y * c.n.y + z * c.n.z);
    let u = select(x, z, c.face < 2u);
    o.tangent = normalize(u + vec3<f32>(1e-6, 0.0, 0.0));
    o.span = vec2<f32>(0.0);
    if (a.flags & 32u) != 0u {
        let w = select(y, z, (c.face >> 1u) == 1u);
        o.span = vec2<f32>(length(u), length(w)) * a.uv.zw;
        o.uv = (c.uv + 0.5) * o.span;
    } else if (a.flags & 8u) == 0u {
        // Texture density follows real size instead of stretching.
        let w = select(y, z, (c.face >> 1u) == 1u);
        o.uv = a.uv.xy + (c.uv * vec2<f32>(length(u), length(w))) * a.uv.zw;
    } else {
        o.uv = a.uv.xy + (c.uv + 0.5) * a.uv.zw;
    }
    o.id = i;
    o.layer = layer_of(a, c.face);
    if reflected {
        o.pos = F.reflection * vec4<f32>(o.rel - mirror_origin(), 1.0);
    } else if (a.flags & 2u) != 0u {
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
    return o;
}

@vertex
fn vs_actor(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> VOut {
    return actor_vertex(v, i, false);
}

@vertex
fn vs_mirror_actor(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> VOut {
    return actor_vertex(v, i, true);
}

struct Hand { hand_proj: mat4x4<f32>, hand_to_world: mat4x4<f32> };
@group(1) @binding(4) var<uniform> H: Hand;

/// Keep the rim of a tile against the rim of the face and repeat only the
/// middle, so bevels and bolts stay one size on a part of any shape. Parts
/// too narrow for the bolts use just the three texels of the bevel. Slender
/// trim loses the dark seam first, and then the bevel.
fn framed(uv: vec2<f32>, span: vec2<f32>) -> vec2<f32> {
    let n = span * 32.0;
    let p = clamp(uv * 32.0, vec2<f32>(0.0), n);
    let rim = select(8.0, 3.0, min(n.x, n.y) < 15.0);
    let edge = select(min(vec2<f32>(rim), n * 0.5), vec2<f32>(0.0), n < vec2<f32>(3.5));
    let seam = select(vec2<f32>(0.0), vec2<f32>(1.0), n < vec2<f32>(7.0));
    let middle = 8.0 + (p - rim) - floor((p - rim) / 16.0) * 16.0;
    let q = select(select(middle, 32.0 - seam - (n - p), n - p < edge), p + seam, p < edge);
    return q / 32.0;
}

fn actor_color(i: VOut, front: bool, reflected: bool) -> vec4<f32> {
    // The panel coordinates jump at the edge of the rim. Filter with the
    // footprint of the face itself to avoid a seam there.
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    var at = i.uv;
    if i.span.x > 0.0 { at = framed(i.uv, i.span); }
    let col = textureSampleGrad(art_tex, art_smp, at, i.layer, dx, dy);
    let sur = textureSampleGrad(sur_tex, art_smp, at, i.layer, dx, dy);
    let a = actors[i.id];
    let tint = unpack4x8unorm(a.tint);
    if col.a * tint.a < 0.42 { discard; }
    if reflected && !mirror_visible(i.rel) { discard; }
    let base = vec3<HALF>(col.rgb * pow(tint.rgb, vec3<f32>(2.2)));
    if (a.flags & 4u) != 0u {
        if reflected { return vec4<f32>(vec3<f32>(reflected_fog(base, i.rel, mirror_origin())), i.pos.w); }
        return settle_half(fog(base, i.rel), i.pos.xy);
    }
    var s: Surface;
    s.albedo = base;
    s.flat_normal = vec3<HALF>(i.normal * select(-1.0, 1.0, front));
    let bit = cross(vec3<f32>(s.flat_normal), i.tangent);
    let nm = (sur.xy * 2.0 - 1.0) * 0.8;
    s.normal = vec3<HALF>(normalize(vec3<f32>(s.flat_normal) + i.tangent * nm.x - bit * nm.y));
    s.light = vec4<HALF>(a.light);
    s.ao = HALF(0.82) + HALF(0.18) * s.flat_normal.y;
    s.gloss = HALF(sur.z);
    s.glow = HALF(sur.w + f32(a.flags >> 8u & 255u) / 255.0);
    s.sheer = HALF(0.0);
    var c = shade(s, i.rel, i.pos.xy);
    let hurt = HALF(f32(a.flags >> 16u & 255u) / 255.0);
    c = mix(c, vec3<HALF>(HALF(1.0), HALF(0.12), HALF(0.08)) * (HALF(0.25) + lum1(c)), hurt * HALF(0.65));
    if reflected { return vec4<f32>(vec3<f32>(reflected_fog(c, i.rel, mirror_origin())), i.pos.w); }
    if (a.flags & 2u) != 0u {
        // A little sky bounce keeps the near side of the grip legible
        // when the sun is behind it, without illuminating a dark cave.
        let bounce = vec3<HALF>(F.ambient_up.rgb) * light_curve(s.light.x) * HALF(0.21);
        return settle_half(c + base * bounce, i.pos.xy);
    }
    return settle_half(fog(c, i.rel), i.pos.xy);
}

@fragment
fn fs_actor(i: VOut, @builtin(front_facing) front: bool) -> OpaqueOutput {
    var o = opaque_output(actor_color(i, front, false));
    o.moving = select(0.0, 1.0, i.id < (F.frame_index.w >> 8u));
    return o;
}

@fragment
fn fs_mirror_actor(i: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return actor_color(i, front, true);
}

fn lum1(c: vec3<HALF>) -> HALF { return dot(c, vec3<HALF>(HALF(0.2126), HALF(0.7152), HALF(0.0722))); }

struct Cascade { matrix: mat4x4<f32> };
@group(2) @binding(0) var<uniform> C: Cascade;
struct SOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) layer: u32 };

@vertex
fn vs_solid_shadow(@builtin(vertex_index) v: u32, @location(0) i: u32) -> @builtin(position) vec4<f32> {
    let point = vec3<f32>(vec3<u32>(v, v >> 1u, v >> 2u) & vec3<u32>(1u)) - 0.5;
    var pos = C.matrix * vec4<f32>(place(actors[i], point), 1.0);
    pos.z = max(pos.z, 0.0);
    return pos;
}

@vertex
fn vs_actor_shadow(@builtin(vertex_index) v: u32, @location(0) i: u32) -> SOut {
    let a = actors[i];
    var o: SOut;
    if (a.flags & 1u) != 0u && v < 16u {
        o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        return o;
    }
    let c = corner(v);
    o.pos = C.matrix * vec4<f32>(place(a, c.p), 1.0);
    o.pos.z = max(o.pos.z, 0.0);
    o.uv = a.uv.xy + (c.uv + select(0.0, 0.5, (a.flags & 8u) != 0u)) * a.uv.zw;
    o.layer = layer_of(a, c.face);
    return o;
}

@fragment
fn fs_actor_shadow(i: SOut) {
    if textureSample(art_tex, art_smp, i.uv, i.layer).a < 0.42 { discard; }
}
