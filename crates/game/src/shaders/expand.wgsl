// Turns the CPU's list of visible quad runs into one entry per quad, so each
// pass is a handful of draws no matter how many sections are on screen.

struct Batch { first: u32, count: u32, section: u32, out: u32 };
@group(0) @binding(0) var<storage, read> batches: array<Batch>;
@group(0) @binding(1) var<storage, read_write> visible: array<vec2<u32>>;

@compute @workgroup_size(64)
fn main(@builtin(workgroup_id) g: vec3<u32>, @builtin(local_invocation_index) i: u32) {
    let b = batches[g.x + g.y * 32768u];
    if i < b.count {
        visible[b.out + i] = vec2<u32>(b.first + i, b.section);
    }
}
