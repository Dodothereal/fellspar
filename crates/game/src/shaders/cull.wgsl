// Two-pass exact GPU-driven Hi-Z occlusion + per-quad frustum/backface/pixel-center culling.
// Pass 1 writes a deterministic 256-bit kept mask per batch, then runs an exact Blelloch
// prefix-sum scan and scatter so `visible[]` preserves CPU front-to-back `(batch_id, quad)`
// draw order with zero atomic contention and 100% deterministic Z-tie resolution.

struct Batch { first: u32, out: u32, packed: u32 };
struct Section { origin: vec3<i32>, level: u32, bounds: vec4<u32> };
struct DrawIndexedArgs {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
};

struct CullState {
    // 0: pass1_quads, 1: rejected_batches, 2: retest_batches, 3: pass2_quads,
    // 4: active_pass1_batches, 5..7: pad
    counters: array<atomic<u32>, 8>,
    // 0..3: pass2_batches, 3..6: pass2_retest, 6..9: scatter_pass1, 9..11: pad
    dispatch_args: array<u32, 12>,
    indirect: array<DrawIndexedArgs, 64>,
    // 0: num_batches, 1: num_blocks, 2..3: pad
    scan_info: array<u32, 4>,
    block_sums: array<u32, 2048>,
};

struct RetestBatch {
    batch_id: u32,
    min_x: u32,
    min_y: u32,
    max_x: u32,
    max_y: u32,
    max_z_bits: u32,
    flags: u32,
    _pad: u32,
    mask: array<u32, 8>,
};

// Packed SoA pass-1 compaction buffer (stride = scan_info[0]):
//   [0 .. stride)           kept_counts / exclusive batch offsets
//   [stride .. 2*stride)    active_batches[aidx] = batch_id (non-empty only)
//   [2*stride .. 10*stride) kept_masks[aidx * 8 + 0..8]
@group(1) @binding(0) var<storage, read> cull_batches: array<Batch>;
@group(1) @binding(1) var<storage, read> quads: array<vec4<u32>>;
@group(1) @binding(2) var<storage, read> sections: array<Section>;
@group(1) @binding(3) var<storage, read_write> visible: array<vec2<u32>>;
@group(1) @binding(4) var<storage, read_write> state: CullState;
@group(1) @binding(5) var<storage, read_write> rejected_batches: array<u32>;
@group(1) @binding(6) var<storage, read_write> retest_batches: array<RetestBatch>;
@group(1) @binding(7) var<storage, read_write> kept_meta: array<u32>;

@group(2) @binding(0) var hiz_tex: texture_2d<f32>;

const LAYER_WATER: u32 = WATER_LAYERu;
const LAYER_EMBER: u32 = EMBER_LAYERu;
const PER_DRAW: u32 = PER_DRAW_QUADS_u;

var<workgroup> wg_kept: array<u32, 256>;
var<workgroup> wg_scan: array<u32, 512>;
var<workgroup> wg_count: atomic<u32>;
var<workgroup> wg_retest_count: atomic<u32>;
var<workgroup> wg_rmin_x: atomic<u32>;
var<workgroup> wg_rmin_y: atomic<u32>;
var<workgroup> wg_rmax_x: atomic<u32>;
var<workgroup> wg_rmax_y: atomic<u32>;
var<workgroup> wg_rmax_z: atomic<u32>;
var<workgroup> wg_rflags: atomic<u32>;
var<workgroup> wg_rmask: array<atomic<u32>, 8>;
var<workgroup> wg_kmask: array<atomic<u32>, 8>;
var<workgroup> wg_base: u32;
var<workgroup> wg_origin: vec3<f32>;
var<workgroup> wg_scale: f32;
var<workgroup> wg_section: u32;
var<workgroup> wg_first: u32;
var<workgroup> wg_batch_count: u32;
var<workgroup> wg_skip: u32;
var<workgroup> wg_read_mask: array<u32, 8>;

fn hiz_occluded(lo_px: vec2<f32>, hi_px: vec2<f32>, max_z: f32) -> bool {
    let vp_max = F.viewport.xy - 1.0;
    let p0 = vec2<u32>(clamp(floor(lo_px), vec2<f32>(0.0), vp_max));
    let p1 = vec2<u32>(clamp(floor(hi_px), vec2<f32>(0.0), vp_max));
    let span = max(p1.x - p0.x, p1.y - p0.y);
    let max_mip = textureNumLevels(hiz_tex) - 1u;
    let m = min(select(firstLeadingBit(span) - 1u, 0u, span < 4u), max_mip);
    let shift = m + 2u;
    let dims = textureDimensions(hiz_tex, i32(m)) - vec2<u32>(1u);
    let t0 = min(p0 >> vec2<u32>(shift), dims);
    let t1 = min(p1 >> vec2<u32>(shift), dims);
    let d00 = textureLoad(hiz_tex, t0, m).r;
    let d10 = textureLoad(hiz_tex, vec2<u32>(t1.x, t0.y), m).r;
    let d01 = textureLoad(hiz_tex, vec2<u32>(t0.x, t1.y), m).r;
    let d11 = textureLoad(hiz_tex, t1, m).r;
    let min_d = min(min(d00, d10), min(d01, d11));
    return max_z * 1.00015 < min_d;
}

