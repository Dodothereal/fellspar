@group(1) @binding(4) var albedo_tex: texture_2d_array<f32>;
@group(1) @binding(5) var surface_tex: texture_2d_array<f32>;
@group(1) @binding(6) var tex_smp: sampler;
@group(1) @binding(7) var far_smp: sampler;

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
    let c = unpack(vid);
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
    // A solid canopy spans whole groups of branches. Cutout leaves
    // retain the original one-block UVs supplied by the mesh.
    let scale = select(p.mat.x, 0.75, p.mat.y == 2.0);
    p.uv = select(select(vec2<f32>(b.x, -b.y), vec2<f32>(b.x, b.z), p.face == 2u || p.face == 3u), vec2<f32>(b.z, -b.y), p.face < 2u) * scale;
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
fn terrain_tone(i: Pixel, n: vec3<f32>, variation: f32) -> vec3<f32> {
    let terrain = step(0.001, abs(i.mat.w));
    // Gather the same field on a smaller footprint for a crown. It
    // breaks up light across one tree even after the leaf art averages
    // to a single texel. Both periods divide the world wrap exactly.
    let crown = i.mat.y == 2.0;
    let coord = (world_xz(i.rel) + vec2<f32>(0.62, -0.85) * world_y(i.rel)) * select(1.0 / 128.0, 1.0 / 32.0, crown);
    let field = textureSampleLevel(noise_tex, noise_smp, coord, 0.0).rg - vec2<f32>(0.5);
    let warm = field.g * terrain * 0.095;
    let contrast = select(vec3<f32>(0.48, 0.16, 0.0), vec3<f32>(1.18, 0.93, -0.075), crown);
    let patches = dot(vec3<f32>(field, 1.0), contrast) * terrain;
    // Keep distinct faces on overcast days and inside shadowed valleys.
    let side = (0.092 * abs(n.z) - 0.12 * abs(n.x)) * (1.0 - i.mat.z * 0.55);
    return vec3<f32>(1.0 + variation + patches + side) + vec3<f32>(warm, 0.0, -warm);
}

fn cell_hash(i: Pixel) -> f32 {
    let cell = vec3<i32>(floor(i.rel - face_normal(i.face) * 0.5 + F.cam_frac.xyz)) + F.cam_block.xyz;
    return hash_block(cell);
}

fn surface(i: Pixel, col: vec4<f32>, sur: vec4<f32>, hash: f32) -> vec3<f32> {
    let layer = i.layer;
    let face = i.face;
    let n0 = face_normal(face);
    var s: Surface;
    s.flat_normal = n0;
    let d = length(i.rel);
    if face < 6u {
        // Tangent frame follows the texture axes; relief fades with distance.
        let t = axis_u(face);
        let b = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), face == 2u || face == 3u);
        let k = 1.0 - smoothstep(40.0, 160.0, d);
        let nm = (sur.xy * 2.0 - 1.0) * k;
        s.normal = normalize(n0 + t * nm.x + b * nm.y);
    } else {
        s.normal = n0;
    }
    let v = (hash - 0.5) * 2.0 * abs(i.mat.w) * (1.0 - smoothstep(80.0, 192.0, d));
    s.albedo = col.rgb * terrain_tone(i, n0, v);
    s.light = i.light;
    s.ao = i.ao;
    s.gloss = max(sur.z, F.storm.x * 0.55 * max(n0.y, 0.0) * step(0.9, i.light.x));
    s.glow = sur.w;
    s.sheer = i.mat.z;
    if layer == LAYER_EMBER {
        let pulse = textureSampleLevel(noise_tex, noise_smp, world_xz(i.rel) * 0.03 + F.cam_frac.w * 0.01, 0.0).g;
        s.glow *= 0.7 + pulse * 0.9;
    }
    return fog(shade(s, i.rel, i.px), i.rel);
}

@fragment
fn fs_opaque(v: VOut) -> @location(0) vec4<f32> {
    let i = pixel(v.pos, v.light, v.ao, v.id);
    let h = cell_hash(i);
    // Natural rock and soil have no upright orientation. Mirror whole
    // tiles, keeping derivatives continuous across block borders so mip
    // selection cannot turn the joins into blurry lines.
    let flip = select(vec2<f32>(1.0), vec2<f32>(select(1.0, -1.0, h < 0.5), select(1.0, -1.0, fract(h * 2.0) < 0.5)), i.mat.w < 0.0);
    let uv = i.uv * flip;
    let dx = dpdx(i.uv) * flip;
    let dy = dpdy(i.uv) * flip;
    let col = textureSampleGrad(albedo_tex, tex_smp, uv, i.layer, dx, dy);
    let m = textureSampleGrad(surface_tex, tex_smp, uv, i.layer, dx, dy);
    let sur = vec4<f32>((m.xy - 0.5) * flip + 0.5, m.zw);
    return settle(surface(i, col, sur, h), v.pos.xy);
}

@fragment
fn fs_cutout(v: CutOut) -> @location(0) vec4<f32> {
    var i = pixel(v.pos, v.light, v.ao, v.id);
    i.uv = vec2<f32>(v.uv);
    let col = textureSample(albedo_tex, tex_smp, i.uv, i.layer);
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    if col.a < 0.42 { discard; }
    let sur = textureSampleGrad(surface_tex, tex_smp, i.uv, i.layer, dx, dy);
    return settle(surface(i, col, sur, cell_hash(i)), v.pos.xy);
}

// Land beyond the reach of relief, gloss and soft shadow edges.
@fragment
fn fs_far(v: VOut) -> @location(0) vec4<f32> {
    let i = pixel(v.pos, v.light, v.ao, v.id);
    let col = textureSample(albedo_tex, far_smp, i.uv, i.layer).rgb;
    let n = face_normal(i.face);
    let albedo = col * terrain_tone(i, n, 0.0);
    let sky = light_curve(i.light.x);
    let amb = mix(F.ambient_down.rgb, F.ambient_up.rgb, n.y * 0.5 + 0.5) * sky + vec3<f32>(0.0035, 0.0045, 0.0075);
    let facing = max(dot(n, F.light_dir.xyz), 0.0);
    // Leaves pass some light through, as they do up close.
    let direct = mix(facing, 0.42 + 0.45 * facing, i.mat.z);
    var sun = vec3<f32>(0.0);
    if direct > 0.0 {
        sun = F.light_color.rgb * direct * far_shadow(i.rel, n) * cloud_shade(i.rel) * smoothstep(0.35, 0.85, i.light.x);
    }
    let b = vec3<f32>(light_curve(i.light.y), light_curve(i.light.z), light_curve(i.light.w)) * 1.8;
    // Even when too small to animate, an ember fall is its own light
    // source. Avoid changing it into dark stone at the first coarse ring.
    let glow = select(0.0, 0.86 * mix(2.6, 1.05, F.sun_dir.w * sky), i.layer == LAYER_EMBER);
    let c = albedo * (amb * i.ao + sun * mix(i.ao, 1.0, 0.6) + b + glow);
    return settle(fog(c, i.rel), v.pos.xy);
}
