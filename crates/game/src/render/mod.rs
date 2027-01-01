//! Draws the world into any colour target, on screen or off.

pub mod actors;
pub mod gpu;
mod horizon;
mod reflection;
mod shadow_clip;
pub mod sky;
pub mod terrain;
pub mod ui;

use crate::paint::{self, brush};
use actors::{ActorPass, HandData, Stage};
use fellspar_core::stream::{SceneEvent, Streamer};
use fellspar_core::tex::Tex;
use fellspar_core::worldgen::Dimension;
use glam::{DVec3, Mat4, Vec3, Vec4};
use gpu::{Gpu, view};
use std::sync::{Arc, Mutex};
use terrain::{DrawLists, Frustum, PER_DRAW, Reflection, Run, Terrain, ViewSet};
use wgpu::TextureFormat as Fmt;

const DEPTH: Fmt = Fmt::Depth32Float;
/// Finished frames keep full precision; the scene itself is dithered into a
/// format half the size, which matters on tile-based GPUs.
const HDR: Fmt = Fmt::Rgba16Float;
const CASCADES: usize = 4;
/// Half-width of each shadow cascade in blocks.
const CASCADE_REACH: [f32; CASCADES] = [26.0, 84.0, 290.0, 1100.0];
const BLOOM_LEVELS: usize = 6;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameData {
    view_proj: Mat4,
    inv_view_proj: Mat4,
    reproject: Mat4,
    shadow: [Mat4; 4],
    shadow_texel: Vec4,
    cam_block: [i32; 4],
    cam_frac: Vec4,
    sun_dir: Vec4,
    light_dir: Vec4,
    light_color: Vec4,
    moon_a: Vec4,
    moon_b: Vec4,
    zenith: Vec4,
    horizon: Vec4,
    glow: Vec4,
    ambient_up: Vec4,
    ambient_down: Vec4,
    fog: Vec4,
    viewport: Vec4,
    weather: Vec4,
    storm: Vec4,
    frame_index: [u32; 4],
    jitter: Vec4,
    wash: Vec4,
    r0: Vec4,
    rx: Vec4,
    ry: Vec4,
    reflection: Mat4,
    inv_reflection: Mat4,
    mirror_eye: Vec4,
    hand_reproject: Mat4,
    prev_view_proj: Mat4,
}

/// Where the camera is and what the air is like.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub dimension: Dimension,
    pub eye: DVec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov_y: f32,
    /// Real time in seconds, for animation.
    pub clock: f32,
    /// World time in days.
    pub days: f64,
    pub wind: f32,
    pub clouds: f32,
    pub rain: f32,
    pub snow: f32,
    pub flash: f32,
    /// 0 open air, 1 water, 2 emberflow.
    pub submerged: u8,
    /// Blocks to the top of the fluid column at the interpolated eye.
    pub immersion: f32,
    /// Skylight at the waterline, used for shafts without shadow maps.
    pub water_sky: f32,
    pub exposure: f32,
    pub night_fill: f32,
    pub horizon: f32,
    /// Colour and strength of a full-screen wash, for damage and sleep.
    pub wash: [f32; 4],
}

impl Default for Scene {
    fn default() -> Self {
        Scene {
            dimension: Dimension::Surface,
            eye: DVec3::new(0.0, 80.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov_y: 70f32.to_radians(),
            clock: 0.0,
            days: 0.42,
            wind: 0.6,
            clouds: 0.42,
            rain: 0.0,
            snow: 0.0,
            flash: 0.0,
            submerged: 0,
            immersion: 0.0,
            water_sky: 1.0,
            exposure: 1.0,
            night_fill: 0.0,
            horizon: 8192.0,
            wash: [0.0; 4],
        }
    }
}

impl Scene {
    /// Use the eye that will actually be rendered, including bob and
    /// interpolation. Player physics can be a tick ahead at the waterline.
    pub fn in_world(mut self, world: &fellspar_core::world::World) -> Self {
        use fellspar_core::{block::id, physics::fluid_top};
        let p = self.eye.floor().as_ivec3();
        self.submerged = 0;
        self.immersion = 0.0;
        self.water_sky = 1.0;
        if let Some((fluid, mut top)) = fluid_top(world, p.x, p.y, p.z).filter(|(_, top)| *top > self.eye.y) {
            self.submerged = if fluid == id::WATER { 1 } else { 2 };
            // The liquid is optically opaque beyond this point. Bound the
            // scan even in an arbitrarily high, player-built water column.
            if fluid == id::WATER {
                for y in p.y + 1..=p.y + 128 {
                    if top < y as f64 { break; }
                    let Some((id::WATER, next)) = fluid_top(world, p.x, y, p.z) else { break };
                    top = next;
                }
                // A roof directly over a pool can occlude its entire surface.
                // Sample above the water, where depth hasn't attenuated the sun.
                // Interpolate across cell centres to avoid a flash at each edge.
                let pos = self.eye - DVec3::splat(0.5);
                let cell = pos.floor().as_ivec3();
                let frac = (pos - pos.floor()).as_vec3();
                let light = |x, z| (world.light_at(x, top.ceil() as i32, z) & 15) as f32 / 15.0;
                let row = |z| light(cell.x, z) * (1.0 - frac.x) + light(cell.x + 1, z) * frac.x;
                let sky = row(cell.z) * (1.0 - frac.z) + row(cell.z + 1) * frac.z;
                self.water_sky = sky * sky;
            }
            self.immersion = (top - self.eye.y) as f32;
        }
        self
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, -cy * cp)
    }

    fn view(&self, forward: Vec3) -> Mat4 {
        let up = Vec3::Y * self.roll.cos() + forward.cross(Vec3::Y).normalize_or_zero() * self.roll.sin();
        look_along(forward, up)
    }

    pub fn frustum(&self, aspect: f32) -> Frustum {
        Frustum::new(&(perspective(self.fov_y, aspect, 0.06) * self.view(self.forward())))
    }

    /// Project a world marker using the same zoom, pitch and bank as the scene.
    pub fn screen_point(&self, point: DVec3, size: glam::Vec2) -> Option<glam::Vec2> {
        let clip = perspective(self.fov_y, size.x / size.y, 0.06)
            * self.view(self.forward()) * (point - self.eye).as_vec3().extend(1.0);
        if clip.w <= 0.06 { return None; }
        let ndc = clip.truncate().truncate() / clip.w;
        Some((glam::vec2(ndc.x, -ndc.y) + 1.0) * size * 0.5)
    }

    pub fn water_frustum(&self, aspect: f32) -> Frustum {
        let fov = 2.0 * reflection::guard((self.fov_y * 0.5).tan()).atan();
        Frustum::new(&(perspective(fov, aspect, 0.05) * self.view(self.forward())))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Quality {
    /// Shadow map width; 0 turns shadows off.
    pub shadow_size: u32,
    pub cascades: usize,
    pub taa: bool,
    pub bloom: bool,
    /// Integrate sunlight through the water between the eye and the scene.
    pub sunbeams: bool,
    /// 0 sky only, 1 screen-space, 2 mirrored landscape.
    pub reflections: u8,
    /// Internal resolution relative to the output.
    pub scale: f32,
}

impl Default for Quality {
    fn default() -> Self {
        Quality { shadow_size: 2048, cascades: 4, taa: true, bloom: true, sunbeams: true, reflections: 2, scale: 1.0 }
    }
}

fn color_target(format: Fmt, blend: Option<wgpu::BlendState>) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })
}

// Keep a copy of the scene for refraction. When temporal smoothing
// and animated subjects coincide, mark their visible pixels too. Omit
// the third attachment entirely for still landscapes and light settings.
type ScenePipelines = [wgpu::RenderPipeline; 2];

fn scene_pipelines(gpu: &Gpu, make: impl Fn(&[Option<wgpu::ColorTargetState>]) -> wgpu::RenderPipeline) -> ScenePipelines {
    let scene = color_target(gpu.scene_format(), None);
    let targets = [scene.clone(), scene, color_target(Fmt::R8Unorm, None)];
    [make(&targets[..2]), make(&targets)]
}

struct TargetLayouts {
    water: wgpu::BindGroupLayout,
    contact: wgpu::BindGroupLayout,
    post: wgpu::BindGroupLayout,
    hiz_depth: wgpu::BindGroupLayout,
    hiz_mip: wgpu::BindGroupLayout,
    hiz_read: wgpu::BindGroupLayout,
}

struct Targets {
    size: (u32, u32),
    finish_flags: u32,
    background: wgpu::TextureView,
    depth: wgpu::TextureView,
    hdr_view: wgpu::TextureView,
    moving: wgpu::TextureView,
    history: [wgpu::TextureView; 2],
    bloom: Vec<wgpu::TextureView>,
    hiz_read_bind: wgpu::BindGroup,
    hiz_passes: Vec<(bool, wgpu::BindGroup, u32, u32)>,
    water_bind: wgpu::BindGroup,
    contact_bind: wgpu::BindGroup,
    reflected: wgpu::TextureView,
    window: wgpu::TextureView,
    reflected_actors: wgpu::TextureView,
    reflected_depth: wgpu::TextureView,
    shafts: wgpu::TextureView,
    taa_bind: [[wgpu::BindGroup; 2]; 2],
    /// By source: either history buffer, or the raw scene.
    down_bind: [Vec<wgpu::BindGroup>; 3],
    up_bind: Vec<wgpu::BindGroup>,
    final_bind: [wgpu::BindGroup; 3],
}

type ShadowDraw = (usize, Frustum, Option<shadow_clip::Clip>);