fn section_occluded(s: Section, origin: vec3<f32>, scale: f32, m: mat4x4<f32>, reject_offscreen: bool) -> bool {
    if s.bounds.x == 0u && s.bounds.y == 0u && s.bounds.z == 0u {
        return false;
    }
    let bmin8 = vec3<f32>(vec3<u32>(s.bounds.x & 0xFFFFu, s.bounds.y & 0xFFFFu, s.bounds.z & 0xFFFFu)) - 128.0;
    let bmax8 = vec3<f32>(vec3<u32>(s.bounds.x >> 16u, s.bounds.y >> 16u, s.bounds.z >> 16u)) - 128.0;
    var lo = origin + bmin8 * scale;
    if s.bounds.w != 0u { lo.y -= 0.125; }
    let hi = origin + bmax8 * scale;
    let ext = hi - lo;

    let c000 = m * vec4<f32>(lo, 1.0);
    let dx = m[0] * ext.x;
    let dy = m[1] * ext.y;
    let dz = m[2] * ext.z;
    let c100 = c000 + dx;
    let c010 = c000 + dy;
    let c110 = c100 + dy;
    let c001 = c000 + dz;
    let c101 = c100 + dz;
    let c011 = c010 + dz;
    let c111 = c110 + dz;

    if c000.w <= 0.0 || c100.w <= 0.0 || c010.w <= 0.0 || c110.w <= 0.0
        || c001.w <= 0.0 || c101.w <= 0.0 || c011.w <= 0.0 || c111.w <= 0.0
        || c000.z > c000.w || c100.z > c100.w || c010.z > c010.w || c110.z > c110.w
        || c001.z > c001.w || c101.z > c101.w || c011.z > c011.w || c111.z > c111.w {
        return false;
    }

    let vp = F.viewport.xy;
    let sc = vec2<f32>(0.5, -0.5);
    let p0 = (c000.xy / c000.w * sc + 0.5) * vp;
    let p1 = (c100.xy / c100.w * sc + 0.5) * vp;
    let p2 = (c010.xy / c010.w * sc + 0.5) * vp;
    let p3 = (c110.xy / c110.w * sc + 0.5) * vp;
    let p4 = (c001.xy / c001.w * sc + 0.5) * vp;
    let p5 = (c101.xy / c101.w * sc + 0.5) * vp;
    let p6 = (c011.xy / c011.w * sc + 0.5) * vp;
    let p7 = (c111.xy / c111.w * sc + 0.5) * vp;

    let lo_px = min(min(min(p0, p1), min(p2, p3)), min(min(p4, p5), min(p6, p7)));
    let hi_px = max(max(max(p0, p1), max(p2, p3)), max(max(p4, p5), max(p6, p7)));
    if hi_px.x < 0.0 || lo_px.x >= vp.x || hi_px.y < 0.0 || lo_px.y >= vp.y {
        return reject_offscreen;
    }
    let z0 = max(max(c000.z / c000.w, c100.z / c100.w), max(c010.z / c010.w, c110.z / c110.w));
    let z1 = max(max(c001.z / c001.w, c101.z / c101.w), max(c011.z / c011.w, c111.z / c111.w));
    return hiz_occluded(lo_px - 1.0, hi_px + 1.0, max(z0, z1));
}

struct QuadClip {
    c00: vec4<f32>,
    c10: vec4<f32>,
    c01: vec4<f32>,
    c11: vec4<f32>,
};

struct QuadGeom {
    face: u32,
    fluid: bool,
    r00: vec3<f32>,
    sx: f32,
    sy: f32,
    sh: u32,
    scale: f32,
};

fn decode_quad(q: vec4<u32>, origin: vec3<f32>, scale: f32) -> QuadGeom {
    let o = vec3<f32>(vec3<u32>(q.x & 511u, q.x >> 9u & 511u, q.x >> 18u & 511u)) - 64.0;
    let face = q.x >> 27u & 7u;
    let size = vec2<f32>(vec2<u32>(q.y & 255u, q.y >> 8u & 255u) + 1u);
    let layer = q.y >> 16u & 1023u;
    let fluid = layer == LAYER_WATER || layer == LAYER_EMBER;
    let sh = (q.x >> 30u) | (q.y >> 26u) << 2u;

    var base = o;
    if face == 7u { base.z += size.x; }
    var r00 = origin + base * scale;
    if fluid && scale > 0.125 { r00.y -= 0.125; }
    return QuadGeom(face, fluid, r00, size.x * scale, size.y * scale, sh, scale);
}

