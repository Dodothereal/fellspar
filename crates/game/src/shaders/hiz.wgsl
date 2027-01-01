// Conservative Reversed-Z min-depth Hi-Z pyramid builder.
// Mip 0 covers 4x4 screen pixels in a power-of-two R32Float pyramid (padding
// out-of-bounds pixels with 1.0, the near-plane identity for min).

struct Params {
    src_w: u32,
    src_h: u32,
    dst_mips: u32,
    _pad: u32,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var src_tex: SRC_TYPE;
@group(0) @binding(2) var dst0: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var dst1: texture_storage_2d<r32float, write>;
@group(0) @binding(4) var dst2: texture_storage_2d<r32float, write>;
@group(0) @binding(5) var dst3: texture_storage_2d<r32float, write>;

var<workgroup> tile16: array<f32, 256>;
var<workgroup> tile: array<f32, 64>;

fn load_safe(p: vec2<u32>) -> f32 {
    if p.x >= P.src_w || p.y >= P.src_h {
        return 1.0;
    }
    SRC_LOAD
}

@compute @workgroup_size(16, 16, 1)
fn main_depth(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    let base = gid.xy * 2u;
    let d00 = load_safe(base);
    let d10 = load_safe(base + vec2<u32>(1u, 0u));
    let d01 = load_safe(base + vec2<u32>(0u, 1u));
    let d11 = load_safe(base + vec2<u32>(1u, 1u));
    tile16[lid.y * 16u + lid.x] = min(min(d00, d10), min(d01, d11));
    workgroupBarrier();

    if lid.x < 8u && lid.y < 8u {
        let s = lid.y * 32u + lid.x * 2u;
        let d0 = min(min(tile16[s], tile16[s + 1u]), min(tile16[s + 16u], tile16[s + 17u]));
        tile[lid.y * 8u + lid.x] = d0;
        let p0 = wid.xy * 8u + lid.xy;
        let dim0 = textureDimensions(dst0);
        if p0.x < dim0.x && p0.y < dim0.y {
            textureStore(dst0, vec2<i32>(p0), vec4<f32>(d0, 0.0, 0.0, 0.0));
        }
    }
    workgroupBarrier();

    if P.dst_mips > 1u && lid.x < 4u && lid.y < 4u {
        let s = lid.y * 16u + lid.x * 2u;
        let d1 = min(min(tile[s], tile[s + 1u]), min(tile[s + 8u], tile[s + 9u]));
        tile[s] = d1;
        let p1 = wid.xy * 4u + lid.xy;
        let dim1 = textureDimensions(dst1);
        if p1.x < dim1.x && p1.y < dim1.y {
            textureStore(dst1, vec2<i32>(p1), vec4<f32>(d1, 0.0, 0.0, 0.0));
        }
    }
    workgroupBarrier();

    if P.dst_mips > 2u && lid.x < 2u && lid.y < 2u {
        let s = lid.y * 32u + lid.x * 4u;
        let d2 = min(min(tile[s], tile[s + 2u]), min(tile[s + 16u], tile[s + 18u]));
        tile[s] = d2;
        let p2 = wid.xy * 2u + lid.xy;
        let dim2 = textureDimensions(dst2);
        if p2.x < dim2.x && p2.y < dim2.y {
            textureStore(dst2, vec2<i32>(p2), vec4<f32>(d2, 0.0, 0.0, 0.0));
        }
    }
    workgroupBarrier();

    if P.dst_mips > 3u && lid.x == 0u && lid.y == 0u {
        let d3 = min(min(tile[0], tile[4]), min(tile[32], tile[36]));
        let dim3 = textureDimensions(dst3);
        if wid.x < dim3.x && wid.y < dim3.y {
            textureStore(dst3, vec2<i32>(wid.xy), vec4<f32>(d3, 0.0, 0.0, 0.0));
        }
    }
}

@compute @workgroup_size(8, 8, 1)
fn main_mip(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    let base = gid.xy * 2u;
    let d00 = load_safe(base);
    let d10 = load_safe(base + vec2<u32>(1u, 0u));
    let d01 = load_safe(base + vec2<u32>(0u, 1u));
    let d11 = load_safe(base + vec2<u32>(1u, 1u));
    let d0 = min(min(d00, d10), min(d01, d11));

    let idx = lid.y * 8u + lid.x;
    tile[idx] = d0;
    let dim0 = textureDimensions(dst0);
    if gid.x < dim0.x && gid.y < dim0.y {
        textureStore(dst0, vec2<i32>(gid.xy), vec4<f32>(d0, 0.0, 0.0, 0.0));
    }
    workgroupBarrier();

    if P.dst_mips > 1u && (lid.x & 1u) == 0u && (lid.y & 1u) == 0u {
        let d1 = min(min(tile[idx], tile[idx + 1u]), min(tile[idx + 8u], tile[idx + 9u]));
        tile[idx] = d1;
        let p1 = wid.xy * 4u + (lid.xy >> vec2<u32>(1u));
        let dim1 = textureDimensions(dst1);
        if p1.x < dim1.x && p1.y < dim1.y {
            textureStore(dst1, vec2<i32>(p1), vec4<f32>(d1, 0.0, 0.0, 0.0));
        }
    }
    workgroupBarrier();

    if P.dst_mips > 2u && (lid.x & 3u) == 0u && (lid.y & 3u) == 0u {
        let d2 = min(min(tile[idx], tile[idx + 2u]), min(tile[idx + 16u], tile[idx + 18u]));
        tile[idx] = d2;
        let p2 = wid.xy * 2u + (lid.xy >> vec2<u32>(2u));
        let dim2 = textureDimensions(dst2);
        if p2.x < dim2.x && p2.y < dim2.y {
            textureStore(dst2, vec2<i32>(p2), vec4<f32>(d2, 0.0, 0.0, 0.0));
        }
    }
    workgroupBarrier();

    if P.dst_mips > 3u && lid.x == 0u && lid.y == 0u {
        let d3 = min(min(tile[0], tile[4]), min(tile[32], tile[36]));
        let dim3 = textureDimensions(dst3);
        if wid.x < dim3.x && wid.y < dim3.y {
            textureStore(dst3, vec2<i32>(wid.xy), vec4<f32>(d3, 0.0, 0.0, 0.0));
        }
    }
}
