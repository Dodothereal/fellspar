// Unpacks 16-byte quads. Vertices are pulled: vertex_index selects an entry in
// the visible list, which names a quad and the section it belongs to.

struct Section { origin: vec3<i32>, level: u32 };

@group(1) @binding(0) var<storage, read> quads: array<vec4<u32>>;
@group(1) @binding(1) var<storage, read> sections: array<Section>;
@group(1) @binding(2) var<storage, read> visible: array<vec2<u32>>;
@group(1) @binding(3) var<storage, read> materials: array<vec4<f32>>;

const LAYER_WATER: u32 = WATER_LAYERu;
const LAYER_EMBER: u32 = EMBER_LAYERu;

struct Corner {
    rel: vec3<f32>,
    uv: vec2<f32>,
    light: vec4<f32>,
    ao: f32,
    layer: u32,
    face: u32,
};

fn axis_u(f: u32) -> vec3<f32> {
    if f < 2u { return vec3<f32>(0.0, 0.0, 1.0); }
    if f < 6u { return vec3<f32>(1.0, 0.0, 0.0); }
    return vec3<f32>(1.0, 0.0, select(-1.0, 1.0, f == 6u));
}
fn axis_v(f: u32) -> vec3<f32> {
    if f == 2u || f == 3u { return vec3<f32>(0.0, 0.0, 1.0); }
    return vec3<f32>(0.0, 1.0, 0.0);
}
fn face_normal(f: u32) -> vec3<f32> {
    let s = select(-1.0, 1.0, (f & 1u) == 0u);
    switch f >> 1u {
        case 0u: { return vec3<f32>(s, 0.0, 0.0); }
        case 1u: { return vec3<f32>(0.0, s, 0.0); }
        case 2u: { return vec3<f32>(0.0, 0.0, s); }
        default: { return vec3<f32>(0.0, 1.0, 0.0); }
    }
}
fn nibbles(l: u32) -> vec4<f32> {
    return vec4<f32>(f32(l & 15u), f32(l >> 4u & 15u), f32(l >> 8u & 15u), f32(l >> 12u & 15u)) / 15.0;
}
fn corner_light(q: vec4<u32>, c: u32) -> u32 {
    let w = select(q.w, q.z, c < 2u);
    return w >> ((c & 1u) * 16u) & 0xFFFFu;
}

fn unpack(vid: u32) -> Corner {
    let v = visible[vid >> 2u];
    let q = quads[v.x];
    let s = sections[v.y];
    var o = vec3<f32>(vec3<u32>(q.x & 511u, q.x >> 9u & 511u, q.x >> 18u & 511u)) - 64.0;
    let face = q.x >> 27u & 7u;
    var size = vec2<f32>(vec2<u32>(q.y & 255u, q.y >> 8u & 255u) + 1u);
    let layer = q.y >> 16u & 1023u;
    let sh = (q.x >> 30u) | (q.y >> 26u) << 2u;
    let fluid = layer == LAYER_WATER || layer == LAYER_EMBER;

    // Split along the diagonal that keeps corner shading symmetric.
    let l = vec4<u32>(corner_light(q, 0u), corner_light(q, 1u), corner_light(q, 2u), corner_light(q, 3u));
    let ao4 = vec4<u32>(sh & 3u, sh >> 2u & 3u, sh >> 4u & 3u, sh >> 6u & 3u);
    let w4 = ao4 * 5u + (l & vec4<u32>(15u)) + (l >> vec4<u32>(4u) & vec4<u32>(15u)) + (l >> vec4<u32>(8u) & vec4<u32>(15u));
    let flip = w4.x + w4.w > w4.y + w4.z;
    let mirror = face == 0u || face == 2u || face == 5u;
    let order = select(select(0xE4u, 0x8Du, flip), select(0xD8u, 0x4Eu, flip), mirror);
    let c = order >> ((vid & 3u) * 2u) & 3u;
    let cu = f32(c & 1u);
    let cv = f32(c >> 1u);

    if face >= 6u {
        // Grass and sprays shrink toward their roots before they are dropped.
        let mid = vec3<f32>(s.origin - F.cam_block.xyz) - F.cam_frac.xyz + o * 0.125;
        let keep = 1.0 - smoothstep(96.0, 126.0, length(mid));
        let cut = size * (1.0 - keep);
        size -= cut;
        o += vec3<f32>(cut.x * 0.5, select(0.0, cut.y * 0.5, materials[layer].y > 1.5), cut.x * 0.5);
    }
    if face == 7u { o.z += size.x; }
    var p = o + axis_u(face) * cu * size.x + axis_v(face) * cv * size.y;
    if fluid && face == 2u { p.y -= f32(ao4[c]); }

    var out: Corner;
    let scale = f32(1u << s.level) * 0.125;
    out.rel = vec3<f32>(s.origin - F.cam_block.xyz) - F.cam_frac.xyz + p * scale;
    // Distant pools are meshed at integer heights. Match the 7/8 surface
    // of a still fluid after scaling so every ring meets the same shore.
    if fluid && s.level > 0u { out.rel.y -= 0.125; }
    out.light = nibbles(l[c]);
    out.ao = select(0.40 + 0.20 * f32(ao4[c]), 1.0, fluid);
    out.layer = layer;
    out.face = face;

    let mat = materials[layer];
    if face >= 6u {
        out.uv = vec2<f32>(cu, 1.0 - cv);
    } else {
        // World-aligned, so merged and neighbouring quads line up.
        let b = p * scale;
        var t = vec2<f32>(b.x, -b.y);
        if face < 2u { t = vec2<f32>(b.z, -b.y); }
        if face == 2u || face == 3u { t = vec2<f32>(b.x, b.z); }
        out.uv = t * mat.x;
    }

    // Wind.
    let near = 1.0 - smoothstep(60.0, 120.0, length(out.rel));
    if mat.y > 0.5 && near > 0.0 {
        let w = world_xz(out.rel);
        let t = F.cam_frac.w;
        let gust = 0.6 + 0.4 * sin(t * 0.7 + w.x * 0.05 + w.y * 0.03);
        let sway = vec3<f32>(
            sin(t * 1.9 + w.x * 0.9 + w.y * 0.4) + 0.4 * sin(t * 4.3 + w.y * 1.7),
            0.0,
            cos(t * 1.6 + w.y * 0.8 + w.x * 0.3) + 0.4 * sin(t * 3.9 + w.x * 1.5)) * F.weather.x * gust * near;
        if mat.y < 1.5 {
            out.rel += sway * 0.055 * cv;
        } else if mat.y > 2.5 {
            out.rel += sway * 0.05 * (1.0 - cv);
        } else if face >= 6u {
            out.rel += sway * 0.045 + vec3<f32>(0.0, sway.x * 0.03, 0.0);
        }
    }
    return out;
}