struct Cascade {
    clip: Option<shadow_clip::Clip>,
    /// Matrix for positions relative to `eye`.
    matrix: Mat4,
    eye: DVec3,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    view: wgpu::TextureView,
    fresh: bool,
    updated: f32,
    forward: Vec3,
    light: Vec3,
    dirty: bool,
}

/// GPU time per stage in milliseconds.
#[derive(Clone, Copy, Default, Debug)]
pub struct GpuTimes {
    pub expand: f32,
    pub shadow: f32,
    pub opaque: f32,
    pub blend: f32,
    pub mirror: f32,
    pub post: f32,
    pub total: f32,
    pub pass1: f32,
    pub hiz: f32,
    pub cull2: f32,
    pub pass2: f32,
    pub taa: f32,
    pub bloom: f32,
    pub finish: f32,
}

struct Timing {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    busy: Arc<Mutex<Option<bool>>>,
    period: f32,
    stages: [bool; STAGES as usize],
    shafts: bool,
    raw: bool,
}
const STAGES: u32 = 13;

/// Keep the scene and its overlay in the same submission. Map profiling
/// results only after the resolve commands have reached the queue.
pub struct Frame {
    pub encoder: wgpu::CommandEncoder,
    readback: bool,
}

pub struct Renderer {
    pub gpu: Gpu,
    pending: [Option<wgpu::SubmissionIndex>; 2],
    pub terrain: Terrain,
    pub actors: ActorPass,
    pub quality: Quality,
    pub times: GpuTimes,
    /// Milliseconds the last frame spent uploading, listing and encoding.
    pub spent: [f32; 3],
    frame_buf: wgpu::Buffer,
    frame_layout: wgpu::BindGroupLayout,
    frame_bind: wgpu::BindGroup,
    frame_lite: wgpu::BindGroup,
    frame_cull: wgpu::BindGroup,
    shadow_map: wgpu::Texture,
    shadow_smp: wgpu::Sampler,
    noise_view: wgpu::TextureView,
    noise_smp: wgpu::Sampler,
    linear: wgpu::Sampler,
    land_layout: wgpu::BindGroupLayout,
    land_bind: wgpu::BindGroup,
    land_generation: u32,
    materials: wgpu::Buffer,
    pub albedo: wgpu::TextureView,
    surface: wgpu::TextureView,
    tex_smp: wgpu::Sampler,
    far_smp: wgpu::Sampler,
    oblique_smp: wgpu::Sampler,
    cascade_layout: wgpu::BindGroupLayout,
    cascades: Vec<Cascade>,
    redraws: Vec<ShadowDraw>,
    #[cfg(test)]
    unpruned_shadows: bool,
    target_layouts: TargetLayouts,
    opaque: ScenePipelines,
    cutout: ScenePipelines,
    blend: [[wgpu::RenderPipeline; 2]; 2],
    contact: [wgpu::RenderPipeline; 2],
    reflect_opaque: wgpu::RenderPipeline,
    reflect_land: wgpu::RenderPipeline,
    window_land: wgpu::RenderPipeline,
    reflect_sky: wgpu::RenderPipeline,
    mirror: reflection::Mirror,
    sky_pipe: ScenePipelines,
    shadow_pipe: wgpu::RenderPipeline,
    shadow_cut: wgpu::RenderPipeline,
    shafts: wgpu::RenderPipeline,
    taa: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    hiz_depth_pipe: wgpu::ComputePipeline,
    hiz_mip_pipe: wgpu::ComputePipeline,
    targets: Targets,
    timing: Option<Timing>,
    /// GPU timestamp queries are needed for benchmarks and F3 only.
    pub measure: bool,
    frame: u32,
    /// Frames since history was last reset.
    settled: u32,
    last: Option<(Mat4, DVec3)>,
    last_jittered: Option<(Mat4, DVec3)>,
    last_grip: Option<(u16, Mat4)>,
}

fn entry(binding: u32, vis: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty, count: None }
}
fn storage() -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }
}
fn uniform() -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }
}
fn texture(dim: wgpu::TextureViewDimension, depth: bool) -> wgpu::BindingType {
    let sample_type = if depth { wgpu::TextureSampleType::Depth } else { wgpu::TextureSampleType::Float { filterable: true } };
    wgpu::BindingType::Texture { sample_type, view_dimension: dim, multisampled: false }
}

/// Low sub-pixel sequence for temporal anti-aliasing.
fn halton(mut i: u32, b: u32) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}

