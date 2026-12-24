@group(1) @binding(4) var albedo_tex: texture_2d_array<f32>;
@group(1) @binding(5) var surface_tex: texture_2d_array<f32>;
@group(1) @binding(6) var tex_smp: sampler;
@group(1) @binding(7) var far_smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) light: vec4<f32>,
    @location(3) ao: f32,
    @location(4) @interpolate(flat) id: vec2<u32>,
    @location(5) @interpolate(flat) mat: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VOut {
    let c = unpack(vid);
    var o: VOut;
    o.pos = F.view_proj * vec4<f32>(c.rel, 1.0);
    o.rel = c.rel;
    o.uv = c.uv;
    o.light = c.light;
    o.ao = c.ao;
    o.id = vec2<u32>(c.layer, c.face);
    o.mat = materials[c.layer];
    return o;
}

fn surface(i: VOut, col: vec4<f32>, front: bool) -> vec3<f32> {
    let layer = i.id.x;
    let face = i.id.y;
    let sur = textureSample(surface_tex, tex_smp, i.uv, layer);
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
    // Gentle per-block variation breaks up tiling without visible squares.
    let cell = vec3<i32>(floor(i.rel - n0 * 0.5 + F.cam_frac.xyz)) + F.cam_block.xyz;
    let v = (hash_block(cell) - 0.5) * 2.0 * i.mat.w * (1.0 - smoothstep(60.0, 180.0, d));
    let big = textureSampleLevel(noise_tex, noise_smp, world_xz(i.rel) * 0.006, 0.0).r - 0.5;
    s.albedo = col.rgb * (1.0 + v + big * 0.22 * step(0.001, i.mat.w));
    s.light = i.light;
    s.ao = i.ao;
    s.gloss = max(sur.z, F.storm.x * 0.55 * max(n0.y, 0.0) * step(0.9, i.light.x));
    s.glow = sur.w;
    s.sheer = i.mat.z;
    if i.id.x == LAYER_EMBER {
        let pulse = textureSampleLevel(noise_tex, noise_smp, world_xz(i.rel) * 0.03 + F.cam_frac.w * 0.01, 0.0).g;
        s.glow *= 0.7 + pulse * 0.9;
    }
    return fog(shade(s, i.rel, i.pos.xy), i.rel);
}

@fragment
fn fs_opaque(i: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let col = textureSample(albedo_tex, tex_smp, i.uv, i.id.x);
    return vec4<f32>(surface(i, col, front), 1.0);
}

@fragment
fn fs_cutout(i: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let col = textureSample(albedo_tex, tex_smp, i.uv, i.id.x);
    let c = surface(i, col, front);
    if col.a < 0.42 { discard; }
    return vec4<f32>(c, 1.0);
}

// Land beyond the reach of relief, gloss and soft shadow edges.
@fragment
fn fs_far(i: VOut) -> @location(0) vec4<f32> {
    let col = textureSample(albedo_tex, far_smp, i.uv, i.id.x).rgb;
    let n = face_normal(i.id.y);
    let big = textureSampleLevel(noise_tex, noise_smp, world_xz(i.rel) * 0.006, 0.0).r - 0.5;
    let albedo = col * (1.0 + big * 0.22 * step(0.001, i.mat.w));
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
    let c = albedo * (amb * i.ao + sun * mix(i.ao, 1.0, 0.6) + b);
    return vec4<f32>(fog(c, i.rel), 1.0);
}