fn project_geom(g: QuadGeom, m: mat4x4<f32>) -> QuadClip {
    if g.face < 6u && !(g.fluid && g.face == 2u) {
        let c00 = m * vec4<f32>(g.r00, 1.0);
        let cdu = select(m[0] * g.sx, m[2] * g.sx, g.face < 2u);
        let cdv = select(m[1] * g.sy, m[2] * g.sy, (g.face >> 1u) == 1u);
        let c10 = c00 + cdu;
        let c01 = c00 + cdv;
        return QuadClip(c00, c10, c01, c10 + cdv);
    } else if g.face < 6u {
        let d0 = f32(g.sh & 3u) * g.scale;
        let d1 = f32(g.sh >> 2u & 3u) * g.scale;
        let d2 = f32(g.sh >> 4u & 3u) * g.scale;
        let d3 = f32(g.sh >> 6u & 3u) * g.scale;
        let p00 = g.r00 - vec3<f32>(0.0, d0, 0.0);
        let p10 = g.r00 + vec3<f32>(g.sx, -d1, 0.0);
        let p01 = g.r00 + vec3<f32>(0.0, -d2, g.sy);
        let p11 = g.r00 + vec3<f32>(g.sx, -d3, g.sy);
        return QuadClip(
            m * vec4<f32>(p00, 1.0),
            m * vec4<f32>(p10, 1.0),
            m * vec4<f32>(p01, 1.0),
            m * vec4<f32>(p11, 1.0),
        );
    } else {
        let c00 = m * vec4<f32>(g.r00, 1.0);
        let cdu = (m[0] + select(-m[2], m[2], g.face == 6u)) * g.sx;
        let cdv = m[1] * g.sy;
        let c10 = c00 + cdu;
        let c01 = c00 + cdv;
        return QuadClip(c00, c10, c01, c10 + cdv);
    }
}

fn geom_backface_culled(g: QuadGeom) -> bool {
    if g.face >= 6u || (g.fluid && g.face == 2u) { return false; }
    let axis = g.face >> 1u;
    let coord = g.r00[axis];
    return select(coord <= -1e-4, coord >= 1e-4, (g.face & 1u) == 0u);
}

fn quad_clip_occluded(c: QuadClip, reject_offscreen: bool) -> bool {
    if c.c00.w <= 0.0 || c.c10.w <= 0.0 || c.c01.w <= 0.0 || c.c11.w <= 0.0
        || c.c00.z > c.c00.w || c.c10.z > c.c10.w || c.c01.z > c.c01.w || c.c11.z > c.c11.w {
        return false;
    }
    let vp = F.viewport.xy;
    let sc = vec2<f32>(0.5, -0.5);
    let px0 = (c.c00.xy / c.c00.w * sc + 0.5) * vp;
    let px1 = (c.c10.xy / c.c10.w * sc + 0.5) * vp;
    let px2 = (c.c01.xy / c.c01.w * sc + 0.5) * vp;
    let px3 = (c.c11.xy / c.c11.w * sc + 0.5) * vp;
    let lo = min(min(px0, px1), min(px2, px3));
    let hi = max(max(px0, px1), max(px2, px3));
    if hi.x < 0.0 || lo.x >= vp.x || hi.y < 0.0 || lo.y >= vp.y {
        return reject_offscreen;
    }
    let max_z = max(max(c.c00.z / c.c00.w, c.c10.z / c.c10.w), max(c.c01.z / c.c01.w, c.c11.z / c.c11.w));
    return hiz_occluded(lo - 0.5, hi + 0.5, max_z);
}

fn test_quad_pass2_exact(q: vec4<u32>, origin: vec3<f32>, scale: f32) -> bool {
    let g = decode_quad(q, origin, scale);
    if geom_backface_culled(g) { return false; }
    let c = project_geom(g, F.view_proj);
    if c.c00.x < -c.c00.w && c.c10.x < -c.c10.w && c.c01.x < -c.c01.w && c.c11.x < -c.c11.w { return false; }
    if c.c00.x > c.c00.w && c.c10.x > c.c10.w && c.c01.x > c.c01.w && c.c11.x > c.c11.w { return false; }
    if c.c00.y < -c.c00.w && c.c10.y < -c.c10.w && c.c01.y < -c.c01.w && c.c11.y < -c.c11.w { return false; }
    if c.c00.y > c.c00.w && c.c10.y > c.c10.w && c.c01.y > c.c01.w && c.c11.y > c.c11.w { return false; }
    if c.c00.z > c.c00.w && c.c10.z > c.c10.w && c.c01.z > c.c01.w && c.c11.z > c.c11.w { return false; }

    let min_w = min(min(c.c00.w, c.c10.w), min(c.c01.w, c.c11.w));
    if min_w > 0.0 && c.c00.z <= c.c00.w && c.c10.z <= c.c10.w && c.c01.z <= c.c01.w && c.c11.z <= c.c11.w {
        let vp = F.viewport.xy;
        let sc = vec2<f32>(0.5, -0.5);
        let px0 = (c.c00.xy / c.c00.w * sc + 0.5) * vp;
        let px1 = (c.c10.xy / c.c10.w * sc + 0.5) * vp;
        let px2 = (c.c01.xy / c.c01.w * sc + 0.5) * vp;
        let px3 = (c.c11.xy / c.c11.w * sc + 0.5) * vp;
        let lo = min(min(px0, px1), min(px2, px3));
        let hi = max(max(px0, px1), max(px2, px3));
        let min_i = max(ceil(lo - 0.53), vec2<f32>(0.0));
        let max_i = min(floor(hi - 0.47), vp - 1.0);
        if any(min_i > max_i) { return false; }
        let max_z = max(max(c.c00.z / c.c00.w, c.c10.z / c.c10.w), max(c.c01.z / c.c01.w, c.c11.z / c.c11.w));
        if hiz_occluded(lo - 0.5, hi + 0.5, max_z) { return false; }
    }
    return true;
}