impl Renderer {
    pub fn new(gpu: Gpu, output: Fmt, width: u32, height: u32, quality: Quality) -> Renderer {
        // The procedural painters are pure CPU work. Let them run while the
        // main thread asks the graphics driver to compile the pipelines.
        // On single-core hosts, or if called from a Rayon worker, stay inline.
        let asset_job = (rayon::current_thread_index().is_none() && rayon::current_num_threads() > 1)
            .then(|| std::thread::Builder::new().name("fellspar-art".into()).spawn(prepare_assets).ok()).flatten();
        use wgpu::ShaderStages as S;
        use wgpu::TextureViewDimension as D;
        let dev = &gpu.device;
        let both = S::VERTEX | S::FRAGMENT;
        let layout = |label: &str, e: &[wgpu::BindGroupLayoutEntry]| dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: e });
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

        let frame_layout = layout(
            "frame",
            &[
                entry(0, both, uniform()),
                entry(1, S::FRAGMENT, texture(D::D2Array, true)),
                entry(2, S::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
                entry(3, both, texture(D::D2, false)),
                entry(4, both, sampler),
            ],
        );
        let lite_layout = layout("frame lite", &[entry(0, both, uniform())]);
        let land_layout = layout(
            "land",
            &[
                entry(0, S::VERTEX, storage()),
                entry(1, S::VERTEX, storage()),
                entry(2, S::VERTEX, storage()),
                entry(3, both, storage()),
                entry(4, S::FRAGMENT, texture(D::D2Array, false)),
                entry(5, S::FRAGMENT, texture(D::D2Array, false)),
                entry(6, S::FRAGMENT, sampler),
                entry(7, S::FRAGMENT, sampler),
                entry(8, S::FRAGMENT, sampler),
            ],
        );
        let cascade_layout = layout("cascade", &[entry(0, S::VERTEX, uniform())]);
        let water_layout = layout("water", &[
            entry(0, S::FRAGMENT, texture(D::D2, false)),
            entry(1, S::FRAGMENT, texture(D::D2, true)),
            entry(2, S::FRAGMENT, sampler),
            entry(3, S::FRAGMENT, texture(D::D2, false)),
            entry(4, S::FRAGMENT, texture(D::D2, false)),
            entry(5, S::FRAGMENT, texture(D::D2, false)),
        ]);
        let contact_layout = layout("ground depth", &[entry(1, S::FRAGMENT, texture(D::D2, true))]);
        let post_layout = layout(
            "post",
            &[entry(0, S::FRAGMENT, texture(D::D2, false)), entry(1, S::FRAGMENT, sampler), entry(2, S::FRAGMENT, texture(D::D2, false)),
              entry(3, S::FRAGMENT, texture(D::D2, true)), entry(4, S::FRAGMENT, texture(D::D2, false))],
        );

        // Shaders.
        let (enable, number) = if gpu.half { ("enable f16;\n", "f16") } else { ("", "f32") };
        let common = include_str!("../shaders/common.wgsl").replace("HALF", number);
        let quad = include_str!("../shaders/quad.wgsl").replace("WATER_LAYER", &(Tex::Water as u32).to_string()).replace("EMBER_LAYER", &(Tex::Emberflow as u32).to_string());
        let aniso = gpu.adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING);
        let ground = include_str!("../shaders/terrain.wgsl")
            .replace("HALF", number)
            .replace("SUPPORT_OBLIQUE_FILTER", if aniso { "true" } else { "false" });
        let terrain_mod = gpu.shader("terrain", &[enable, &common, &quad, &ground]);
        let shadow_mod = gpu.shader("shadow", &[enable, &common, &quad, include_str!("../shaders/shadow.wgsl")]);
        let water_common = include_str!("../shaders/water_common.wgsl").replace("HALF", number);
        let water = include_str!("../shaders/water.wgsl").replace("HALF", number);
        let water_tir = include_str!("../shaders/water_tir.wgsl").replace("HALF", number);
        let water_blend = include_str!("../shaders/water_blend.wgsl").replace("ICE_LAYER", &(Tex::Ice as u32).to_string()).replace("HALF", number);
        let sky = include_str!("../shaders/sky.wgsl").replace("HALF", number);
        let water_mod = gpu.shader("water", &[enable, &common, &quad, &sky, &water_common, &water, &water_blend, include_str!("../shaders/contacts.wgsl")]);
        // Keep the original module for above-water and ember scenes. The
        // alternative only avoids refraction when immersion rules out transmission.
        let water_below = gpu.shader("submerged blend", &[enable, &common, &quad, &sky, &water_common, &water_tir, &water_blend, include_str!("../shaders/contacts.wgsl")]);
        let sky_mod = gpu.shader("sky", &[enable, &common, &sky]);
        let mirror = include_str!("../shaders/reflection.wgsl").replace("HALF", number);
        let mirror_mod = gpu.shader("reflections", &[enable, &common, &quad, &sky, &mirror]);
        let post_src = include_str!("../shaders/post.wgsl").replace("HALF", number);
        let post_mod = gpu.shader("post", &[enable, &common, &post_src]);

        struct Pipe<'a> {
            label: &'a str,
            module: &'a wgpu::ShaderModule,
            groups: &'a [Option<&'a wgpu::BindGroupLayout>],
            vs: &'a str,
            fs: Option<&'a str>,
            targets: &'a [Option<wgpu::ColorTargetState>],
            depth: Option<(wgpu::CompareFunction, bool, wgpu::DepthBiasState)>,
            cull: Option<wgpu::Face>,
        }
        let make_with_input = |p: Pipe, buffers: &[Option<wgpu::VertexBufferLayout>]| {
            let l = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(p.label), bind_group_layouts: p.groups, immediate_size: 0 });
            dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(p.label),
                layout: Some(&l),
                vertex: wgpu::VertexState { module: p.module, entry_point: Some(p.vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { cull_mode: p.cull, ..Default::default() },
                depth_stencil: p.depth.map(|(cmp, write, bias)| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(cmp),
                    stencil: Default::default(),
                    bias,
                }),
                multisample: Default::default(),
                fragment: p.fs.map(|fs| wgpu::FragmentState { module: p.module, entry_point: Some(fs), compilation_options: Default::default(), targets: p.targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let make = |p: Pipe| make_with_input(p, &[]);
        use wgpu::CompareFunction as C;
        let none = wgpu::DepthBiasState::default();
        let slope = wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 };
        let world = [Some(&frame_layout), Some(&land_layout)];
        let caster = [Some(&lite_layout), Some(&land_layout), Some(&cascade_layout)];
        let premul = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let back = Some(wgpu::Face::Back);
        let opaque = scene_pipelines(&gpu, |targets| make(Pipe { label: "opaque", module: &terrain_mod, groups: &world, vs: "vs_main", fs: Some("fs_opaque"), targets, depth: Some((C::GreaterEqual, true, none)), cull: back }));
        let cutout = scene_pipelines(&gpu, |targets| make(Pipe { label: "cutout", module: &terrain_mod, groups: &world, vs: "vs_cut", fs: Some("fs_cutout"), targets, depth: Some((C::GreaterEqual, true, none)), cull: None }));
        let blend_targets = [color_target(gpu.scene_format(), Some(premul)),
            color_target(Fmt::R8Unorm, Some(premul))];
        let contact_targets = [blend_targets[0].clone(), Some(wgpu::ColorTargetState {
            format: Fmt::R8Unorm, blend: None, write_mask: wgpu::ColorWrites::NONE,
        })];
        let contact = [false, true].map(|track| make_with_input(Pipe {
            label: "ground contacts",
            module: &water_mod,
            groups: &[Some(&frame_layout), Some(&land_layout), Some(&contact_layout)],
            vs: "vs_contact",
            fs: Some("fs_contact"),
            targets: &contact_targets[..1 + track as usize],
            depth: Some((C::LessEqual, false, none)),
            cull: Some(wgpu::Face::Front),
        }, &[Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<actors::Contact>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        })]));
        let blend = [&water_mod, &water_below].map(|module| [false, true].map(|track| make(Pipe {
            label: if track { "blend with water motion tag" } else { "blend" },
            module,
            groups: &[Some(&frame_layout), Some(&land_layout), Some(&water_layout)],
            vs: "vs_blend",
            fs: Some(if track { "fs_blend_track" } else { "fs_blend" }),
            targets: &blend_targets[..1 + track as usize],
            depth: Some((C::GreaterEqual, false, none)),
            cull: None,
        })));
        let sky_pipe = scene_pipelines(&gpu, |targets| make(Pipe { label: "sky", module: &sky_mod, groups: &[Some(&frame_layout)], vs: "vs_sky", fs: Some("fs_sky"), targets, depth: Some((C::GreaterEqual, false, none)), cull: None }));
        let reflect_opaque = make(Pipe { label: "shore opaque", module: &mirror_mod, groups: &world, vs: "vs_reflect", fs: Some("fs_reflect_opaque"), targets: &[color_target(HDR, None)], depth: Some((C::GreaterEqual, true, none)), cull: back });
        let reflect_land = make(Pipe { label: "shore", module: &mirror_mod, groups: &world, vs: "vs_reflect", fs: Some("fs_reflect"), targets: &[color_target(HDR, None)], depth: Some((C::GreaterEqual, true, none)), cull: back });
        let window_land = make(Pipe { label: "Snell window", module: &mirror_mod, groups: &world, vs: "vs_window", fs: Some("fs_window"), targets: &[color_target(HDR, None)], depth: Some((C::GreaterEqual, true, none)), cull: back });
        let reflect_sky = make(Pipe { label: "reflected sky", module: &mirror_mod, groups: &[Some(&frame_layout)], vs: "vs_sky", fs: Some("fs_reflect_sky"), targets: &[color_target(HDR, None)], depth: Some((C::GreaterEqual, false, none)), cull: None });
        let shadow_pipe = make(Pipe { label: "shadow", module: &shadow_mod, groups: &caster, vs: "vs_shadow", fs: None, targets: &[], depth: Some((C::Less, true, slope)), cull: None });
        let shadow_cut = make(Pipe { label: "shadow cutout", module: &shadow_mod, groups: &caster, vs: "vs_shadow_cut", fs: Some("fs_shadow_cut"), targets: &[], depth: Some((C::Less, true, slope)), cull: None });
        let post_groups = [Some(&frame_layout), Some(&post_layout)];
        let post = |label, fs, fmt, blend| make(Pipe { label, module: &post_mod, groups: &post_groups, vs: "vs_full", fs: Some(fs), targets: &[color_target(fmt, blend)], depth: None, cull: None });
        let shafts = post("submerged sunlight", "fs_shafts", HDR, None);
        let taa = post("taa", "fs_taa", HDR, None);
        let down = post("bloom down", "fs_down", HDR, None);
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Constant, dst_factor: wgpu::BlendFactor::OneMinusConstant, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent::REPLACE,
        };
        let up = post("bloom up", "fs_up", HDR, Some(additive));
        let finish = post("finish", "fs_final", output, None);

        // Textures.
        let (layers, noise) = match asset_job {
            Some(job) => job.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
            None => prepare_assets(),
        };
        let (albedo, surface) = upload_layers(&gpu, &layers);
        let srgb_to_linear = |v: u8| {
            let c = v as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let mats = paint::materials();
        let mat_gpu: Vec<[f32; 8]> = mats.iter().zip(&layers).map(|(m, layer)| {
            let c = layer.color.last().map_or(&[0, 0, 0, 255][..], |v| v.as_slice());
            let s = layer.surface.last().map_or(&[128, 128, 0, 0][..], |v| v.as_slice());
            [
                m.scale, m.sway, m.sheer, m.vary,
                srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]),
                s[3] as f32 / 255.0,
            ]
        }).collect();
        drop(layers);
        let materials = gpu.buffer("materials", (mat_gpu.len() * 32) as u64, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
        gpu.queue.write_buffer(&materials, 0, bytemuck::cast_slice(&mat_gpu));
        let tex_smp = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("materials"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // Distant ground is always minified; plain trilinear is enough.
        let far_smp = dev.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // Preserve nearest magnification and every existing water/actor
        // sampler. Only minified opaque terrain uses the oblique footprint.
        let oblique_smp = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("oblique terrain"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let linear = dev.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let noise_view = upload_noise(&gpu, &noise);
        drop(noise);
        let noise_smp = dev.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadow_smp = dev.create_sampler(&wgpu::SamplerDescriptor { compare: Some(C::LessEqual), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });

        let frame_buf = gpu.buffer("frame", size_of::<FrameData>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let frame_lite = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("frame lite"), layout: &lite_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() }] });

        let terrain = Terrain::new(&gpu);
        let frame_cull = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame cull"),
            layout: &terrain.cull_frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() }],
        });
        let hiz_storage = wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: Fmt::R32Float,
            view_dimension: D::D2,
        };
        let hiz_entries = |src_ty| [
            entry(0, S::COMPUTE, uniform()),
            entry(1, S::COMPUTE, src_ty),
            entry(2, S::COMPUTE, hiz_storage),
            entry(3, S::COMPUTE, hiz_storage),
            entry(4, S::COMPUTE, hiz_storage),
            entry(5, S::COMPUTE, hiz_storage),
        ];
        let hiz_depth_layout = layout("hiz depth", &hiz_entries(texture(D::D2, true)));
        let hiz_mip_layout = layout("hiz mip", &hiz_entries(wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: D::D2,
            multisampled: false,
        }));
        let hiz_base = include_str!("../shaders/hiz.wgsl");
        let hiz_depth_src = hiz_base
            .replace("SRC_TYPE", "texture_depth_2d")
            .replace("SRC_LOAD", "let _d = textureLoad(src_tex, vec2<i32>(p), 0); return select(_d, 0.0, _d >= 0.92);");
        let hiz_mip_src = hiz_base
            .replace("SRC_TYPE", "texture_2d<f32>")
            .replace("SRC_LOAD", "return textureLoad(src_tex, vec2<i32>(p), 0).r;");
        let hiz_pipe = |label, bgl: &wgpu::BindGroupLayout, src: &str, entry: &str| {
            let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[Some(bgl)], immediate_size: 0 });
            let module = gpu.shader(label, &[src]);
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let hiz_depth_pipe = hiz_pipe("hiz depth", &hiz_depth_layout, &hiz_depth_src, "main_depth");
        let hiz_mip_pipe = hiz_pipe("hiz mip", &hiz_mip_layout, &hiz_mip_src, "main_mip");
        let actors = ActorPass::new(&gpu, &common, actors::Layouts { frame: &frame_layout, lite: &lite_layout, cascade: &cascade_layout }, &albedo, &surface, &tex_smp);
        let (shadow_map, cascades) = make_shadows(&gpu, &cascade_layout, quality.shadow_size);
        let frame_bind = bind_frame(&gpu, &frame_layout, &frame_buf, &shadow_map, &shadow_smp, &noise_view, &noise_smp);
        let land_bind = bind_land(&gpu, &land_layout, &terrain, &materials, &albedo, &surface, [&tex_smp, &far_smp, &oblique_smp]);
        let hiz_read_layout = terrain.hiz_read_layout.clone();
        let target_layouts = TargetLayouts {
            water: water_layout, contact: contact_layout, post: post_layout,
            hiz_depth: hiz_depth_layout, hiz_mip: hiz_mip_layout, hiz_read: hiz_read_layout,
        };
        let targets = Targets::new(&gpu, width, height, quality, &target_layouts, &linear);
        let timing = gpu.timestamps.then(|| Timing {
            set: dev.create_query_set(&wgpu::QuerySetDescriptor { label: Some("stages"), ty: wgpu::QueryType::Timestamp, count: STAGES * 2 }),
            resolve: gpu.buffer("query resolve", 256, wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: gpu.buffer("query read", 256, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            busy: Arc::new(Mutex::new(None)),
            period: gpu.queue.get_timestamp_period(),
            stages: [false; STAGES as usize],
            shafts: false,
            raw: false,
        });

        Renderer {
            terrain,
            actors,
            quality,
            times: GpuTimes::default(),
            spent: [0.0; 3],
            frame_buf,
            frame_layout,
            frame_bind,
            frame_lite,
            frame_cull,
            shadow_map,
            shadow_smp,
            noise_view,
            noise_smp,
            linear,
            land_layout,
            land_bind,
            land_generation: 0,
            materials,
            albedo,
            surface,
            tex_smp,
            far_smp,
            oblique_smp,
            cascade_layout,
            cascades,
            redraws: Vec::with_capacity(CASCADES),
            #[cfg(test)]
            unpruned_shadows: false,
            target_layouts,
            opaque,
            cutout,
            blend,
            contact,
            reflect_opaque,
            reflect_land,
            window_land,
            reflect_sky,
            mirror: reflection::Mirror::default(),
            sky_pipe,
            shadow_pipe,
            shadow_cut,
            shafts,
            taa,
            down,
            up,
            finish,
            hiz_depth_pipe,
            hiz_mip_pipe,
            targets,
            timing,
            frame: 0,
            measure: true,
            settled: 0,
            last: None,
            last_jittered: None,
            last_grip: None,
            gpu,
            pending: [None, None],
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.mirror.invalidate();
        self.targets = Targets::new(&self.gpu, width, height, self.quality, &self.target_layouts, &self.linear);
        self.settled = 0;
        self.last_jittered = None;
        self.last_grip = None;
    }

    /// Resolution changes replace the color and history buffers. The same
    /// shadow maps still cover the scene at the new resolution.
    pub fn set_scale(&mut self, scale: f32, width: u32, height: u32) {
        self.quality.scale = scale;
        self.resize(width, height);
    }

    pub fn set_quality(&mut self, q: Quality, width: u32, height: u32) {
        if q.shadow_size != self.quality.shadow_size {
            (self.shadow_map, self.cascades) = make_shadows(&self.gpu, &self.cascade_layout, q.shadow_size);
            self.frame_bind = bind_frame(&self.gpu, &self.frame_layout, &self.frame_buf, &self.shadow_map, &self.shadow_smp, &self.noise_view, &self.noise_smp);
        }
        let offscreen_changed = self.quality.scale != q.scale || self.quality.bloom != q.bloom || self.quality.taa != q.taa
            || self.quality.sunbeams != q.sunbeams || (self.quality.reflections == 2) != (q.reflections == 2);
        self.quality = q;
        if offscreen_changed { self.resize(width, height); }
        self.cut();
    }

    /// Release every mesh, for when another world takes over.
    pub fn forget(&mut self) {
        self.terrain.clear();
        self.cut();
    }

    /// Forget temporal history after a cut, such as a teleport.
    pub fn cut(&mut self) {
        self.mirror.invalidate();
        self.settled = 0;
        self.last_jittered = None;
        self.last_grip = None;
        for c in &mut self.cascades {
            c.fresh = false;
        }
    }

    pub fn overlay_only(&self) -> Frame {
        Frame { encoder: self.gpu.device.create_command_encoder(&Default::default()), readback: false }
    }

    /// Record the scene. The caller can append UI before submitting it.
    pub fn render(&mut self, scene: &Scene, stream: &Streamer, events: Vec<SceneEvent>, stage: &Stage, out: &wgpu::TextureView) -> Frame {
        if self.measure { self.read_times(); }
        let began = std::time::Instant::now();
        if self.quality.shadow_size > 0 {
            for c in self.cascades.iter_mut().take(self.quality.cascades) {
                if c.fresh && !c.dirty {
                    c.dirty = self.terrain.affects_shadow(stream, &events, &c.matrix, c.eye);
                }
            }
        }
        if !events.is_empty() || self.terrain.stats.clipped { self.mirror.changed(); }
        self.terrain.apply(&self.gpu, events);
        self.spent[0] = began.elapsed().as_secs_f32() * 1e3;
        // Camera, with the world kept relative to the eye.
        let (w, h) = self.targets.size;
        let cam_block = scene.eye.floor().as_ivec3();
        let cam_frac = (scene.eye - scene.eye.floor()).as_vec3();
        let fwd = scene.forward();
        let look = scene.view(fwd);
        let aspect = w as f32 / h as f32;
        // Keep the interface in front of the near plane right up to the
        // crossing. On a wide or rolled lens the top corner reaches the
        // surface at a shorter view-space depth than the centre ray.
        let near = if scene.submerged == 1 {
            let y = look.y_axis;
            let rise = -y.z + (y.x.abs() * aspect + y.y.abs()) * (0.5 * scene.fov_y).tan();
            (0.75 * scene.immersion / rise.max(1.0)).clamp(0.00001, 0.06)
        } else { 0.06 };
        let proj = perspective(scene.fov_y, aspect, near);
        let steady = proj * look;
        let jit = if self.quality.taa {
            let i = self.frame % 16 + 1;
            Vec3::new((halton(i, 2) - 0.5) * 2.0 / w as f32, (halton(i, 3) - 0.5) * 2.0 / h as f32, 0.0)
        } else {
            Vec3::ZERO
        };
        let view_proj = Mat4::from_translation(jit) * steady;
        let (last_vp, last_eye) = self.last.unwrap_or((steady, scene.eye));
        let inv_view_proj = view_proj.inverse();
        let reproject = last_vp * Mat4::from_translation((scene.eye - last_eye).as_vec3()) * inv_view_proj;
        let stationary = last_eye == scene.eye;
        self.last = Some((steady, scene.eye));
        let hiz_valid = self.settled > 0 && self.last_jittered.is_some();
        let prev_view_proj = self.last_jittered.map_or(view_proj, |(pvp, peye)| {
            pvp * Mat4::from_translation((scene.eye - peye).as_vec3())
        });
        self.last_jittered = Some((view_proj, scene.eye));

        // Shadow maps are anchored to world space. A small change of view
        // does not change the shadow cast on a given block. Refresh when a
        // texel would drift, the camera approaches an edge, or foliage and
        // creatures have moved. Stagger wider maps during terrain streaming.
        let sky = sky::in_dimension(scene.dimension, scene.days, scene.rain.max(scene.snow * 0.7), scene.night_fill);
        let on = self.quality.shadow_size > 0 && sky.shadow > 0.0 && sky.light.length() > 0.01;
        let count = if on { self.quality.cascades.min(CASCADES) } else { 0 };
        let mut redraw = std::mem::take(&mut self.redraws);
        redraw.clear();
        let rays = shadow_clip::rays(look, scene.fov_y, w, h);
        for c in 0..count {
            // The smaller map may have changed independently this frame.
            let inner = (c == 3).then(|| (self.cascades[2].matrix, self.cascades[2].eye));
            let inner_at = |eye: DVec3| inner.map(|(m, origin)| m * Mat4::from_translation((eye - origin).as_vec3()));
            let k = &mut self.cascades[c];
            let reach = CASCADE_REACH[c];
            let delta = (scene.eye - k.eye).as_vec3();
            let moved = delta.length_squared() / (reach * reach) + fwd.distance_squared(k.forward) * 0.39;
            let sun = sky.light_dir.distance_squared(k.light);
            let resolution = self.quality.shadow_size as f32;
            let drift = sun * resolution * resolution;
            let age = (scene.clock - k.updated).abs();
            let dynamic = c < 2 && age >= if c == 0 { 1.0 / 65.0 } else { 1.0 / 34.0 };
            // Cuts, large turns and abrupt time-of-day changes must update
            // all affected maps before they can be sampled again.
            let urgent = !k.fresh || moved > 0.025 || drift > 256.0
                || k.clip.as_ref().is_some_and(|clip| !clip.covers(&rays, delta, inner_at(k.eye)));
            let cadence = [1, 2, 4, 8][c];
            // The two widest maps dominate a streaming frame. Never put
            // their scheduled refreshes on the same frame.
            let due = self.frame % cadence == [0, 1, 2, 4][c] % cadence;
            if !urgent && !(due && (k.dirty || dynamic || drift > 0.72 || moved > 0.0025)) {
                continue;
            }
            let m = cascade_matrix(scene.eye, fwd, sky.light_dir, reach, self.quality.shadow_size);
            k.clip = shadow_clip::Clip::new(c, &rays, sky.light_dir, self.quality.shadow_size, inner_at(scene.eye));
            k.matrix = m;
            k.eye = scene.eye;
            k.fresh = true;
            k.dirty = false;
            k.updated = scene.clock;
            k.light = sky.light_dir;
            k.forward = fwd;
            self.gpu.queue.write_buffer(&k.buffer, 0, bytemuck::bytes_of(&m));
            let clip = k.clip;
            #[cfg(test)]
            let clip = if self.unpruned_shadows { None } else { clip };
            redraw.push((c, Frustum::new(&m), clip));
        }

        let v = |a: Vec3, b: f32| a.extend(b);
        // Sight lines per pixel, matching this frame's jittered projection.
        let back = look.inverse();
        let ray = |x: f32, y: f32| back.transform_vector3(Vec3::new((x - jit.x) / proj.x_axis.x, (y - jit.y) / proj.y_axis.y, -1.0));
        let corner = ray(-1.0, 1.0);
        let r0 = v(corner, scene.immersion);
        let rx = v((ray(1.0, 1.0) - corner) / w as f32, 0.0);
        let ry = v((ray(-1.0, -1.0) - corner) / h as f32, 0.0);
        let size = self.quality.shadow_size.max(1) as f32;
        let mut data = FrameData {
            view_proj,
            inv_view_proj,
            reproject,
            shadow: std::array::from_fn(|i| self.cascades[i].matrix * Mat4::from_translation((scene.eye - self.cascades[i].eye).as_vec3())),
            shadow_texel: Vec4::from_array(std::array::from_fn(|i| CASCADE_REACH[i] * 2.0 / size)),
            cam_block: [cam_block.x, cam_block.y, cam_block.z, self.quality.reflections as i32],
            cam_frac: v(cam_frac, scene.clock),
            sun_dir: v(sky.sun, sky.day),
            light_dir: v(sky.light_dir, if on { sky.shadow } else { 1.0 }),
            light_color: v(sky.light, if count == 0 { scene.water_sky } else { 1.0 }),
            moon_a: v(sky.moon_a, 0.205),
            moon_b: v(sky.moon_b, 0.118),
            zenith: v(sky.zenith, 1.0 / size),
            horizon: v(sky.horizon, (-(scene.eye.y.max(0.0) as f32) * 0.0022).exp()),
            glow: v(sky.glow, 0.0),
            ambient_up: v(sky.up + Vec3::new(1.6, 1.7, 2.2) * scene.flash, 0.0),
            ambient_down: v(sky.down, 0.0),
            fog: Vec4::new((2.0 + scene.rain * 6.0 + scene.snow * 9.0) / scene.horizon.max(512.0) * 0.55, scene.horizon, 0.0022, sky.night),
            viewport: Vec4::new(w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32),
            weather: Vec4::new(scene.wind, scene.clouds, scene.submerged as f32, scene.exposure),
            storm: Vec4::new(scene.rain, scene.snow, scene.flash, count as f32),
            // Without temporal accumulation, changing the noise phase
            // makes an otherwise static frame (including shadows) flicker.
            frame_index: [if self.quality.taa { self.frame } else { 0 }, self.settled, scene.dimension as u32, self.targets.finish_flags],
            jitter: Vec4::new(jit.x * 0.5, -jit.y * 0.5, stationary as u8 as f32, (stationary && last_vp == steady) as u8 as f32),
            wash: Vec4::from_array(scene.wash),
            r0,
            rx,
            ry,
            reflection: Mat4::IDENTITY,
            inv_reflection: Mat4::IDENTITY,
            mirror_eye: Vec4::ZERO,
            hand_reproject: Mat4::ZERO,
            prev_view_proj,
        };

        // Hands live in view space with a fixed lens, so zooming never warps them.
        let mut hand = HandData { proj: perspective(62f32.to_radians(), w as f32 / h as f32, 0.05), to_world: look.inverse() }.framed(stage.hand_aim);
        data.hand_reproject = hand.track(jit, stage, &mut self.last_grip);
        if stage.grip.is_some() { data.frame_index[3] |= 8; }
        let actor_tracking = self.quality.taa && stage.world_end > 0;
        if actor_tracking { data.frame_index[3] |= stage.world_end << 8; }
        self.actors.upload(&self.gpu, stage, &hand);

        // Shadows cover a wider lens, including the guard band for mirror
        // waves. Only the rays in the actual image can see a water surface.
        let reflect = match (self.quality.reflections, scene.submerged) {
            (2, 0) => Reflection::Above,
            (2, 1) if scene.immersion < 64.0
                && corner.y + rx.y.max(0.0) * w as f32 + ry.y.max(0.0) * h as f32 > 0.0 =>
            {
                let y = scene.eye.y as f32 + scene.immersion;
                Reflection::Below((y * 8.0).round() * 0.125)
            }
            _ => Reflection::Off,
        };
        let set = ViewSet { cam_block, cam_frac, main: Frustum::new(&steady), reflect, shadows: &redraw, light: sky.light_dir };
        let began = std::time::Instant::now();
        let mut requested = false;
        let lists = self.terrain.prepare(&self.gpu, stream, &set, |(plane, close)| {
            let view = self.mirror.update(scene, plane, aspect, close);
            requested = view.is_some();
            view
        });
        if requested && lists.reflection.is_none() { self.mirror.invalidate(); }
        self.mirror.uniforms(scene, &mut data, lists.reflection.is_some(), lists.window.is_some());
        let residents = if lists.local_water && data.cam_block[3] == 2 { stage.world_end } else { 0 };
        if residents != 0 { data.frame_index[3] |= 4; }
        let shafts = self.quality.sunbeams && scene.submerged == 1 && scene.immersion < 64.0
            && sky.sun.y > 0.0 && sky.light.length_squared() > 0.001 && data.light_color.w > 0.0;
        if shafts { data.frame_index[3] |= 32; }
        let water_tracking = self.quality.taa && lists.has_water;
        if water_tracking { data.frame_index[3] |= 64; }
        if hiz_valid { data.frame_index[3] |= 128; }
        let tracking = actor_tracking || water_tracking;
        self.gpu.queue.write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&data));
        if self.land_generation != self.terrain.generation {
            self.land_generation = self.terrain.generation;
            self.land_bind = bind_land(&self.gpu, &self.land_layout, &self.terrain, &self.materials, &self.albedo, &self.surface, [&self.tex_smp, &self.far_smp, &self.oblique_smp]);
        }

        self.spent[1] = began.elapsed().as_secs_f32() * 1e3;
        let began = std::time::Instant::now();
        let frame = self.encode(&lists, &redraw, residents, tracking, water_tracking, shafts, scene.submerged == 1, hiz_valid, out);
        self.redraws = redraw;
        self.spent[2] = began.elapsed().as_secs_f32() * 1e3;
        self.frame = self.frame.wrapping_add(1);
        self.settled = self.settled.saturating_add(1);
        frame
    }

    fn build_hiz(&self, enc: &mut wgpu::CommandEncoder, set: Option<&wgpu::QuerySet>, first: Option<u32>, last: Option<u32>) {
        let n = self.targets.hiz_passes.len();
        for (i, (from_depth, bg, dw, dh)) in self.targets.hiz_passes.iter().enumerate() {
            let b = (i == 0).then_some(()).and(first);
            let e = (i + 1 == n).then_some(()).and(last);
            let mut p = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(if *from_depth { "hiz base" } else { "hiz mip" }),
                timestamp_writes: (b.is_some() || e.is_some()).then_some(()).and(set).map(|s| wgpu::ComputePassTimestampWrites {
                    query_set: s, beginning_of_pass_write_index: b, end_of_pass_write_index: e,
                }),
            });
            p.set_pipeline(if *from_depth { &self.hiz_depth_pipe } else { &self.hiz_mip_pipe });
            p.set_bind_group(0, bg, &[]);
            p.dispatch_workgroups(*dw, *dh, 1);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn encode(&mut self, lists: &DrawLists, redraw: &[ShadowDraw], residents: u32, tracking: bool, water_tracking: bool, shafts: bool, below: bool, hiz_valid: bool, out: &wgpu::TextureView) -> Frame {
        let g = &self.gpu;
        let mut enc = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let set = self.timing.as_ref().filter(|t| self.measure && t.busy.lock().unwrap().is_none()).map(|t| &t.set);
        let rstamp = |first: Option<u32>, last: Option<u32>| {
            (first.is_some() || last.is_some()).then_some(()).and(set).map(|s| wgpu::RenderPassTimestampWrites { query_set: s, beginning_of_pass_write_index: first, end_of_pass_write_index: last })
        };
        let cull = self.terrain.needs_cull();
        let expand = self.terrain.needs_expansion();
        if cull {
            enc.clear_buffer(&self.terrain.cull_state, 0, Some(32));
        }
        if cull || expand {
            let mut p = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("expand"),
                timestamp_writes: set.map(|s| wgpu::ComputePassTimestampWrites {
                    query_set: s,
                    beginning_of_pass_write_index: Some(0),
                    end_of_pass_write_index: (!cull).then_some(1),
                }),
            });
            if cull {
                self.terrain.cull_pass1_scan(&mut p, &self.frame_cull, &self.targets.hiz_read_bind);
            }
            if expand {
                self.terrain.expand(&mut p);
            }
        }
        if cull {
            enc.copy_buffer_to_buffer(&self.terrain.cull_state, terrain::SCATTER_DISPATCH_OFFSET, &self.terrain.dispatch_args, 24, 12);
            let mut p = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("scatter pass 1"),
                timestamp_writes: set.map(|s| wgpu::ComputePassTimestampWrites {
                    query_set: s,
                    beginning_of_pass_write_index: None,
                    end_of_pass_write_index: Some(1),
                }),
            });
            self.terrain.scatter_pass1(&mut p, &self.frame_cull, &self.targets.hiz_read_bind);
        }
        let t = &self.targets;
        let draw = |p: &mut wgpu::RenderPass, r: Run, side: u32| {
            let mut at = 0;
            while at < r.count {
                let n = (r.count - at).min(PER_DRAW);
                p.draw_indexed(0..n * 6, ((r.start + at) * 4) as i32, side..side+1);
                at += n;
            }
        };
        let quads = |p: &mut wgpu::RenderPass, r: Run| draw(p, r, 0);
        for (i, &(c, _, _)) in redraw.iter().enumerate() {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.cascades[c].view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: rstamp((i == 0).then_some(2), (i + 1 == redraw.len()).then_some(3)),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_bind_group(0, &self.frame_lite, &[]);
            p.set_bind_group(1, &self.land_bind, &[]);
            p.set_bind_group(2, &self.cascades[c].bind, &[]);
            p.set_index_buffer(self.terrain.index.slice(..), wgpu::IndexFormat::Uint32);
            p.set_pipeline(&self.shadow_pipe);
            quads(&mut p, lists.shadow[c]);
            // Distant canopies cast as solid shapes.
            p.set_pipeline(if c < 2 { &self.shadow_cut } else { &self.shadow_pipe });
            quads(&mut p, lists.shadow_cut[c]);
            if c < 2 {
                self.actors.draw_shadow(&mut p);
            }
        }
        let color = |view, load| {
            Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })
        };
        // The extra view only draws below water, on a capture frame.
        // It shares transient depth with the landscape and animal passes.
        if let Some(land) = lists.window {
            let mut p = self.capture_pass(&mut enc, "land above the surface", &t.window, rstamp(Some(10), None));
            p.set_bind_group(1, &self.land_bind, &[]);
            p.set_index_buffer(self.terrain.index.slice(..), wgpu::IndexFormat::Uint32);
            p.set_pipeline(&self.window_land);
            let dims = t.window.texture().size();
            let (w, h) = ((dims.width / 2) as f32, (dims.height / 2) as f32);
            for (side, list) in land.into_iter().enumerate() {
                if list.count == 0 { continue; }
                p.set_viewport((side & 1) as f32 * w, (side >> 1) as f32 * h, w, h, 0.0, 1.0);
                draw(&mut p, list, side as u32);
            }
        }
        if let Some((opaque_refl, clip_refl)) = lists.reflection {
            let stamp = rstamp(lists.window.is_none().then_some(10), (residents == 0).then_some(11));
            let mut p = self.capture_pass(&mut enc, "reflected landscape", &t.reflected, stamp);
            p.set_bind_group(1, &self.land_bind, &[]);
            p.set_index_buffer(self.terrain.index.slice(..), wgpu::IndexFormat::Uint32);
            if opaque_refl.count > 0 {
                p.set_pipeline(&self.reflect_opaque);
                quads(&mut p, opaque_refl);
            }
            if clip_refl.count > 0 {
                p.set_pipeline(&self.reflect_land);
                quads(&mut p, clip_refl);
            }
            p.set_pipeline(&self.reflect_sky);
            p.draw(0..3, 0..1);
        }
        // Moving silhouettes use the current eye every frame. They share
        // transient depth with the landscape without changing its cache.
        if residents != 0 {
            let stamp = rstamp(lists.reflection.is_none().then_some(10), Some(11));
            let mut p = self.capture_pass(&mut enc, "reflected wildlife", &t.reflected_actors, stamp);
            self.actors.draw_reflection(&mut p, residents);
        }
        let two_pass = hiz_valid && cull;
        let slots = self.terrain.opaque_indirect_slots();
        if two_pass {
            // Pass 1: shade previously-visible opaque + near cutouts once (no double vertex work).
            // Then build a single 4x4-base Hi-Z pyramid used both by Pass 2 and next frame's Pass 1.
            {
                let colors = [
                    color(&t.hdr_view, wgpu::LoadOp::Clear(wgpu::Color::BLACK)),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &t.background, depth_slice: None, resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: if lists.has_water { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
                        },
                    }),
                ];
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("opaque pass 1"),
                    color_attachments: &colors,
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &t.depth,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: rstamp(Some(4), Some(13)),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                p.set_bind_group(0, &self.frame_bind, &[]);
                p.set_bind_group(1, &self.land_bind, &[]);
                p.set_index_buffer(self.terrain.index.slice(..), wgpu::IndexFormat::Uint32);
                p.set_pipeline(&self.opaque[0]);
                for slot in 0..slots {
                    p.draw_indexed_indirect(&self.terrain.cull_state, terrain::INDIRECT_OFFSET + slot as u64 * 20);
                }
                if lists.cutout.count > 0 {
                    p.set_pipeline(&self.cutout[0]);
                    quads(&mut p, lists.cutout);
                }
            }
            self.build_hiz(&mut enc, set, Some(14), Some(15));
            enc.copy_buffer_to_buffer(&self.terrain.cull_state, terrain::DISPATCH_OFFSET, &self.terrain.dispatch_args, 0, 24);
            {
                let mut p = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("cull pass 2"),
                    timestamp_writes: set.map(|s| wgpu::ComputePassTimestampWrites { query_set: s, beginning_of_pass_write_index: Some(16), end_of_pass_write_index: Some(17) }),
                });
                self.terrain.cull_pass2(&mut p, &self.frame_cull, &t.hiz_read_bind);
            }
            {
                let bg_load = if lists.has_water { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
                let colors = [
                    color(&t.hdr_view, wgpu::LoadOp::Load),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &t.background, depth_slice: None, resolve_target: None,
                        ops: wgpu::Operations {
                            load: bg_load,
                            store: if lists.has_water { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
                        },
                    }),
                    color(&t.moving, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)),
                ];
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("opaque pass 2"),
                    color_attachments: &colors[..2 + tracking as usize],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &t.depth,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: rstamp(Some(18), Some(5)),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                p.set_bind_group(0, &self.frame_bind, &[]);
                p.set_bind_group(1, &self.land_bind, &[]);
                p.set_index_buffer(self.terrain.index.slice(..), wgpu::IndexFormat::Uint32);
                p.set_pipeline(&self.opaque[tracking as usize]);
                for slot in 0..slots {
                    p.draw_indexed_indirect(&self.terrain.cull_state, terrain::INDIRECT_OFFSET + (terrain::INDIRECT_SLOTS + slot) as u64 * 20);
                }
                self.actors.draw(&mut p, tracking);
                p.set_pipeline(&self.sky_pipe[tracking as usize]);
                p.draw(0..3, 0..1);
            }
        } else {
            {
                let colors = [
                    color(&t.hdr_view, wgpu::LoadOp::Clear(wgpu::Color::BLACK)),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &t.background, depth_slice: None, resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: if lists.has_water { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
                        },
                    }),
                    color(&t.moving, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)),
                ];

                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("opaque"),
                    color_attachments: &colors[..2 + tracking as usize],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &t.depth,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: rstamp(Some(4), Some(5)),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                p.set_bind_group(0, &self.frame_bind, &[]);
                p.set_bind_group(1, &self.land_bind, &[]);
                p.set_index_buffer(self.terrain.index.slice(..), wgpu::IndexFormat::Uint32);
                p.set_pipeline(&self.opaque[tracking as usize]);
                debug_assert_eq!(lists.opaque.start + lists.opaque.count, lists.far.start);
                for slot in 0..slots {
                    p.draw_indexed_indirect(&self.terrain.cull_state, terrain::INDIRECT_OFFSET + slot as u64 * 20);
                }
                p.set_pipeline(&self.cutout[tracking as usize]);
                quads(&mut p, lists.cutout);
                self.actors.draw(&mut p, tracking);
                p.set_pipeline(&self.sky_pipe[tracking as usize]);
                p.draw(0..3, 0..1);
            }
            self.build_hiz(&mut enc, set, Some(14), Some(15));
        }
        let blend = lists.blend.count > 0 || self.actors.contact_count > 0;
        if blend {
            let colors = [color(&t.hdr_view, wgpu::LoadOp::Load),
                color(&t.moving, wgpu::LoadOp::Load)];
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blend"),
                color_attachments: &colors[..1 + water_tracking as usize],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: None, stencil_ops: None }),
                timestamp_writes: rstamp(Some(6), Some(7)),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_bind_group(0, &self.frame_bind, &[]);
            p.set_bind_group(1, &self.land_bind, &[]);
            if self.actors.contact_count > 0 {
                // A dry scene discards its background texture. Don't bind
                // it here and force a full-size initialization just for feet.
                p.set_bind_group(2, &t.contact_bind, &[]);
                p.set_pipeline(&self.contact[water_tracking as usize]);
                self.actors.draw_contacts(&mut p);
            }
            if lists.blend.count > 0 {
                p.set_bind_group(2, &t.water_bind, &[]);
                p.set_index_buffer(self.terrain.index.slice(..), wgpu::IndexFormat::Uint32);
                p.set_pipeline(&self.blend[below as usize][water_tracking as usize]);
                quads(&mut p, lists.blend);
            }
        }
        let full = |enc: &mut wgpu::CommandEncoder, label, target, load, pipe: &wgpu::RenderPipeline, bind: &wgpu::BindGroup, stamp| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[color(target, load)],
                depth_stencil_attachment: None,
                timestamp_writes: stamp,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, &self.frame_bind, &[]);
            p.set_bind_group(1, bind, &[]);
            p.set_blend_constant(wgpu::Color { r: 0.62, g: 0.62, b: 0.62, a: 1.0 });
            p.draw(0..3, 0..1);
        };
        let cur = (self.frame & 1) as usize;
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        // Without smoothing the scene goes straight to the finishing pass.
        let raw = !self.quality.taa;
        if shafts {
            // Only depth and frame uniforms are read. Reuse the scene's
            // existing post bindings without referencing the output.
            full(&mut enc, "submerged sunlight", &t.shafts, clear, &self.shafts, &t.taa_bind[0][cur], rstamp(Some(8), None));
        }
        if !raw {
            full(&mut enc, "taa", &t.history[cur], clear, &self.taa, &t.taa_bind[tracking as usize][cur], rstamp(Some(if shafts { 20 } else { 8 }), Some(21)));
        }
        let from = if raw { 2 } else { cur };
        if self.quality.bloom {
            let n = t.bloom.len();
            for i in 0..n {
                let b = (i == 0).then_some(22);
                let e = (n == 1).then_some(23);
                full(&mut enc, "bloom down", &t.bloom[i], clear, &self.down, &t.down_bind[from][i], rstamp(b, e));
            }
            for i in (0..n - 1).rev() {
                let e = (i == 0).then_some(23);
                full(&mut enc, "bloom up", &t.bloom[i], wgpu::LoadOp::Load, &self.up, &t.up_bind[i], rstamp(None, e));
            }
        }
        full(&mut enc, "finish", out, clear, &self.finish, &t.final_bind[from], rstamp(Some(if raw && !shafts { 8 } else { 24 }), Some(9)));

        // Read stage times back without ever waiting on them.
        let mut map = false;
        if let Some(tm) = &mut self.timing && self.measure {
            let mut b = tm.busy.lock().unwrap();
            if b.is_none() {
                enc.resolve_query_set(&tm.set, 0..STAGES * 2, &tm.resolve, 0);
                enc.copy_buffer_to_buffer(&tm.resolve, 0, &tm.read, 0, (STAGES * 16) as u64);
                tm.stages = [
                    cull || expand,
                    !redraw.is_empty(),
                    true,
                    blend,
                    true,
                    lists.reflection.is_some() || residents != 0,
                    two_pass,
                    true,
                    two_pass,
                    two_pass,
                    !raw,
                    self.quality.bloom,
                    true,
                ];
                tm.shafts = shafts;
                tm.raw = raw;
                *b = Some(false);
                map = true;
            }
        }
        Frame { encoder: enc, readback: map }
    }

    pub fn submit(&mut self, frame: Frame) {
        let submission = self.gpu.queue.submit([frame.encoder.finish()]);
        if frame.readback {
            let tm = self.timing.as_ref().unwrap();
            let flag = tm.busy.clone();
            tm.read.slice(..(STAGES * 16) as u64).map_async(wgpu::MapMode::Read, move |r| {
                *flag.lock().unwrap() = if r.is_ok() { Some(true) } else { None };
            });
        }
        // A window's swap chain bounds the queue. Offscreen tests have no
        // such backpressure and can otherwise keep hundreds of frames of
        // transient buffers alive, especially when the GPU is busy.
        if self.gpu.offscreen {
            let oldest = self.pending[0].take();
            self.pending[0] = self.pending[1].take();
            self.pending[1] = submission;
            if oldest.is_some() {
                self.gpu.device.poll(wgpu::PollType::Wait { submission_index: oldest, timeout: None }).expect("finish offscreen submission");
            }
        }
    }

    fn read_times(&mut self) {
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        let Some(tm) = &self.timing else { return };
        let mut b = tm.busy.lock().unwrap();
        if *b != Some(true) {
            return;
        }
        if let Ok(range) = tm.read.slice(..(STAGES * 16) as u64).get_mapped_range() {
            let stamp = |i: usize| u64::from_le_bytes(range[8 * i..8 * i + 8].try_into().unwrap());
            let pair = |a: usize, b: usize, ok_flag: bool| if ok_flag {
                stamp(b).saturating_sub(stamp(a)) as f32 * tm.period * 1e-6
            } else { 0.0 };
            let ms = |a: usize| pair(a, a + 1, tm.stages[a / 2]);
            // Skipped passes and invalid samples must not inflate GPU time.
            let ok = |x: f32| if x < 200.0 { x } else { 0.0 };
            let pass1 = ok(pair(4, 13, tm.stages[6]));
            let hiz = ok(pair(14, 15, tm.stages[7]));
            let cull2 = ok(pair(16, 17, tm.stages[8]));
            let pass2 = ok(pair(18, 5, tm.stages[9]));
            let taa = ok(pair(if tm.shafts { 20 } else { 8 }, 21, tm.stages[10]));
            let bloom = ok(pair(22, 23, tm.stages[11]));
            let finish = ok(pair(if tm.raw && !tm.shafts { 8 } else { 24 }, 9, tm.stages[12]));
            let n = GpuTimes {
                expand: ok(ms(0)), shadow: ok(ms(2)), opaque: ok(ms(4)), blend: ok(ms(6)),
                post: ok(ms(8)), mirror: ok(ms(10)), total: 0.0,
                pass1, hiz, cull2, pass2, taa, bloom, finish,
            };
            let total = n.expand + n.shadow + n.opaque + n.blend + n.mirror + n.post;
            let e = |a: f32, b: f32| a + (b - a) * 0.1;
            let o = self.times;
            self.times = GpuTimes {
                expand: e(o.expand, n.expand),
                shadow: e(o.shadow, n.shadow),
                opaque: e(o.opaque, n.opaque),
                blend: e(o.blend, n.blend),
                mirror: e(o.mirror, n.mirror),
                post: e(o.post, n.post),
                total: e(o.total, total),
                pass1: e(o.pass1, n.pass1),
                hiz: e(o.hiz, n.hiz),
                cull2: e(o.cull2, n.cull2),
                pass2: e(o.pass2, n.pass2),
                taa: e(o.taa, n.taa),
                bloom: e(o.bloom, n.bloom),
                finish: e(o.finish, n.finish),
            };
        }
        tm.read.unmap();
        *b = None;
    }
}

