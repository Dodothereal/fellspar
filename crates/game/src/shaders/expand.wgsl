// Turns the CPU's list of visible quad runs into one entry per quad, so each
// pass is a handful of draws no matter how many sections are on screen.

struct Batch { first: u32, out: u32, packed: u32 };
@group(0) @binding(0) var<storage, read> batches: array<Batch>;
@group(0) @binding(1) var<storage, read_write> visible: array<vec2<u32>>;

@compute @workgroup_size(64)
fn main(@builtin(workgroup_id) g: vec3<u32>, @builtin(num_workgroups) grid: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let b = batches[g.x + g.y * grid.x];
    let count = b.packed >> 16u;
    let section = b.packed & 65535u;
    // At most 256 quads per batch. Keep consecutive lanes writing
    // consecutive entries without a dynamic loop counter on Metal.
    let src = b.first + lane;
    let dst = b.out + lane;
    if lane >= count { return; }
    visible[dst] = vec2<u32>(src, section);
    if lane + 64u >= count { return; }
    visible[dst + 64u] = vec2<u32>(src + 64u, section);
    if lane + 128u >= count { return; }
    visible[dst + 128u] = vec2<u32>(src + 128u, section);
    if lane + 192u >= count { return; }
    visible[dst + 192u] = vec2<u32>(src + 192u, section);
}
