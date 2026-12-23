struct Globals { size: vec2<f32>, time: f32, pad: f32 };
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
};

@vertex
fn vs_ui(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> VOut {
    let it = items[i];
    let c = vec2<f32>(f32(v & 1u), f32(v >> 1u));
    // Soft shadows reach past their box.
    let grow = select(vec2<f32>(0.0), vec2<f32>(it.soft) / max(it.size, vec2<f32>(0.001)), it.kind == 0u);
    let k = c * (1.0 + grow * 2.0) - grow;
    let p = it.origin + it.u * k.x + it.v * k.y;
    var o: VOut;
    o.pos = vec4<f32>(p.x / G.size.x * 2.0 - 1.0, 1.0 - p.y / G.size.y * 2.0, 0.0, 1.0);
    o.uv = mix(it.uv.xy, it.uv.zw, k);
    o.local = (k - 0.5) * it.size;
    o.id = i;
    return o;
}

fn rgba(c: u32) -> vec4<f32> {
    let v = unpack4x8unorm(c);
    return vec4<f32>(pow(v.rgb, vec3<f32>(2.2)), v.a);
}

@fragment
fn fs_ui(i: VOut) -> @location(0) vec4<f32> {
    let it = items[i.id];
    // All samples happen before any branch so derivatives stay valid.
    let g = textureSample(glyphs, smp, i.uv).r;
    let a = textureSample(art, smp, i.uv, it.layer);
    let m = textureSample(chart, smp, i.uv);
    let p = i.pos.xy;
    if p.x < it.clip.x || p.y < it.clip.y || p.x > it.clip.z || p.y > it.clip.w { discard; }
    let t = clamp(i.local.y / max(it.size.y, 0.001) + 0.5, 0.0, 1.0);
    let fill = mix(rgba(it.top), rgba(it.bottom), t);
    if it.kind == 1u {
        // Thin strokes need a little weight on dark panels.
        let k = pow(g, 0.80) * fill.a;
        return vec4<f32>(fill.rgb * k, k);
    }
    let half = it.size * 0.5;
    let q = abs(i.local) - half + it.radius;
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - it.radius;
    if it.kind == 2u {
        let k = a.a * fill.a;
        return vec4<f32>(a.rgb * fill.rgb * k, k);
    }
    if it.kind == 3u {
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
        let k = smoothstep(it.soft, -it.soft, d) * fill.a;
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