/// View rotation for a camera at the origin, right-handed, -Z forward.
pub fn look_along(fwd: Vec3, up: Vec3) -> Mat4 {
    let f = fwd.normalize();
    let r = f.cross(up).normalize_or(Vec3::X);
    let u = r.cross(f);
    Mat4::from_cols(Vec4::new(r.x, u.x, -f.x, 0.0), Vec4::new(r.y, u.y, -f.y, 0.0), Vec4::new(r.z, u.z, -f.z, 0.0), Vec4::W)
}

/// Perspective with reversed depth and no far plane: 1 at `near`, 0 at infinity.
pub fn perspective(fov_y: f32, aspect: f32, near: f32) -> Mat4 {
    let f = 1.0 / (fov_y * 0.5).tan();
    Mat4::from_cols(Vec4::new(f / aspect, 0.0, 0.0, 0.0), Vec4::new(0.0, f, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.0, -1.0), Vec4::new(0.0, 0.0, near, 0.0))
}

/// World-locked light matrix, snapped to whole texels so edges stay still.
fn cascade_matrix(eye: DVec3, fwd: Vec3, light: Vec3, reach: f32, size: u32) -> Mat4 {
    let right = Vec3::Y.cross(light).normalize_or(Vec3::X);
    let up = light.cross(right);
    let flat = Vec3::new(fwd.x, fwd.y * 0.5, fwd.z).normalize_or_zero();
    let centre = eye + (flat * reach * 0.62).as_dvec3();
    let texel = (reach * 2.0 / size as f32) as f64;
    let snap = |axis: Vec3| {
        let d = centre.dot(axis.as_dvec3());
        ((d / texel).round() * texel - eye.dot(axis.as_dvec3())) as f32
    };
    let (cx, cy) = (snap(right), snap(up));
    let cz = (centre - eye).dot(light.as_dvec3()) as f32;
    let depth = reach * 1.6 + 90.0;
    Mat4::from_cols(
        Vec4::new(right.x / reach, up.x / reach, -light.x / (2.0 * depth), 0.0),
        Vec4::new(right.y / reach, up.y / reach, -light.y / (2.0 * depth), 0.0),
        Vec4::new(right.z / reach, up.z / reach, -light.z / (2.0 * depth), 0.0),
        Vec4::new(-cx / reach, -cy / reach, 0.5 + cz / (2.0 * depth), 1.0),
    )
}