@compute @workgroup_size(64)
fn cull_pass1(
    @builtin(workgroup_id) g: vec3<u32>,
    @builtin(num_workgroups) grid: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let hiz_valid = (F.frame_index.w & 128u) != 0u;
    let batch_id = g.x + g.y * grid.x;
    if lane == 0u {
        let b = cull_batches[batch_id];
        let count = b.packed >> 16u;
        let sec_id = b.packed & 65535u;
        wg_first = b.first;
        wg_batch_count = count;
        wg_section = sec_id;
        wg_skip = 0u;
        atomicStore(&wg_retest_count, 0u);
        atomicStore(&wg_rmin_x, 0xFFFFu);
        atomicStore(&wg_rmin_y, 0xFFFFu);
        atomicStore(&wg_rmax_x, 0u);
        atomicStore(&wg_rmax_y, 0u);
        atomicStore(&wg_rmax_z, 0u);
        atomicStore(&wg_rflags, 0u);
        if count > 0u {
            let s = sections[sec_id];
            let origin = vec3<f32>(s.origin - F.cam_block.xyz) - F.cam_frac.xyz;
            let scale = f32(1u << s.level) * 0.125;
            wg_origin = origin;
            wg_scale = scale;
            if hiz_valid && section_occluded(s, origin, scale, F.prev_view_proj, false) {
                wg_skip = 1u;
                let rpos = atomicAdd(&state.counters[1], 1u);
                rejected_batches[rpos] = batch_id;
            }
        }
        if count == 0u || wg_skip != 0u {
            kept_meta[batch_id] = 0u;
        }
    }
    if lane < 8u {
        atomicStore(&wg_rmask[lane], 0u);
        atomicStore(&wg_kmask[lane], 0u);
    }
    workgroupBarrier();

    let count = wg_batch_count;
    if count == 0u || wg_skip != 0u { return; }
    let origin = wg_origin;
    let scale = wg_scale;
    let first = wg_first;
    let still = F.jitter.w > 0.5;
    let vp = F.viewport.xy;
    let vp_max = vp - 1.0;
    let sc = vec2<f32>(0.5, -0.5);

    var l_kmask = 0u;
    var l_rcnt = 0u;
    var l_rmin_x = 0xFFFFu;
    var l_rmin_y = 0xFFFFu;
    var l_rmax_x = 0u;
    var l_rmax_y = 0u;
    var l_rmax_z = 0u;
    var l_rflags = 0u;
    var l_rmask = 0u;

    var j = lane;
    var iter = 0u;
    while j < count {
        let src = first + j;
        let q = quads[src];
        let geom = decode_quad(q, origin, scale);
        if !geom_backface_culled(geom) {
            let c = project_geom(geom, F.view_proj);
            let outside = (c.c00.x < -c.c00.w && c.c10.x < -c.c10.w && c.c01.x < -c.c01.w && c.c11.x < -c.c11.w)
                || (c.c00.x > c.c00.w && c.c10.x > c.c10.w && c.c01.x > c.c01.w && c.c11.x > c.c11.w)
                || (c.c00.y < -c.c00.w && c.c10.y < -c.c10.w && c.c01.y < -c.c01.w && c.c11.y < -c.c11.w)
                || (c.c00.y > c.c00.w && c.c10.y > c.c10.w && c.c01.y > c.c01.w && c.c11.y > c.c11.w)
                || (c.c00.z > c.c00.w && c.c10.z > c.c10.w && c.c01.z > c.c01.w && c.c11.z > c.c11.w);
            if !outside {
                let min_w = min(min(c.c00.w, c.c10.w), min(c.c01.w, c.c11.w));
                let in_front = min_w > 0.0 && c.c00.z <= c.c00.w && c.c10.z <= c.c10.w && c.c01.z <= c.c01.w && c.c11.z <= c.c11.w;
                var lo = vec2<f32>(0.0);
                var hi = vp;
                var max_z = 1.0;
                var micro = false;
                if in_front {
                    let px0 = (c.c00.xy / c.c00.w * sc + 0.5) * vp;
                    let px1 = (c.c10.xy / c.c10.w * sc + 0.5) * vp;
                    let px2 = (c.c01.xy / c.c01.w * sc + 0.5) * vp;
                    let px3 = (c.c11.xy / c.c11.w * sc + 0.5) * vp;
                    lo = min(min(px0, px1), min(px2, px3));
                    hi = max(max(px0, px1), max(px2, px3));
                    let min_i = max(ceil(lo - 0.53), vec2<f32>(0.0));
                    let max_i = min(floor(hi - 0.47), vp_max);
                    micro = any(min_i > max_i);
                    max_z = max(max(c.c00.z / c.c00.w, c.c10.z / c.c10.w), max(c.c01.z / c.c01.w, c.c11.z / c.c11.w));
                }
                if !micro {
                    var occ = false;
                    if hiz_valid {
                        if still && in_front {
                            occ = hiz_occluded(lo - 1.0, hi + 1.0, max_z);
                        } else {
                            let pc = project_geom(geom, F.prev_view_proj);
                            occ = quad_clip_occluded(pc, false);
                        }
                    }
                    if occ {
                        l_rcnt += 1u;
                        l_rmask |= 1u << iter;
                        if !in_front {
                            l_rflags |= 1u;
                        } else {
                            let p0 = vec2<u32>(clamp(floor(lo), vec2<f32>(0.0), vp_max));
                            let p1 = vec2<u32>(clamp(ceil(hi), vec2<f32>(0.0), vp_max));
                            l_rmin_x = min(l_rmin_x, p0.x);
                            l_rmin_y = min(l_rmin_y, p0.y);
                            l_rmax_x = max(l_rmax_x, p1.x);
                            l_rmax_y = max(l_rmax_y, p1.y);
                            l_rmax_z = max(l_rmax_z, bitcast<u32>(max(max_z, 0.0)));
                        }
                    } else {
                        l_kmask |= 1u << iter;
                    }
                }
            }
        }
        j += 64u;
        iter += 1u;
    }

    let bit = 1u << (lane & 31u);
    let half = lane >> 5u;
    if l_kmask != 0u {
        if (l_kmask & 1u) != 0u { atomicOr(&wg_kmask[half], bit); }
        if (l_kmask & 2u) != 0u { atomicOr(&wg_kmask[2u + half], bit); }
        if (l_kmask & 4u) != 0u { atomicOr(&wg_kmask[4u + half], bit); }
        if (l_kmask & 8u) != 0u { atomicOr(&wg_kmask[6u + half], bit); }
    }
    if l_rcnt > 0u {
        atomicAdd(&wg_retest_count, l_rcnt);
        if l_rflags != 0u { atomicOr(&wg_rflags, l_rflags); }
        if l_rmin_x < 0xFFFFu {
            atomicMin(&wg_rmin_x, l_rmin_x);
            atomicMin(&wg_rmin_y, l_rmin_y);
            atomicMax(&wg_rmax_x, l_rmax_x);
            atomicMax(&wg_rmax_y, l_rmax_y);
            atomicMax(&wg_rmax_z, l_rmax_z);
        }
        if (l_rmask & 1u) != 0u { atomicOr(&wg_rmask[half], bit); }
        if (l_rmask & 2u) != 0u { atomicOr(&wg_rmask[2u + half], bit); }
        if (l_rmask & 4u) != 0u { atomicOr(&wg_rmask[4u + half], bit); }
        if (l_rmask & 8u) != 0u { atomicOr(&wg_rmask[6u + half], bit); }
    }
    workgroupBarrier();

    if lane == 0u {
        let w0 = atomicLoad(&wg_kmask[0]);
        let w1 = atomicLoad(&wg_kmask[1]);
        let w2 = atomicLoad(&wg_kmask[2]);
        let w3 = atomicLoad(&wg_kmask[3]);
        let w4 = atomicLoad(&wg_kmask[4]);
        let w5 = atomicLoad(&wg_kmask[5]);
        let w6 = atomicLoad(&wg_kmask[6]);
        let w7 = atomicLoad(&wg_kmask[7]);
        let ktotal = countOneBits(w0) + countOneBits(w1) + countOneBits(w2) + countOneBits(w3)
            + countOneBits(w4) + countOneBits(w5) + countOneBits(w6) + countOneBits(w7);
        kept_meta[batch_id] = ktotal;
        if ktotal > 0u {
            let stride = state.scan_info[0];
            let aidx = atomicAdd(&state.counters[4], 1u);
            kept_meta[stride + aidx] = batch_id;
            let mo = stride * 2u + aidx * 8u;
            kept_meta[mo] = w0;
            kept_meta[mo + 1u] = w1;
            kept_meta[mo + 2u] = w2;
            kept_meta[mo + 3u] = w3;
            kept_meta[mo + 4u] = w4;
            kept_meta[mo + 5u] = w5;
            kept_meta[mo + 6u] = w6;
            kept_meta[mo + 7u] = w7;
        }

        if atomicLoad(&wg_retest_count) > 0u {
            let ridx = atomicAdd(&state.counters[2], 1u);
            var rb: RetestBatch;
            rb.batch_id = batch_id;
            rb.min_x = atomicLoad(&wg_rmin_x);
            rb.min_y = atomicLoad(&wg_rmin_y);
            rb.max_x = atomicLoad(&wg_rmax_x);
            rb.max_y = atomicLoad(&wg_rmax_y);
            rb.max_z_bits = atomicLoad(&wg_rmax_z);
            rb.flags = atomicLoad(&wg_rflags);
            rb._pad = 0u;
            for (var m = 0u; m < 8u; m++) {
                rb.mask[m] = atomicLoad(&wg_rmask[m]);
            }
            retest_batches[ridx] = rb;
        }
    }
}

