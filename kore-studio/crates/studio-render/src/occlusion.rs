//! Corner shadows (`occlusion.wgsl`): the distances of the solid surfaces, then
//! how open each place is, then the same without grain.

use crate::pipelines::{Pipelines, DEPTH, FINE};
use crate::post_dof::{begin, uniform, LINEAR};

struct Maps {
    size: (u32, u32),
    depth: wgpu::TextureView,
    raw: wgpu::TextureView,
    smooth: wgpu::TextureView,
}

struct Passes {
    input: wgpu::BindGroupLayout,
    open: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
}

pub struct Occlusion {
    passes: Option<Passes>,
    maps: Option<Maps>,
    /// For films without fine light: nothing reads it.
    none: wgpu::TextureView,
}

fn view(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

impl Passes {
    fn new(device: &wgpu::Device, p: &Pipelines) -> Passes {
        let (shader, globals) = (&p.shader, &p.globals);
        let stages = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: stages, ty, count: None };
        let texture = |sample_type| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let input = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("corner shadows"),
            entries: &[
                entry(3, uniform()),
                entry(9, texture(wgpu::TextureSampleType::Float { filterable: false })),
                entry(10, texture(wgpu::TextureSampleType::Depth)),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("corner shadows"),
            bind_group_layouts: &[Some(globals), Some(&input)],
            ..Default::default()
        });
        let build = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_screen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions { constants: FINE, ..Default::default() },
                    targets: &[Some(LINEAR.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Passes { open: build("fs_open"), smooth: build("fs_open_smooth"), input }
    }
}

impl Occlusion {
    pub fn new(device: &wgpu::Device) -> Occlusion {
        Occlusion { passes: None, maps: None, none: view(device, "no corner shadows", (1, 1), LINEAR) }
    }

    /// Before the first film that needs it.
    pub fn prepare(&mut self, device: &wgpu::Device, p: &Pipelines) {
        self.passes.get_or_insert_with(|| Passes::new(device, p));
    }

    /// The map for the main pass.
    pub fn map(&self) -> &wgpu::TextureView {
        self.maps.as_ref().map_or(&self.none, |m| &m.smooth)
    }

    /// Makes room for pictures of this size. True if [`Occlusion::map`] is another one now.
    pub fn fit(&mut self, device: &wgpu::Device, size: (u32, u32)) -> bool {
        if self.maps.as_ref().is_some_and(|m| m.size == size) {
            return false;
        }
        self.maps = Some(Maps {
            size,
            depth: view(device, "distances", size, DEPTH),
            raw: view(device, "open", size, LINEAR),
            smooth: view(device, "open smooth", size, LINEAR),
        });
        true
    }

    /// Where the distances are drawn.
    pub fn depth(&self) -> Option<&wgpu::TextureView> {
        self.maps.as_ref().map(|m| &m.depth)
    }

    pub fn run(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        globals: &wgpu::BindGroup,
        film: &wgpu::Buffer,
    ) {
        let (Some(m), Some(p)) = (&self.maps, &self.passes) else { return };
        for (pipeline, from, to) in [(&p.open, &self.none, &m.raw), (&p.smooth, &m.raw, &m.smooth)] {
            let texture =
                |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("corner shadows"),
                layout: &p.input,
                entries: &[
                    wgpu::BindGroupEntry { binding: 3, resource: film.as_entire_binding() },
                    texture(9, from),
                    texture(10, &m.depth),
                ],
            });
            let mut pass = begin(encoder, to, wgpu::LoadOp::Clear(wgpu::Color::WHITE));
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, globals, &[]);
            pass.set_bind_group(1, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