fn make_shadows(gpu: &Gpu, layout: &wgpu::BindGroupLayout, size: u32) -> (wgpu::Texture, Vec<Cascade>) {
    let s = size.max(16);
    let map = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadow map"),
        size: wgpu::Extent3d { width: s, height: s, depth_or_array_layers: CASCADES as u32 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
            texture_binding_view_dimension: None,
    });
    let list = (0..CASCADES as u32)
        .map(|i| {
            let buffer = gpu.buffer("cascade", 64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("cascade"), layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }] });
            let view = map.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() });
            Cascade { clip: None, matrix: Mat4::IDENTITY, eye: DVec3::ZERO, buffer, bind, view, fresh: false, updated: 0.0, forward: Vec3::ZERO, light: Vec3::ZERO, dirty: true }
        })
        .collect();
    (map, list)
}

fn bind_frame(gpu: &Gpu, layout: &wgpu::BindGroupLayout, buf: &wgpu::Buffer, map: &wgpu::Texture, cmp: &wgpu::Sampler, noise: &wgpu::TextureView, smp: &wgpu::Sampler) -> wgpu::BindGroup {
    let all = map.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frame"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&all) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(cmp) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(noise) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(smp) },
        ],
    })
}

fn bind_land(gpu: &Gpu, layout: &wgpu::BindGroupLayout, t: &Terrain, mats: &wgpu::Buffer, albedo: &wgpu::TextureView, surface: &wgpu::TextureView, [smp, plain, oblique]: [&wgpu::Sampler; 3]) -> wgpu::BindGroup {
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("land"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: t.quads.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: t.sections.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: t.visible.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: mats.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(albedo) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(surface) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(smp) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(plain) },
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(oblique) },
        ],
    })
}