@compute @workgroup_size(256)
fn scan_pass1_blocks(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let base = wid.x * 512u;
    let n = state.scan_info[0];
    let i0 = base + lane;
    let i1 = base + lane + 256u;
    wg_scan[lane] = select(0u, kept_meta[i0], i0 < n);
    wg_scan[lane + 256u] = select(0u, kept_meta[i1], i1 < n);

    var offset = 1u;
    for (var d = 256u; d > 0u; d >>= 1u) {
        workgroupBarrier();
        if lane < d {
            let ai = offset * (2u * lane + 1u) - 1u;
            let bi = offset * (2u * lane + 2u) - 1u;
            wg_scan[bi] += wg_scan[ai];
        }
        offset <<= 1u;
    }
    if lane == 0u {
        state.block_sums[wid.x] = wg_scan[511];
        wg_scan[511] = 0u;
    }
    for (var d = 1u; d < 512u; d <<= 1u) {
        offset >>= 1u;
        workgroupBarrier();
        if lane < d {
            let ai = offset * (2u * lane + 1u) - 1u;
            let bi = offset * (2u * lane + 2u) - 1u;
            let t = wg_scan[ai];
            wg_scan[ai] = wg_scan[bi];
            wg_scan[bi] += t;
        }
    }
    workgroupBarrier();
    if i0 < n { kept_meta[i0] = wg_scan[lane]; }
    if i1 < n { kept_meta[i1] = wg_scan[lane + 256u]; }
}

