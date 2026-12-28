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
    // Crossed foliage goes through vs_shadow_cut with its UVs and wind.
    let v = pull_vertex(vid);
    // Scale is a power of two. Keep this exact multiply and camera offset
    // together so Metal cannot fold the offset into the projection.
    let rel = align_fluid(v, fma(block_corner(v), vec3<f32>(v.scale), v.origin));
    var p = C.matrix * vec4<f32>(rel, 1.0);
    // Casters behind the near plane still cast.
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