const NOISE_SIZE: u32 = 512;

fn prepare_assets() -> (Vec<paint::Layer>, Vec<u8>) {
    rayon::join(paint::paint_all, || paint::noise_rgba(NOISE_SIZE as usize))
}

#[cfg(test)]
fn upload_materials(gpu: &Gpu) -> (wgpu::TextureView, wgpu::TextureView) {
    upload_layers(gpu, &paint::paint_all())
}

/// Upload the original colour and surface arrays, mip for mip.
fn upload_layers(gpu: &Gpu, layers: &[paint::Layer]) -> (wgpu::TextureView, wgpu::TextureView) {
    let make = |label, format| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: brush::SIZE as u32, height: brush::SIZE as u32, depth_or_array_layers: layers.len() as u32 },
            mip_level_count: paint::mip_count(),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let (a, s) = (make("albedo", Fmt::Rgba8UnormSrgb), make("surface", Fmt::Rgba8Unorm));
    // One upload per mip level instead of thousands of tiny writes. The
    // scratch buffer shrinks in use as we walk down the chain.
    let mut data = Vec::with_capacity(layers.len() * brush::SIZE * brush::SIZE * 4);
    for m in 0..paint::mip_count() {
        let size = (brush::SIZE >> m) as u32;
        for (tex, color) in [(&a, true), (&s, false)] {
            data.clear();
            for layer in layers {
                let chain = if color { &layer.color } else { &layer.surface };
                data.extend_from_slice(&chain[m as usize]);
            }
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: tex, mip_level: m, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size * 4), rows_per_image: Some(size) },
                wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers.len() as u32 },
            );
        }
    }
    let arr = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (arr(&a), arr(&s))
}