@compute @workgroup_size(256)
fn scan_pass1_spine(@builtin(local_invocation_index) lane: u32) {
    let nb_blocks = state.scan_info[1];
    let b = lane * 8u;
    let v0 = select(0u, state.block_sums[b], b < nb_blocks);
    let v1 = select(0u, state.block_sums[b + 1u], b + 1u < nb_blocks);
    let v2 = select(0u, state.block_sums[b + 2u], b + 2u < nb_blocks);
    let v3 = select(0u, state.block_sums[b + 3u], b + 3u < nb_blocks);
    let v4 = select(0u, state.block_sums[b + 4u], b + 4u < nb_blocks);
    let v5 = select(0u, state.block_sums[b + 5u], b + 5u < nb_blocks);
    let v6 = select(0u, state.block_sums[b + 6u], b + 6u < nb_blocks);
    let v7 = select(0u, state.block_sums[b + 7u], b + 7u < nb_blocks);
    let s1 = v0;
    let s2 = s1 + v1;
    let s3 = s2 + v2;
    let s4 = s3 + v3;
    let s5 = s4 + v4;
    let s6 = s5 + v5;
    let s7 = s6 + v6;
    let sum8 = s7 + v7;
    wg_scan[lane] = sum8;

    var offset = 1u;
    for (var d = 128u; d > 0u; d >>= 1u) {
        workgroupBarrier();
        if lane < d {
            let ai = offset * (2u * lane + 1u) - 1u;
            let bi = offset * (2u * lane + 2u) - 1u;
            wg_scan[bi] += wg_scan[ai];
        }
        offset <<= 1u;
    }
    if lane == 0u {
        let total = wg_scan[255];
        atomicStore(&state.counters[0], total);
        wg_base = total;
        wg_scan[255] = 0u;
    }
    for (var d = 1u; d < 256u; d <<= 1u) {
        offset >>= 1u;
        workgroupBarrier();
        if lane < d {
            let ai = offset * (2u * lane + 1u) - 1u;
            let bi = offset * (2u * lane + 2u) - 1u;
            let t = wg_scan[ai];
            wg_scan[ai] = wg_scan[bi];
            wg_scan[bi] += t;
        }
    }
    workgroupBarrier();
    let pfx = wg_scan[lane];
    if b < nb_blocks { state.block_sums[b] = pfx; }
    if b + 1u < nb_blocks { state.block_sums[b + 1u] = pfx + s1; }
    if b + 2u < nb_blocks { state.block_sums[b + 2u] = pfx + s2; }
    if b + 3u < nb_blocks { state.block_sums[b + 3u] = pfx + s3; }
    if b + 4u < nb_blocks { state.block_sums[b + 4u] = pfx + s4; }
    if b + 5u < nb_blocks { state.block_sums[b + 5u] = pfx + s5; }
    if b + 6u < nb_blocks { state.block_sums[b + 6u] = pfx + s6; }
    if b + 7u < nb_blocks { state.block_sums[b + 7u] = pfx + s7; }

    if lane < 32u {
        let total = wg_base;
        let start = lane * PER_DRAW;
        let rem = select(0u, total - start, total > start);
        let count = min(rem, PER_DRAW);
        state.indirect[lane] = DrawIndexedArgs(
            count * 6u,
            select(0u, 1u, count > 0u),
            0u,
            i32(start * 4u),
            0u,
        );
    }
    if lane == 0u {
        let nb = atomicLoad(&state.counters[1]);
        if nb > 0u {
            let rb = (nb + 32767u) / 32768u;
            state.dispatch_args[0] = (nb + rb - 1u) / rb;
            state.dispatch_args[1] = rb;
            state.dispatch_args[2] = 1u;
        } else {
            state.dispatch_args[0] = 0u;
            state.dispatch_args[1] = 1u;
            state.dispatch_args[2] = 1u;
        }
        let nr = atomicLoad(&state.counters[2]);
        if nr > 0u {
            let rr = (nr + 32767u) / 32768u;
            state.dispatch_args[3] = (nr + rr - 1u) / rr;
            state.dispatch_args[4] = rr;
            state.dispatch_args[5] = 1u;
        } else {
            state.dispatch_args[3] = 0u;
            state.dispatch_args[4] = 1u;
            state.dispatch_args[5] = 1u;
        }
        let na = atomicLoad(&state.counters[4]);
        if na > 0u {
            let ra = (na + 32767u) / 32768u;
            state.dispatch_args[6] = (na + ra - 1u) / ra;
            state.dispatch_args[7] = ra;
            state.dispatch_args[8] = 1u;
        } else {
            state.dispatch_args[6] = 0u;
            state.dispatch_args[7] = 1u;
            state.dispatch_args[8] = 1u;
        }
    }
}

