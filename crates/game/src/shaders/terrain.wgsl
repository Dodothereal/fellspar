@group(1) @binding(4) var albedo_tex: texture_2d_array<f32>;
@group(1) @binding(5) var surface_tex: texture_2d_array<f32>;
@group(1) @binding(6) var tex_smp: sampler;
@group(1) @binding(7) var far_smp: sampler;
@group(1) @binding(8) var oblique_smp: sampler;

// Everything else is rebuilt per pixel, see `rel_of`.
struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) light: vec4<HALF>,
    @location(1) ao: HALF,
    // layer | face << 10
    @location(2) @interpolate(flat) id: u32,
};
struct CutOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) light: vec4<HALF>,
    @location(1) ao: HALF,
    @location(2) @interpolate(flat) id: u32,
    @location(3) uv: vec2<HALF>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VOut {
    let c = unpack_quad(vid, false);
    var o: VOut;
    o.pos = F.view_proj * vec4<f32>(c.rel, 1.0);
    o.light = vec4<HALF>(c.light);
    o.ao = HALF(c.ao);
    o.id = c.layer | c.face << 10u;
    return o;
}

@vertex
fn vs_cut(@builtin(vertex_index) vid: u32) -> CutOut {
    let c = unpack(vid);
    var o: CutOut;
    o.pos = F.view_proj * vec4<f32>(c.rel, 1.0);
    o.light = vec4<HALF>(c.light);
    o.ao = HALF(c.ao);
    o.id = c.layer | c.face << 10u;
    o.uv = vec2<HALF>(c.uv);
    return o;
}

struct Pixel {
    rel: vec3<f32>,
    px: vec2<f32>,
    uv: vec2<f32>,
    light: vec4<f32>,
    ao: f32,
    layer: u32,
    face: u32,
    mat: vec4<f32>,
};

fn pixel(pos: vec4<f32>, light: vec4<HALF>, ao: HALF, id: u32) -> Pixel {
    var p: Pixel;
    p.rel = rel_of(pos);
    p.px = pos.xy;
    p.light = vec4<f32>(light);
    p.ao = f32(ao);
    p.layer = id & 1023u;
    p.face = id >> 10u;
    p.mat = materials[p.layer];
    // Textures are aligned to the world and repeat within a few blocks.
    let b = p.rel + F.cam_frac.xyz + vec3<f32>(F.cam_block.xyz & vec3<i32>(63));
    // A cutout leaf and its solid replacement share the same one-block tile.
    p.uv = select(select(vec2<f32>(b.x, -b.y), vec2<f32>(b.x, b.z), p.face == 2u || p.face == 3u), vec2<f32>(b.z, -b.y), p.face < 2u) * p.mat.x;
    if p.layer == LAYER_EMBER {
        // One art pixel per step. The falls descend quickly, pools drift
        // slowly. Both repeat at whole tile boundaries, even across chunks.
        let step = floor(F.cam_frac.w * 10.0);
        let flow = select(vec2<f32>(0.0, -step * 2.0), vec2<f32>(floor(step / 5.0), -floor(step / 8.0)), p.face == 2u);
        p.uv += fract(flow / 32.0);
    }
    return p;
}

// Keep broad color and relief coherent across detail levels and through
// the 16,384-block coordinate wrap. Project height into the same sample
// so large cliffs have strata instead of vertical strips of one color.
fn terrain_tone(i: Pixel, n: vec3<f32>, hash: f32, footprint: f32) -> vec3<f32> {
    // Keep distinct faces on overcast days and inside shadowed valleys.
    let side = (0.092 * abs(n.z) - 0.12 * abs(n.x)) * (1.0 - i.mat.z * 0.55);
    if i.mat.w == 0.0 { return vec3<f32>(1.0 + side); }

    let variation = (hash - 0.5) * 2.0 * abs(i.mat.w) * (1.0 - smoothstep(0.20, 0.80, footprint));
    let crown = i.mat.y == 2.0;
    let rate = select(1.0 / 128.0, 1.0 / 32.0, crown);
    // The noise texture has no mip chain. Ease out its contrast once a
    // pixel covers several branches, keeping the average crown brightness.
    let base = 1.0 + variation + side - select(0.0, 0.075, crown);
    let contrast = 1.0 - smoothstep(0.03, 0.16, footprint * rate);
    if contrast == 0.0 { return vec3<f32>(base); }
    let coord = (world_xz(i.rel) + vec2<f32>(0.62, -0.85) * world_y(i.rel)) * rate;
    let field = (textureSampleLevel(noise_tex, noise_smp, coord, 0.0).rg - vec2<f32>(0.5)) * contrast;
    let warm = field.g * 0.095;
    let patches = dot(field, select(vec2<f32>(0.48, 0.16), vec2<f32>(1.18, 0.93), crown));
    return vec3<f32>(base + patches) + vec3<f32>(warm, 0.0, -warm);
}

fn cell_hash(i: Pixel) -> f32 {
    let cell = vec3<i32>(floor(i.rel - face_normal(i.face) * 0.5 + F.cam_frac.xyz)) + F.cam_block.xyz;
    return hash_block(cell);
}