/// Tiling fractal noise shared by clouds, water, stars and ground tint.
fn upload_noise(gpu: &Gpu, px: &[u8]) -> wgpu::TextureView {
    let t = gpu.target("noise", NOISE_SIZE, NOISE_SIZE, Fmt::Rgba8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    gpu.queue.write_texture(t.as_image_copy(), px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(NOISE_SIZE * 4), rows_per_image: None }, t.size());
    view(&t)
}

impl Targets {
    fn new(gpu: &Gpu, width: u32, height: u32, quality: Quality, layouts: &TargetLayouts, smp: &wgpu::Sampler) -> Targets {
        let TargetLayouts { water, contact, post, hiz_depth, hiz_mip, hiz_read } = layouts;
        use wgpu::TextureUsages as U;
        let max_dim = gpu.device.limits().max_texture_dimension_2d as f32;
        let scale = quality.scale.min(max_dim / width.max(height).max(1) as f32);
        let w = ((width as f32 * scale) as u32).max(16);
        let h = ((height as f32 * scale) as u32).max(16);
        let scene = |label| view(&gpu.target(label, w, h, gpu.scene_format(), U::RENDER_ATTACHMENT | U::TEXTURE_BINDING));
        let hdr_view = scene("hdr");
        let background = scene("refraction");
        let depth = view(&gpu.target("depth", w, h, DEPTH, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING));
        let hiz_w = w.div_ceil(4).next_power_of_two().min(max_dim as u32);
        let hiz_h = h.div_ceil(4).next_power_of_two().min(max_dim as u32);
        let hiz_mips = hiz_w.max(hiz_h).trailing_zeros() + 1;
        let hiz_tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hiz"),
            size: wgpu::Extent3d { width: hiz_w, height: hiz_h, depth_or_array_layers: 1 },
            mip_level_count: hiz_mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Fmt::R32Float,
            usage: U::TEXTURE_BINDING | U::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let hiz_full = hiz_tex.create_view(&Default::default());
        let hiz_read_bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hiz read"),
            layout: hiz_read,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hiz_full) }],
        });
        let mip_views: Vec<wgpu::TextureView> = (0..hiz_mips).map(|m| hiz_tex.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: m, mip_level_count: Some(1), ..Default::default()
        })).collect();
        let dummies: [wgpu::TextureView; 3] = std::array::from_fn(|_| {
            view(&gpu.target("hiz dummy", 1, 1, Fmt::R32Float, U::STORAGE_BINDING))
        });
        let mut hiz_passes = Vec::new();
        let mut base = 0u32;
        while base < hiz_mips {
            let from_depth = base == 0;
            let (sw, sh) = if from_depth { (w, h) } else { ((hiz_w >> (base - 1)).max(1), (hiz_h >> (base - 1)).max(1)) };
            let count = (hiz_mips - base).min(4);
            let params = [sw, sh, count, 0u32];
            let pbuf = gpu.buffer("hiz params", 16, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
            gpu.queue.write_buffer(&pbuf, 0, bytemuck::bytes_of(&params));
            let dst = |k: u32| if k < count { &mip_views[(base + k) as usize] } else { &dummies[(k - 1) as usize] };
            let src = if from_depth { &depth } else { &mip_views[(base - 1) as usize] };
            let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hiz stage"),
                layout: if from_depth { hiz_depth } else { hiz_mip },
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: pbuf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(dst(0)) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(dst(1)) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(dst(2)) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(dst(3)) },
                ],
            });
            let dw = (hiz_w >> base).max(1).div_ceil(8);
            let dh = (hiz_h >> base).max(1).div_ceil(8);
            hiz_passes.push((from_depth, bg, dw, dh));
            base += 4;
        }
        // Preserve the bind layout with tiny placeholders for disabled
        // effects. An ultrawide or portrait target must never reach 0 x n.
        let (tw, th) = if quality.taa { (w, h) } else { (1, 1) };
        let moving = view(&gpu.target("moving subjects", tw, th, Fmt::R8Unorm, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING));
        let history = [0, 1].map(|_| view(&gpu.target("history", tw, th, HDR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING)));
        let bloom: Vec<_> = if quality.bloom {
            (1..=BLOOM_LEVELS as u32).take_while(|i| (w.min(h) >> i) >= 8)
                .map(|i| view(&gpu.target("bloom", w >> i, h >> i, HDR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING))).collect()
        } else {
            vec![view(&gpu.target("bloom off", 1, 1, HDR, U::TEXTURE_BINDING))]
        };
        let post_bind = |src: &wgpu::TextureView, aux: &wgpu::TextureView, mask: &wgpu::TextureView| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: post,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(smp) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(aux) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&depth) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(mask) },
                ],
            })
        };
        let (rw, rh) = if quality.reflections == 2 { (w.div_ceil(3), h.div_ceil(3)) } else { (1, 1) };
        let reflected = view(&gpu.target("reflected scene", rw, rh, HDR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING));
        let window = view(&gpu.target("land above water", rw, rh, HDR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING));
        let reflected_actors = view(&gpu.target("reflected wildlife", rw, rh, HDR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING));
        // Each reflection pass clears then discards depth. The depth
        // attachment has no lifetime outside its pass on tile-based GPUs.
        let reflected_depth = view(&gpu.target("reflection depth", rw, rh, DEPTH, U::RENDER_ATTACHMENT | U::TRANSIENT_ATTACHMENT));
        let contact_bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground depth"),
            layout: contact,
            entries: &[wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&depth) }],
        });
        let water_bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water"),
            layout: water,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&background) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(smp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&reflected) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&reflected_actors) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&window) },
            ],
        });
        // Never bind the optional mask on a frame that did not draw it.
        let taa_bind = [&hdr_view, &moving].map(|mask| {
            [post_bind(&hdr_view, &history[1], mask), post_bind(&hdr_view, &history[0], mask)]
        });
        let bind = |src: &wgpu::TextureView, aux: &wgpu::TextureView| post_bind(src, aux, &hdr_view);
        let sources = [&history[0], &history[1], &hdr_view];
        let down_bind = sources.map(|s| (0..bloom.len()).map(|i| bind(if i == 0 { s } else { &bloom[i - 1] }, &hdr_view)).collect());
        let up_bind = (0..bloom.len().saturating_sub(1)).map(|i| bind(&bloom[i + 1], &hdr_view)).collect();
        // The finish pass can use the motion mask's slot for the light
        // integral. The mask itself is only read in the temporal resolve.
        let (sw, sh) = if quality.sunbeams { (w.div_ceil(4), h.div_ceil(4)) } else { (1, 1) };
        let shafts = view(&gpu.target("water shafts", sw, sh, HDR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING));
        let final_bind = sources.map(|s| post_bind(s, &bloom[0], &shafts));
        // Post-processing flags in Frame.frame_index.w. Use the actual
        // target size, including device limits and fractional rounding.
        let sharpen = quality.taa || (w, h) != (width, height);
        let finish_flags = quality.bloom as u32 | ((sharpen as u32) << 1);
        Targets { size: (w, h), finish_flags, background, depth, hdr_view, moving, history, bloom, hiz_read_bind, hiz_passes, water_bind, contact_bind, reflected, window, reflected_actors, reflected_depth, shafts, taa_bind, down_bind, up_bind, final_bind }
    }
}

/// Read an RGBA8 target back to memory.
pub fn read_pixels(gpu: &Gpu, t: &wgpu::Texture) -> Vec<u8> {
    let (w, h) = (t.width(), t.height());
    let row = (w * 4).next_multiple_of(256);
    let buf = gpu.buffer("read back", (row * h) as u64, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
        t.size(),
    );
    gpu.queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    let data = buf.slice(..).get_mapped_range().expect("mapped");
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let a = (y * row) as usize;
        out.extend_from_slice(&data[a..a + (w * 4) as usize]);
    }
    out
}
