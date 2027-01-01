struct Globals { size: vec2<f32>, art_size: vec2<f32> };
struct Quad {
    @location(0) origin: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) top: u32,
    @location(3) kind: u32,
    @location(4) data: vec2<u32>,
};
struct Item {
    origin: vec2<f32>,
    u: vec2<f32>,
    v: vec2<f32>,
    size: vec2<f32>,
    uv: vec4<f32>,
    clip: vec4<f32>,
    top: u32,
    bottom: u32,
    border: u32,
    kind: u32,
    radius: f32,
    stroke: f32,
    soft: f32,
    layer: u32,
};

@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var<storage, read> items: array<Item>;
@group(0) @binding(2) var glyphs: texture_2d<f32>;
@group(0) @binding(3) var art: texture_2d_array<f32>;
@group(0) @binding(4) var smp: sampler;
@group(0) @binding(5) var chart: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) id: u32,
    @location(3) @interpolate(flat) kind: u32,
    @location(4) @interpolate(flat) fill: vec4<f32>,
    @location(5) @interpolate(flat) lod: f32,
};

@group(0) @binding(6) var stamps: texture_2d<u32>;
@group(0) @binding(7) var portraits: texture_2d_array<f32>;

@vertex
fn vs_ui(@builtin(vertex_index) v: u32, q: Quad) -> VOut {
    let c = vec2<f32>(f32(v & 1u), f32(v >> 1u));
    var o: VOut;
    o.fill = rgba(q.top);
    o.kind = q.kind;
    o.id = q.data.x;
    var p = q.origin + c * q.size;
    if q.kind == 1u || q.kind == 7u || q.kind == 8u {
        // Pixel runs and glyphs are already clipped to whole pixels.
        o.uv = vec2<f32>(q.data) + c * q.size;
    } else {
        let it = items[o.id];
        // Soft shadows reach past their box.
        let grow = select(vec2<f32>(0.0), vec2<f32>(it.soft) / max(it.size, vec2<f32>(0.001)), it.kind == 0u);
        let k = c * (1.0 + grow * 2.0) - grow;
        p = it.origin + it.u * k.x + it.v * k.y;
        o.uv = mix(it.uv.xy, it.uv.zw, k);
        o.local = (k - 0.5) * it.size;
        if q.kind == 2u {
            let texels = abs(it.uv.zw - it.uv.xy) * G.art_size;
            let ratio = texels / max(it.size, vec2<f32>(1.0));
            o.lod = log2(max(ratio.x, ratio.y));
        }
    }
    o.pos = vec4<f32>(p.x / G.size.x * 2.0 - 1.0, 1.0 - p.y / G.size.y * 2.0, 0.0, 1.0);
    return o;
}

fn rgba(c: u32) -> vec4<f32> {
    let v = unpack4x8unorm(c);
    let rgb = select(pow((v.rgb + 0.055) / 1.055, vec3<f32>(2.4)), v.rgb / 12.92, v.rgb <= vec3<f32>(0.04045));
    return vec4<f32>(rgb, v.a);
}

// One instance per beveled slab. The light edge is one step, the lower
// bevel two. Flip the light when the face sits below the surrounding stone.
fn slab(it: Item, p: vec2<f32>, face: vec4<f32>) -> vec4<f32> {
    let near = p - it.stroke;
    let far = it.size - p - it.stroke;
    if min(min(near.x, near.y), min(far.x, far.y)) < 0.0 {
        return rgba(it.border);
    }
    let inset = it.layer == 1u;
    let lit = select(near, far, inset);
    let dim = select(far, near, inset);
    let step_px = it.stroke;
    if dim.y < step_px * 2.0 || dim.x < step_px {
        let shade = select(0.52, 0.32, dim.y < step_px * 2.0);
        return vec4<f32>(face.rgb * shade, face.a);
    }
    if min(lit.x, lit.y) < step_px {
        let shine = select(0.53, 1.0, lit.y < step_px);
        return vec4<f32>(mix(face.rgb, rgba(it.bottom).rgb, shine), face.a);
    }
    return face;
}