@compute @workgroup_size(64)
fn scatter_pass1(
    @builtin(workgroup_id) g: vec3<u32>,
    @builtin(num_workgroups) grid: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let aidx = g.x + g.y * grid.x;
    let na = atomicLoad(&state.counters[4]);
    if aidx >= na { return; }
    let stride = state.scan_info[0];
    if lane == 0u {
        let batch_id = kept_meta[stride + aidx];
        wg_base = state.block_sums[batch_id >> 9u] + kept_meta[batch_id];
        let b = cull_batches[batch_id];
        wg_first = b.first;
        wg_section = b.packed & 65535u;
    }
    if lane < 8u {
        wg_read_mask[lane] = kept_meta[stride * 2u + aidx * 8u + lane];
    }
    workgroupBarrier();

    let base = wg_base;
    let first = wg_first;
    let sec = wg_section;
    let half = lane >> 5u;
    let bit = lane & 31u;
    let lower_mask = (1u << bit) - 1u;
    let m0 = wg_read_mask[0];
    let m1 = wg_read_mask[1];
    let m2 = wg_read_mask[2];
    let m3 = wg_read_mask[3];
    let m4 = wg_read_mask[4];
    let m5 = wg_read_mask[5];
    let m6 = wg_read_mask[6];
    let m7 = wg_read_mask[7];
    let o0 = 0u;
    let o1 = countOneBits(m0);
    let o2 = o1 + countOneBits(m1);
    let o3 = o2 + countOneBits(m2);
    let o4 = o3 + countOneBits(m3);
    let o5 = o4 + countOneBits(m4);
    let o6 = o5 + countOneBits(m5);
    let o7 = o6 + countOneBits(m6);
    if half == 0u {
        if ((m0 >> bit) & 1u) != 0u { visible[base + o0 + countOneBits(m0 & lower_mask)] = vec2<u32>(first + lane, sec); }
        if ((m2 >> bit) & 1u) != 0u { visible[base + o2 + countOneBits(m2 & lower_mask)] = vec2<u32>(first + 64u + lane, sec); }
        if ((m4 >> bit) & 1u) != 0u { visible[base + o4 + countOneBits(m4 & lower_mask)] = vec2<u32>(first + 128u + lane, sec); }
        if ((m6 >> bit) & 1u) != 0u { visible[base + o6 + countOneBits(m6 & lower_mask)] = vec2<u32>(first + 192u + lane, sec); }
    } else {
        if ((m1 >> bit) & 1u) != 0u { visible[base + o1 + countOneBits(m1 & lower_mask)] = vec2<u32>(first + lane, sec); }
        if ((m3 >> bit) & 1u) != 0u { visible[base + o3 + countOneBits(m3 & lower_mask)] = vec2<u32>(first + 64u + lane, sec); }
        if ((m5 >> bit) & 1u) != 0u { visible[base + o5 + countOneBits(m5 & lower_mask)] = vec2<u32>(first + 128u + lane, sec); }
        if ((m7 >> bit) & 1u) != 0u { visible[base + o7 + countOneBits(m7 & lower_mask)] = vec2<u32>(first + 192u + lane, sec); }
    }
}