// The diffuse terms of shade() with a flat normal and one shadow tap.
// Keep the same AO, block-light tint, transmission and backlight.
fn distant_light(i: Pixel, n: vec3<f32>, glow: f32) -> vec3<f32> {
    let sky = light_curve(i.light.x);
    let amb = mix(F.ambient_down.rgb, F.ambient_up.rgb, n.y * 0.5 + 0.5) * sky + vec3<f32>(0.0035, 0.0045, 0.0075);
    let raw = dot(n, F.light_dir.xyz);
    let facing = max(raw, 0.0);
    let direct = mix(facing * smoothstep(-0.02, 0.08, raw), 0.42 + 0.45 * facing, i.mat.z);
    let seen = smoothstep(0.35, 0.85, i.light.x);
    var sun = vec3<f32>(0.0);
    if direct > 0.0 && seen > 0.0 {
        var back = 0.0;
        if i.mat.z > 0.0 {
            let t = sq(max(dot(normalize(i.rel), F.light_dir.xyz), 0.0));
            back = i.mat.z * t * t * t * 0.35;
        }
        sun = F.light_color.rgb * (direct + back) * far_shadow(i.rel, n) * cloud_shade(i.rel) * seen;
    }
    let b = vec3<f32>(light_curve(i.light.y), light_curve(i.light.z), light_curve(i.light.w));
    let block = b * vec3<f32>(1.9, 1.75, 1.8);
    return amb * i.ao + sun * mix(i.ao, 1.0, 0.6) + block * mix(i.ao, 1.0, 0.25) + glow * mix(2.6, 1.05, F.sun_dir.w * sky);
}

// Trilinear filtering uses the long axis in both directions. On an
// oblique floor or wall it can erase still-resolvable lateral texels.
// The parallelogram area / long axis estimates the short footprint.
// Once the long axis spans a whole tile the average colour is at least
// as close to a supersampled image, and much cheaper.
fn oblique(dx: vec2<f32>, dy: vec2<f32>, footprint: f32) -> bool {
    if footprint <= 1.0 / 32.0 || footprint >= 1.0 { return false; }
    return 2.0 * abs(dx.x * dy.y - dx.y * dy.x) < footprint * footprint;
}

fn surface(i: Pixel, col: vec4<f32>, dx: vec2<f32>, dy: vec2<f32>, flip: vec2<f32>, hash: f32, footprint: f32, filtered: bool) -> vec4<f32> {
    let n = face_normal(i.face);
    var color = col.rgb;
    if i.mat.y == 2.0 && col.a < 0.42 {
        // Where the solid crown closes a hole, show shaded leaves behind it.
        // Fully transparent texels in the finest mip have black RGB.
        color = textureSampleLevel(albedo_tex, far_smp, i.uv, i.layer, 3.0).rgb * 0.72;
    }
    let albedo = color * terrain_tone(i, n, hash, footprint);

    // F.rx is the change in view ray per pixel. A narrower lens or higher
    // resolution keeps relief longer, even after a section changes passes.
    // Bound the range so the small shadow cascades stay in use at low
    // resolution and extreme zoom never pays for gloss kilometres away.
    let pitch2 = dot(i.rel, i.rel) * clamp(dot(F.rx.xyz, F.rx.xyz), sq(1.0 / 4096.0), sq(1.0 / 640.0));
    // Dither only the change in shadow filter, after relief has faded out.
    let detailed = pitch2 < sq(0.18 + dither(i.px) * 0.05);
    // Coarse meshes can carry skylight alone. Read average emission from
    // the one-texel mip instead of inferring it from incoming block light.
    // Only glowing materials still need their pattern beyond relief range.
    var sur = vec4<f32>(0.0);
    if !detailed && i.mat.y != 2.0 {
        sur = textureLoad(surface_tex, vec2<i32>(0), i.layer, textureNumLevels(surface_tex) - 1u);
    }
    if detailed || (sur.w > 0.0 && footprint < 1.0) {
        if filtered {
            sur = textureSampleGrad(surface_tex, oblique_smp, i.uv * flip, i.layer, dx * flip, dy * flip);
        } else {
            sur = textureSampleGrad(surface_tex, tex_smp, i.uv * flip, i.layer, dx * flip, dy * flip);
        }
    }
    var glow = sur.w;
    if i.layer == LAYER_EMBER {
        let pulse = textureSampleLevel(noise_tex, noise_smp, world_xz(i.rel) * 0.03 + F.cam_frac.w * 0.01, 0.0).g;
        glow *= 0.7 + pulse * 0.9;
    }
    var c: vec3<f32>;
    if detailed {
        let relief = 1.0 - smoothstep(sq(0.055), sq(0.18), pitch2);
        var s: Surface;
        s.albedo = albedo;
        s.flat_normal = n;
        s.normal = n;
        if i.face < 6u {
            let b = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), i.face == 2u || i.face == 3u);
            let nm = (sur.xy * 2.0 - 1.0) * flip * relief;
            s.normal = normalize(n + axis_u(i.face) * nm.x + b * nm.y);
        }
        s.light = i.light;
        s.ao = i.ao;
        s.gloss = max(sur.z, F.storm.x * 0.55 * max(n.y, 0.0) * step(0.9, i.light.x)) * relief;
        s.glow = glow;
        s.sheer = i.mat.z;
        c = shade(s, i.rel, i.px);
    } else {
        c = albedo * distant_light(i, n, glow);
    }
    return settle(fog(c, i.rel), i.px);
}

