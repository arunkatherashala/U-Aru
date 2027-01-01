//! Render pipelines and bind group layouts.

use crate::post_dof::{uniform, LINEAR};
use std::mem::size_of;

pub const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const MASK: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
pub const SAMPLES: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Colour and how much it covers, 0 to 65535.
    pub paint: [u16; 4],
}

impl Vertex {
    pub fn all(d: &studio_core::MeshData) -> Vec<Vertex> {
        let paint = |i: usize| d.paint.get(i).map_or([0; 4], |c| c.map(|v| (v * 65535.0).round() as u16));
        (0..d.positions.len())
            .map(|i| Vertex { position: d.positions[i], normal: d.normals[i], uv: d.uvs[i], paint: paint(i) })
            .collect()
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub rows: [[f32; 4]; 3],
    pub color_roughness: [f32; 4],
    pub emissive_metallic: [f32; 4],
    pub spec_coat_sss_ao: [f32; 4],
    pub normal_height_var_noise: [f32; 4],
    pub seed: [f32; 4],
    pub pattern: [f32; 4],
    pub cloth: [f32; 4],
}

const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 13 => Unorm16x4];
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 10] = wgpu::vertex_attr_array![
    3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
    7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4,
    11 => Float32x4, 12 => Float32x4];

/// One module, so that all passes share the same functions.
const SHADER: &str = concat!(
    include_str!("shader.wgsl"),
    include_str!("patterns.wgsl"),
    include_str!("lights.wgsl"),
    include_str!("film.wgsl"),
    include_str!("occlusion.wgsl"),
    include_str!("atmosphere.wgsl")
);

pub struct Pipelines {
    pub shader: wgpu::ShaderModule,
    pub globals: wgpu::BindGroupLayout,
    pub shadow_input: wgpu::BindGroupLayout,
    pub mask_input: wgpu::BindGroupLayout,
    pub shadow: wgpu::RenderPipeline,
    pub backdrop: wgpu::RenderPipeline,
    pub mesh: wgpu::RenderPipeline,
    pub grid: wgpu::RenderPipeline,
    pub mask: wgpu::RenderPipeline,
    pub outline: wgpu::RenderPipeline,
    /// The same, into linear buffers (see `post_dof`).
    pub backdrop_film: wgpu::RenderPipeline,
    pub mesh_film: wgpu::RenderPipeline,
    /// The same with distance haze: only for films that have fog, so that all others keep their bits.
    pub mesh_film_haze: wgpu::RenderPipeline,
    pub grid_film: wgpu::RenderPipeline,
    /// See-through surfaces: mixed with what is behind them.
    pub glass: wgpu::RenderPipeline,
    pub glass_film: wgpu::RenderPipeline,
    pub glass_film_haze: wgpu::RenderPipeline,
    /// Distances only, before the corner shadows.
    pub distances: wgpu::RenderPipeline,
}

/// Turns `FINE` of `occlusion.wgsl` on.
pub const FINE: &[(&str, f64)] = &[("FINE", 1.0)];

/// What differs between the pipelines.
struct Spec<'a> {
    label: &'a str,
    vertex: &'a str,
    fragment: Option<&'a str>,
    second_group: Option<&'a wgpu::BindGroupLayout>,
    has_mesh: bool,
    color: Option<(wgpu::TextureFormat, Option<wgpu::BlendState>)>,
    depth: Option<(bool, wgpu::CompareFunction)>,
    bias: wgpu::DepthBiasState,
    samples: u32,
    constants: &'a [(&'a str, f64)],
}

/// Surfaces with fine light. Their shaders take long to get ready, so they are
/// made for the first film that needs them.
pub struct Fine {
    pub solid: wgpu::RenderPipeline,
    pub glass: wgpu::RenderPipeline,
}

impl Fine {
    pub fn new(device: &wgpu::Device, p: &Pipelines, haze: bool) -> Fine {
        let make = |blend, write| {
            build(
                device,
                &p.shader,
                &p.globals,
                Spec {
                    label: "fine mesh",
                    vertex: "vs_mesh",
                    fragment: Some(if haze { "fs_mesh_film_haze" } else { "fs_mesh_film" }),
                    second_group: Some(&p.shadow_input),
                    has_mesh: true,
                    color: Some((LINEAR, blend)),
                    depth: Some((write, wgpu::CompareFunction::Greater)),
                    samples: SAMPLES,
                    constants: FINE,
                    ..PLAIN
                },
            )
        };
        Fine { solid: make(None, true), glass: make(Some(wgpu::BlendState::ALPHA_BLENDING), false) }
    }
}

const PLAIN: Spec<'static> = Spec {
    label: "",
    vertex: "vs_screen",
    fragment: None,
    second_group: None,
    has_mesh: false,
    color: None,
    depth: None,
    bias: wgpu::DepthBiasState { constant: 0, slope_scale: 0.0, clamp: 0.0 },
    samples: 1,
    constants: &[],
};

