@group(1) @binding(4) var albedo_tex: texture_2d_array<f32>;
@group(1) @binding(5) var surface_tex: texture_2d_array<f32>;
@group(1) @binding(6) var tex_smp: sampler;

struct Cascade { matrix: mat4x4<f32> };
@group(2) @binding(0) var<uniform> C: Cascade;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
};

@vertex
fn vs_shadow(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    // Fast depth-only vertex pull: flat block rectangles are coplanar so skip
    // reading q.zw and computing flip_diagonal except for sloped top fluid faces.
    let v = visible[vid >> 2u];
    let q = quads[v.x];
    let s = sections[v.y];
    let o = vec3<f32>(vec3<u32>(q.x & 511u, q.x >> 9u & 511u, q.x >> 18u & 511u)) - 64.0;
    let face = q.x >> 27u & 7u;
    let size = vec2<f32>(vec2<u32>(q.y & 255u, q.y >> 8u & 255u) + 1u);
    let layer = q.y >> 16u & 1023u;
    let fluid = any(vec2<u32>(layer) == vec2<u32>(LAYER_WATER, LAYER_EMBER));
    var flip = false;
    var sh = 0u;
    if fluid && face == 2u {
        sh = (q.x >> 30u) | (q.y >> 26u) << 2u;
        flip = flip_diagonal(q.zw, sh);
    }
    let mirror = any(vec3<u32>(face) == vec3<u32>(0u, 2u, 5u));
    let order = select(select(0xE4u, 0x8Du, flip), select(0xD8u, 0x4Eu, flip), mirror);
    let c = order >> ((vid & 3u) * 2u) & 3u;
    let width = select(0.0, size.x, (c & 1u) != 0u);
    let height = select(0.0, size.y, c >= 2u);
    let side_x = face < 2u;
    let horizontal = (face >> 1u) == 1u;
    var pt = o + vec3<f32>(
        select(width, 0.0, side_x),
        select(height, 0.0, horizontal),
        select(select(0.0, height, horizontal), width, side_x));
    if fluid && face == 2u { pt.y -= f32(sh >> (c * 2u) & 3u); }
    let origin = vec3<f32>(s.origin - F.cam_block.xyz) - F.cam_frac.xyz;
    let scale = f32(1u << s.level) * 0.125;
    var rel = fma(pt, vec3<f32>(scale), origin);
    if fluid && scale > 0.125 { rel.y -= 0.125; }
    var p = C.matrix * vec4<f32>(rel, 1.0);
    p.z = max(p.z, 0.0);
    return p;
}

@vertex
fn vs_shadow_cut(@builtin(vertex_index) vid: u32) -> VOut {
    let c = unpack(vid);
    var o: VOut;
    o.pos = C.matrix * vec4<f32>(c.rel, 1.0);
    o.pos.z = max(o.pos.z, 0.0);
    o.uv = c.uv;
    o.layer = c.layer;
    return o;
}

@fragment
fn fs_shadow_cut(i: VOut) {
    if textureSample(albedo_tex, tex_smp, i.uv, i.layer).a < 0.42 { discard; }
}