// Near and far sections share the same pipeline. Resolve detail per pixel.
@fragment
fn fs_opaque(v: VOut) -> OpaqueOutput {
    var i = pixel(v.pos, v.light, v.ao, v.id);
    // Differentiate before per-cell mirroring so block seams stay sharp.
    var dx = dpdx(i.uv);
    var dy = dpdy(i.uv);
    var footprint = sqrt(max(dot(dx, dx), dot(dy, dy)));
    // For opaque axis-aligned blocks, the world-space face is a plane.
    // Recover its exact eighth-block depth then differentiate the ray/plane
    // intersection. Unlike helper-lane differences, these gradients are
    // independent of triangles, tile scheduling and neighboring faces.
    // Sloping fluid surfaces and canopies retain their existing filters.
    // The differences above still rule out surfaces that are clearly too
    // near, too far or facing the camera, with a margin for their error.
    var filtered = false;
    if SUPPORT_OBLIQUE_FILTER && footprint > 1.0 / 40.0 && footprint < 1.1
        && 1.7 * abs(dx.x * dy.y - dx.y * dy.x) < footprint * footprint
        && i.mat.y != 2.0 && i.layer != LAYER_EMBER && i.face < 6u {
        let axis = i.face >> 1u;
        let ray = F.r0.xyz + F.rx.xyz * v.pos.x + F.ry.xyz * v.pos.y;
        if abs(ray[axis]) > 1e-6 {
            let plane = round((i.rel[axis] + F.cam_frac[axis]) * 8.0) * 0.125 - F.cam_frac[axis];
            let depth = plane / ray[axis];
            let rel = ray * depth;
            let drx = (F.rx.xyz - ray * (F.rx[axis] / ray[axis])) * depth;
            let dry = (F.ry.xyz - ray * (F.ry[axis] / ray[axis])) * depth;
            let tx = select(select(drx.xy * vec2<f32>(1.0, -1.0), drx.xz, axis == 1u), drx.zy * vec2<f32>(1.0, -1.0), axis == 0u) * i.mat.x;
            let ty = select(select(dry.xy * vec2<f32>(1.0, -1.0), dry.xz, axis == 1u), dry.zy * vec2<f32>(1.0, -1.0), axis == 0u) * i.mat.x;
            let major = sqrt(max(dot(tx, tx), dot(ty, ty)));
            filtered = oblique(tx, ty, major);
            if filtered {
                let b = rel + F.cam_frac.xyz + vec3<f32>(F.cam_block.xyz & vec3<i32>(63));
                i.uv = select(select(b.xy * vec2<f32>(1.0, -1.0), b.xz, axis == 1u), b.zy * vec2<f32>(1.0, -1.0), axis == 0u) * i.mat.x;
                dx = tx;
                dy = ty;
                footprint = major;
            }
        }
    }
    var h = 0.5;
    var flip = vec2<f32>(1.0);
    var col: vec4<f32>;
    if footprint >= 1.0 {
        // A whole tile falls inside one pixel. Its coverage-weighted linear
        // average is already in the last mip. Skip filtering and cell work.
        col = textureLoad(albedo_tex, vec2<i32>(0), i.layer, textureNumLevels(albedo_tex) - 1u);
    } else {
        if i.mat.w != 0.0 { h = cell_hash(i); }
        if i.mat.w < 0.0 {
            flip = select(vec2<f32>(1.0), vec2<f32>(-1.0), vec2<f32>(h, fract(h * 2.0)) < vec2<f32>(0.5));
        }
        if filtered {
            col = textureSampleGrad(albedo_tex, oblique_smp, i.uv * flip, i.layer, dx * flip, dy * flip);
        } else {
            col = textureSampleGrad(albedo_tex, tex_smp, i.uv * flip, i.layer, dx * flip, dy * flip);
        }
    }
    return opaque_output(surface(i, col, dx, dy, flip, h, footprint, filtered));
}

@fragment
fn fs_cutout(v: CutOut) -> OpaqueOutput {
    var i = pixel(v.pos, v.light, v.ao, v.id);
    if i.face >= 6u { i.uv = vec2<f32>(v.uv); }
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    let col = textureSampleGrad(albedo_tex, tex_smp, i.uv, i.layer, dx, dy);
    if col.a < 0.42 {
        // Only close canopy holes, never the gaps around grass or sprays.
        // Finish before the renderer starts drawing solid leaves at 150.
        if i.mat.y != 2.0 || i.face >= 6u || dither(i.px) >= smoothstep(96.0, 146.0, length(i.rel)) { discard; }
    }
    let footprint = sqrt(max(dot(dx, dx), dot(dy, dy)));
    return opaque_output(surface(i, col, dx, dy, vec2<f32>(1.0), cell_hash(i), footprint, false));
}