// Cut buttons from the same material as the landscape. Sample its value
// only, so even under a custom palette these controls stay neutral.
fn key_face(it: Item, p: vec2<f32>, face: vec4<f32>) -> vec4<f32> {
    let b = it.stroke;
    let near = p - b;
    let far = it.size - p - b;
    if min(min(near.x, near.y), min(far.x, far.y)) < 0.0 { return rgba(it.border); }
    let down = it.radius > 0.0;
    let bright = select(near, far, down);
    let dim = select(far, near, down);
    let xy = vec2<u32>(floor(p / max(1.0, b * 1.5))) % textureDimensions(art);
    let rock = textureLoad(art, vec2<i32>(xy), i32(it.layer), 0).rgb;
    let grain = clamp((dot(rock, vec3<f32>(0.33333)) - 0.15) * 1.65, -0.15, 0.15);
    let shade = select(1.0, 0.92, p.y >= it.size.y * 0.55);
    var rgb = face.rgb * (shade + grain);
    if dim.y < b * 2.0 || dim.x < b {
        rgb *= select(0.59, 0.35, dim.y < b * 2.0);
    } else if min(bright.x, bright.y) < b {
        rgb = mix(rgb, rgba(it.bottom).rgb, select(0.65, 1.0, bright.y < b));
    }
    return vec4<f32>(rgb, 1.0);
}

@fragment
fn fs_ui(i: VOut) -> @location(0) vec4<f32> {
    var fill = i.fill;
    if i.kind == 8u {
        let c = rgba(textureLoad(stamps, vec2<i32>(i.uv), 0).r);
        return vec4<f32>(c.rgb * c.a, c.a);
    }
    if i.kind == 7u {
        return vec4<f32>(fill.rgb * fill.a, fill.a);
    }
    if i.kind == 1u {
        let k = textureLoad(glyphs, vec2<i32>(i.uv), 0).r * fill.a;
        return vec4<f32>(fill.rgb * k, k);
    }
    let it = items[i.id];
    let p = i.pos.xy;
    if p.x < it.clip.x || p.y < it.clip.y || p.x >= it.clip.z || p.y >= it.clip.w { discard; }
    if it.kind == 9u {
        // Premultiplied in linear light, with coverage-aware mipmaps.
        return textureSampleLevel(portraits, smp, i.uv, it.layer, it.stroke);
    }
    if it.kind == 6u {
        return key_face(it, p - it.origin, fill);
    }
    if it.kind == 5u {
        let c = slab(it, p - it.origin, fill);
        return vec4<f32>(c.rgb * c.a, c.a);
    }
    if it.kind == 2u {
        // Explicit LOD keeps expanded texels sharp and smaller icons stable.
        let a = textureSampleLevel(art, smp, i.uv, it.layer, i.lod);
        let k = a.a * fill.a;
        return vec4<f32>(a.rgb * fill.rgb * k, k);
    }
    if it.top != it.bottom {
        let t = clamp(i.local.y / max(it.size.y, 0.001) + 0.5, 0.0, 1.0);
        fill = mix(fill, rgba(it.bottom), t);
    }
    let half = it.size * 0.5;
    let q = abs(i.local) - half + it.radius;
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - it.radius;
    if it.kind == 3u {
        let m = textureSampleLevel(chart, smp, i.uv, 0.0);
        let k = clamp(0.5 - d, 0.0, 1.0) * fill.a * m.a;
        return vec4<f32>(m.rgb * fill.rgb * k, k);
    }
    if it.kind == 4u {
        // Pie, filled clockwise from the top; `uv.x` is the amount.
        let ang = fract(atan2(i.local.x, -i.local.y) / 6.2831853 + 1.0);
        let r = length(i.local) - half.x;
        let k = clamp(0.5 - r, 0.0, 1.0) * step(ang, it.uv.x) * fill.a;
        return vec4<f32>(fill.rgb * k, k);
    }
    if it.soft > 0.0 {
        let k = (1.0 - smoothstep(-it.soft, it.soft, d)) * fill.a;
        return vec4<f32>(fill.rgb * k, k);
    }
    let cover = clamp(0.5 - d, 0.0, 1.0);
    var c = fill;
    if it.stroke > 0.0 {
        let edge = clamp(d + it.stroke + 0.5, 0.0, 1.0);
        let b = rgba(it.border);
        c = vec4<f32>(mix(c.rgb, b.rgb, edge * b.a), max(c.a, edge * b.a));
    }
    let k = c.a * cover;
    return vec4<f32>(c.rgb * k, k);
}
