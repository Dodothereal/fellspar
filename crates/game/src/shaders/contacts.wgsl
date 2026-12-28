// One box per body or paw, rendered on its back faces. Reconstruct the
// surface inside it, so shade stops at steps, gaps and nearer objects.
struct GroundContact {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) centre: vec4<f32>,
    @location(1) @interpolate(flat) axes: vec4<f32>,
    @location(2) @interpolate(flat) reach: f32,
};

@vertex
fn vs_contact(@builtin(vertex_index) v: u32, @location(0) centre: vec4<f32>, @location(1) axes: vec4<f32>) -> GroundContact {
    let c = vec3<f32>(vec3<u32>(v, v >> 1u, v >> 2u) & vec3<u32>(1u));
    let xz = axes.xy * (c.x * 2.0 - 1.0) + axes.zw * (c.z * 2.0 - 1.0);
    let reach = min(1.25, length(axes.zw) * 1.18);
    let p = centre.xyz + vec3<f32>(xz.x, mix(-reach, 0.06, c.y), xz.y);
    let inv = vec2<f32>(1.0) / vec2<f32>(dot(axes.xy, axes.xy), dot(axes.zw, axes.zw));
    return GroundContact(F.view_proj * vec4<f32>(p, 1.0), centre, axes * inv.xxyy, reach);
}

@fragment
fn fs_contact(i: GroundContact) -> @location(0) vec4<f32> {
    let depth = textureLoad(scene_depth, vec2<i32>(i.pos.xy), 0);
    if depth <= 0.0 || depth >= 0.92 { discard; }
    let ray = F.r0.xyz + F.rx.xyz * i.pos.x + F.ry.xyz * i.pos.y;
    let d = ray * (F.view_proj[3].z / depth) - i.centre.xyz;
    let uv = vec2<f32>(dot(d.xz, i.axes.xy), dot(d.xz, i.axes.zw));
    let proximity = sq(max(0.0, 1.0 - dot(uv, uv)));
    let height = (1.0 - smoothstep(0.0, i.reach, -d.y)) * (1.0 - smoothstep(0.005, 0.06, d.y));
    return vec4<f32>(0.0, 0.0, 0.0, proximity * height * i.centre.w);
}