fn build(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    globals: &wgpu::BindGroupLayout,
    s: Spec,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(s.label),
        bind_group_layouts: &[Some(globals), s.second_group],
        ..Default::default()
    });
    let buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INSTANCE_ATTRIBUTES,
        }),
    ];
    let targets =
        [s.color.map(|(format, blend)| wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(s.label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(s.vertex),
            compilation_options: Default::default(),
            buffers: if s.has_mesh { &buffers } else { &[] },
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: s.depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: s.bias,
        }),
        multisample: wgpu::MultisampleState { count: s.samples, ..Default::default() },
        fragment: s.fragment.map(|entry| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions { constants: s.constants, ..Default::default() },
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Pipelines {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("studio"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let texture = |sample_type| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let globals = layout(
            "globals",
            &[entry(
                0,
                wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )],
        );
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let shadow_input = layout(
            "shadow input",
            &[
                entry(0, fragment, texture(wgpu::TextureSampleType::Depth)),
                entry(1, fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
                entry(
                    2,
                    fragment,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(3, fragment, uniform()),
                entry(9, fragment, texture(wgpu::TextureSampleType::Float { filterable: false })),
            ],
        );
        let mask_input =
            layout("mask input", &[entry(0, fragment, texture(wgpu::TextureSampleType::Float { filterable: false }))]);

        let build = |s: Spec| build(device, &shader, &globals, s);
        let alpha = Some(wgpu::BlendState::ALPHA_BLENDING);
        let base = PLAIN;
        let shadow = build(Spec {
            label: "shadow",
            vertex: "vs_shadow",
            has_mesh: true,
            depth: Some((true, wgpu::CompareFunction::LessEqual)),
            bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 },
            ..base
        });
        let backdrop = build(Spec {
            label: "backdrop",
            fragment: Some("fs_backdrop"),
            color: Some((COLOR, None)),
            depth: Some((false, wgpu::CompareFunction::Always)),
            samples: SAMPLES,
            ..base
        });
        let mesh = build(Spec {
            label: "mesh",
            vertex: "vs_mesh",
            fragment: Some("fs_mesh"),
            second_group: Some(&shadow_input),
            has_mesh: true,
            color: Some((COLOR, None)),
            // Reversed depth: nearer is greater.
            depth: Some((true, wgpu::CompareFunction::Greater)),
            samples: SAMPLES,
            ..base
        });
        let glass = build(Spec {
            label: "glass",
            vertex: "vs_mesh",
            fragment: Some("fs_mesh"),
            second_group: Some(&shadow_input),
            has_mesh: true,
            color: Some((COLOR, alpha)),
            depth: Some((false, wgpu::CompareFunction::Greater)),
            samples: SAMPLES,
            ..base
        });
        let grid = build(Spec {
            label: "grid",
            vertex: "vs_grid",
            fragment: Some("fs_grid"),
            color: Some((COLOR, alpha)),
            depth: Some((false, wgpu::CompareFunction::GreaterEqual)),
            samples: SAMPLES,
            ..base
        });
        let mask = build(Spec {
            label: "mask",
            vertex: "vs_mask",
            fragment: Some("fs_mask"),
            has_mesh: true,
            color: Some((MASK, None)),
            ..base
        });
        let outline = build(Spec {
            label: "outline",
            fragment: Some("fs_outline"),
            second_group: Some(&mask_input),
            color: Some((COLOR, alpha)),
            ..base
        });
        let distances = build(Spec {
            label: "distances",
            vertex: "vs_mask",
            has_mesh: true,
            depth: Some((true, wgpu::CompareFunction::Greater)),
            ..base
        });
        let film = |label, vertex, fragment, has_mesh, blend, depth| {
            build(Spec {
                label,
                vertex,
                fragment: Some(fragment),
                second_group: Some(&shadow_input),
                has_mesh,
                color: Some((LINEAR, blend)),
                depth: Some(depth),
                samples: SAMPLES,
                ..base
            })
        };
        use wgpu::CompareFunction::{Always, Greater, GreaterEqual};
        let backdrop_film = film("backdrop film", "vs_screen", "fs_backdrop_film", false, None, (false, Always));
        let mesh_film = film("mesh film", "vs_mesh", "fs_mesh_film", true, None, (true, Greater));
        let mesh_film_haze = film("mesh film haze", "vs_mesh", "fs_mesh_film_haze", true, None, (true, Greater));
        let glass_film = film("glass film", "vs_mesh", "fs_mesh_film", true, alpha, (false, Greater));
        let glass_film_haze = film("glass film haze", "vs_mesh", "fs_mesh_film_haze", true, alpha, (false, Greater));
        let grid_film = film("grid film", "vs_grid", "fs_grid_film", false, alpha, (false, GreaterEqual));
        Pipelines {
            shader,
            globals,
            shadow_input,
            mask_input,
            shadow,
            backdrop,
            mesh,
            grid,
            mask,
            outline,
            backdrop_film,
            mesh_film,
            mesh_film_haze,
            grid_film,
            glass,
            glass_film,
            glass_film_haze,
            distances,
        }
    }
}