@compute @workgroup_size(64)
fn cull_pass2_batches(
    @builtin(workgroup_id) g: vec3<u32>,
    @builtin(num_workgroups) grid: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    if lane == 0u {
        let idx = g.x + g.y * grid.x;
        let nb = atomicLoad(&state.counters[1]);
        wg_skip = 1u;
        atomicStore(&wg_count, 0u);
        if idx < nb {
            let batch_id = rejected_batches[idx];
            let b = cull_batches[batch_id];
            let count = b.packed >> 16u;
            let sec_id = b.packed & 65535u;
            wg_first = b.first;
            wg_batch_count = count;
            wg_section = sec_id;
            if count > 0u {
                let s = sections[sec_id];
                let origin = vec3<f32>(s.origin - F.cam_block.xyz) - F.cam_frac.xyz;
                let scale = f32(1u << s.level) * 0.125;
                wg_origin = origin;
                wg_scale = scale;
                if !section_occluded(s, origin, scale, F.view_proj, true) {
                    wg_skip = 0u;
                }
            }
        }
    }
    workgroupBarrier();

    if wg_skip != 0u { return; }
    let count = wg_batch_count;
    let origin = wg_origin;
    let scale = wg_scale;
    let first = wg_first;

    var j = lane;
    while j < count {
        let src = first + j;
        if test_quad_pass2_exact(quads[src], origin, scale) {
            let pos = atomicAdd(&wg_count, 1u);
            wg_kept[pos] = src;
        }
        j += 64u;
    }
    workgroupBarrier();

    let kept = atomicLoad(&wg_count);
    if kept == 0u { return; }
    if lane == 0u {
        wg_base = atomicLoad(&state.counters[0]) + atomicAdd(&state.counters[3], kept);
    }
    workgroupBarrier();

    let base = wg_base;
    let sec = wg_section;
    var k = lane;
    while k < kept {
        visible[base + k] = vec2<u32>(wg_kept[k], sec);
        k += 64u;
    }
}

@compute @workgroup_size(64)
fn cull_pass2_retest(
    @builtin(workgroup_id) g: vec3<u32>,
    @builtin(num_workgroups) grid: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    if lane == 0u {
        let idx = g.x + g.y * grid.x;
        let nr = atomicLoad(&state.counters[2]);
        wg_skip = 1u;
        atomicStore(&wg_count, 0u);
        if idx < nr {
            let rb = retest_batches[idx];
            var occluded = false;
            if (rb.flags & 1u) == 0u {
                let lo = vec2<f32>(f32(rb.min_x) - 0.5, f32(rb.min_y) - 0.5);
                let hi = vec2<f32>(f32(rb.max_x) + 0.5, f32(rb.max_y) + 0.5);
                occluded = hiz_occluded(lo, hi, bitcast<f32>(rb.max_z_bits));
            }
            if !occluded {
                let b = cull_batches[rb.batch_id];
                let count = b.packed >> 16u;
                let sec_id = b.packed & 65535u;
                wg_first = b.first;
                wg_batch_count = count;
                wg_section = sec_id;
                let s = sections[sec_id];
                wg_origin = vec3<f32>(s.origin - F.cam_block.xyz) - F.cam_frac.xyz;
                wg_scale = f32(1u << s.level) * 0.125;
                for (var m = 0u; m < 8u; m++) {
                    wg_read_mask[m] = rb.mask[m];
                }
                wg_skip = 0u;
            }
        }
    }
    workgroupBarrier();

    if wg_skip != 0u { return; }
    let count = wg_batch_count;
    let origin = wg_origin;
    let scale = wg_scale;
    let first = wg_first;

    var j = lane;
    while j < count {
        if ((wg_read_mask[j >> 5u] >> (j & 31u)) & 1u) != 0u {
            let src = first + j;
            let c = project_geom(decode_quad(quads[src], origin, scale), F.view_proj);
            if !quad_clip_occluded(c, true) {
                let pos = atomicAdd(&wg_count, 1u);
                wg_kept[pos] = src;
            }
        }
        j += 64u;
    }
    workgroupBarrier();

    let kept = atomicLoad(&wg_count);
    if kept == 0u { return; }
    if lane == 0u {
        wg_base = atomicLoad(&state.counters[0]) + atomicAdd(&state.counters[3], kept);
    }
    workgroupBarrier();

    let base = wg_base;
    let sec = wg_section;
    var k = lane;
    while k < kept {
        visible[base + k] = vec2<u32>(wg_kept[k], sec);
        k += 64u;
    }
}

@compute @workgroup_size(32)
fn fill_indirect_pass2(@builtin(local_invocation_index) slot: u32) {
    let pass1_total = atomicLoad(&state.counters[0]);
    let pass2_total = atomicLoad(&state.counters[3]);
    let local_start = slot * PER_DRAW;
    let rem = select(0u, pass2_total - local_start, pass2_total > local_start);
    let count = min(rem, PER_DRAW);
    let start = pass1_total + local_start;
    state.indirect[32u + slot] = DrawIndexedArgs(
        count * 6u,
        select(0u, 1u, count > 0u),
        0u,
        i32(start * 4u),
        0u,
    );
}
