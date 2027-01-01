// Unpacks 16-byte quads. Vertices are pulled: vertex_index selects an entry in
// the visible list, which names a quad and the section it belongs to.

struct Section { origin: vec3<i32>, level: u32, bounds: vec4<u32> };

struct Material {
    hint: vec4<f32>,
    avg: vec4<f32>,
};

@group(1) @binding(0) var<storage, read> quads: array<vec4<u32>>;
@group(1) @binding(1) var<storage, read> sections: array<Section>;
@group(1) @binding(2) var<storage, read> visible: array<vec2<u32>>;
@group(1) @binding(3) var<storage, read> materials: array<Material>;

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
fn corner_light(rows: vec2<u32>, c: u32) -> u32 {
    let w = select(rows.y, rows.x, c < 2u);
    return w >> ((c & 1u) * 16u) & 0xFFFFu;
}

// Compare the two diagonals before picking a corner. Equal rows cancel.
// Otherwise sum sky, red and green in parallel in the two 16-bit lanes,
// swapping the second row to pair opposite corners. No lane can exceed 90.
fn flip_diagonal(rows: vec2<u32>, ao: u32) -> bool {
    let a = (ao & 3u) + (ao >> 6u);
    let b = (ao >> 2u & 3u) + (ao >> 4u & 3u);
    if rows.x == rows.y { return a > b; }
    let mask = vec2<u32>(0x000F000Fu);
    let pair = (rows & mask) + ((rows >> vec2<u32>(4u)) & mask) + ((rows >> vec2<u32>(8u)) & mask);
    let sums = pair.x + ((pair.y >> 16u) | (pair.y << 16u));
    return (sums & 0xFFFFu) + a * 5u > (sums >> 16u) + b * 5u;
}

// Shared by shaded vertices and depth-only casters. Even casters need the
// same diagonal for sloped Emberflow, whose corner drops occupy the AO bits.
struct QuadVertex {
    origin: vec3<f32>,
    base: vec3<f32>,
    size: vec2<f32>,
    scale: f32,
    face: u32,
    layer: u32,
    fluid: bool,
    c: u32,
    ao: f32,
    rows: vec2<u32>,
};

fn pull_vertex(vid: u32) -> QuadVertex {
    let v = visible[vid >> 2u];
    let q = quads[v.x];
    let s = sections[v.y];
    let o = vec3<f32>(vec3<u32>(q.x & 511u, q.x >> 9u & 511u, q.x >> 18u & 511u)) - 64.0;
    let face = q.x >> 27u & 7u;
    let size = vec2<f32>(vec2<u32>(q.y & 255u, q.y >> 8u & 255u) + 1u);
    let layer = q.y >> 16u & 1023u;
    let sh = (q.x >> 30u) | (q.y >> 26u) << 2u;
    let fluid = any(vec2<u32>(layer) == vec2<u32>(LAYER_WATER, LAYER_EMBER));

    let flip = flip_diagonal(q.zw, sh);
    let mirror = any(vec3<u32>(face) == vec3<u32>(0u, 2u, 5u));
    let order = select(select(0xE4u, 0x8Du, flip), select(0xD8u, 0x4Eu, flip), mirror);
    let c = order >> ((vid & 3u) * 2u) & 3u;
    let ao = f32(sh >> (c * 2u) & 3u);
    let origin = vec3<f32>(s.origin - F.cam_block.xyz) - F.cam_frac.xyz;
    let scale = f32(1u << s.level) * 0.125;
    return QuadVertex(origin, o, size, scale, face, layer, fluid, c, ao, q.zw);
}

// Route width and height directly to the two axes of each block face.
fn block_corner(v: QuadVertex) -> vec3<f32> {
    let width = select(0.0, v.size.x, (v.c & 1u) != 0u);
    let height = select(0.0, v.size.y, v.c >= 2u);
    let side_x = v.face < 2u;
    let horizontal = (v.face >> 1u) == 1u;
    var p = v.base + vec3<f32>(
        select(width, 0.0, side_x),
        select(height, 0.0, horizontal),
        select(select(0.0, height, horizontal), width, side_x));
    if v.fluid && v.face == 2u { p.y -= v.ao; }
    return p;
}

fn align_fluid(v: QuadVertex, pos: vec3<f32>) -> vec3<f32> {
    var rel = pos;
    // Distant pools are meshed at integer heights. Match the 7/8 surface
    // of a still fluid after scaling so every ring meets the same shore.
    if v.fluid && v.scale > 0.125 { rel.y -= 0.125; }
    return rel;
}

fn unpack_quad(vid: u32, with_uv: bool) -> Corner {
    let v = pull_vertex(vid);
    let face = v.face;
    let layer = v.layer;
    let cu = f32(v.c & 1u);
    let cv = f32(v.c >> 1u);
    var o = v.base;
    var size = v.size;
    if with_uv && face >= 6u {
        // Grass and sprays shrink toward their roots before they are dropped.
        let mid = v.origin + o * 0.125;
        let keep = 1.0 - smoothstep(96.0, 126.0, length(mid));
        let cut = size * (1.0 - keep);
        size -= cut;
        o += vec3<f32>(cut.x * 0.5, select(0.0, cut.y * 0.5, materials[layer].hint.y > 1.5), cut.x * 0.5);
    }
    var p: vec3<f32>;
    if face < 6u {
        p = block_corner(v);
    } else {
        if face == 7u { o.z += size.x; }
        p = o + axis_u(face) * cu * size.x + axis_v(face) * cv * size.y;
    }

    var out: Corner;
    let b = p * v.scale;
    out.rel = align_fluid(v, v.origin + b);
    out.light = nibbles(corner_light(v.rows, v.c));
    out.ao = select(0.40 + 0.20 * v.ao, 1.0, v.fluid);
    out.layer = layer;
    out.face = face;

    // Opaque terrain reconstructs UVs in the fragment stage. It never
    // contains crossed plants, so it needs no vertex material fetch.
    if !with_uv { return out; }
    let mat = materials[layer].hint;
    if face >= 6u {
        out.uv = vec2<f32>(cu, 1.0 - cv);
    } else {
        // World-aligned, so merged and neighbouring quads line up.
        let t = vec2<f32>(select(b.x, b.z, face < 2u), select(-b.y, b.z, (face >> 1u) == 1u));
        out.uv = t * mat.x;
        return out;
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
        } else {
            out.rel += sway * 0.045 + vec3<f32>(0.0, sway.x * 0.03, 0.0);
        }
    }
    return out;
}

fn unpack(vid: u32) -> Corner {
    return unpack_quad(vid, true);
}
