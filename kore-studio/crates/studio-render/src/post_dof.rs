//! From the linear picture to the finished one: samples joined, depth of field,
//! particles, motion blur, glow, tone curve (`film.wgsl`).

use crate::lights::Plan;
use crate::particles::{ordered, SpriteBuffer};
use crate::pipelines::{COLOR, DEPTH, FINE, SAMPLES};
use crate::{Gpu, RenderError, Result};
use studio_core::particles::Sprite;
use studio_core::view::View;

pub const LINEAR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const GLOW_STEPS: u32 = 6;

/// Linear buffers of one picture size.
pub struct Buffers {
    size: (u32, u32),
    pub samples_color: wgpu::TextureView,
    pub samples_depth: wgpu::TextureView,
    /// Read from one, write to the other. a: distance.
    pair: [(wgpu::Texture, wgpu::TextureView); 2],
    glow: Vec<wgpu::TextureView>,
    streak: wgpu::TextureView,
    /// Longest way and widest blur in each tile.
    tiles: wgpu::TextureView,
}

impl Buffers {
    fn new(device: &wgpu::Device, size: (u32, u32)) -> Buffers {
        let texture = |label, (width, height), format, sample_count, more| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | more,
                view_formats: &[],
            })
        };
        let none = wgpu::TextureUsages::empty();
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        let one = || {
            let t = texture("linear", size, LINEAR, 1, wgpu::TextureUsages::COPY_SRC);
            let v = t.create_view(&Default::default());
            (t, v)
        };
        Buffers {
            size,
            samples_color: view(texture("linear 4x", size, LINEAR, SAMPLES, none)),
            samples_depth: view(texture("linear depth 4x", size, DEPTH, SAMPLES, none)),
            pair: [one(), one()],
            tiles: {
                // As `tile_size` in the shader.
                let tile = (size.1 as f32 * 0.03).ceil() as u32 + 1;
                view(texture("ways", (size.0.div_ceil(tile), size.1.div_ceil(tile)), LINEAR, 1, none))
            },
            glow: (1..=GLOW_STEPS)
                .map(|i| view(texture("glow", ((size.0 >> i).max(1), (size.1 >> i).max(1)), LINEAR, 1, none)))
                .collect(),
            streak: view(texture("streak", ((size.0 >> 3).max(1), (size.1 >> 3).max(1)), LINEAR, 1, none)),
        }
    }
}

pub struct Post {
    join_input: wgpu::BindGroupLayout,
    post_input: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    join: wgpu::RenderPipeline,
    focus: wgpu::RenderPipeline,
    motion: wgpu::RenderPipeline,
    tiles: wgpu::RenderPipeline,
    glow_start: wgpu::RenderPipeline,
    glow_down: wgpu::RenderPipeline,
    glow_up: wgpu::RenderPipeline,
    streak: wgpu::RenderPipeline,
    streak_add: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    fine_glow_start: wgpu::RenderPipeline,
    fine_finish: wgpu::RenderPipeline,
    sprite: wgpu::RenderPipeline,
    sprites: SpriteBuffer,
    buffers: Option<Buffers>,
    /// Which of the pair holds the last linear picture.
    last: usize,
}

/// What every pass of one picture shares.
pub struct Pass<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub globals: &'a wgpu::BindGroup,
    pub film: &'a wgpu::Buffer,
}

const SPRITE_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];

impl Post {
    pub fn new(device: &wgpu::Device, shader: &wgpu::ShaderModule, globals: &wgpu::BindGroupLayout) -> Post {
        let stages = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: stages, ty, count: None };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        };
        let color = |filterable| wgpu::TextureSampleType::Float { filterable };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        let join_input = layout(
            "join input",
            &[
                entry(3, uniform()),
                entry(7, texture(color(false), true)),
                entry(8, texture(wgpu::TextureSampleType::Depth, true)),
            ],
        );
        let post_input = layout(
            "post input",
            &[
                entry(3, uniform()),
                entry(4, texture(color(true), false)),
                entry(5, texture(color(true), false)),
                entry(6, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        );
        let build =
            |vertex: &str, fragment: &str, input: &wgpu::BindGroupLayout, format, blend, write_mask, constants| {
                let sprite = vertex == "vs_sprite";
                let buffers = [Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Sprite>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &SPRITE_ATTRIBUTES,
                })];
                let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(fragment),
                    bind_group_layouts: &[Some(globals), Some(input)],
                    ..Default::default()
                });
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(fragment),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: shader,
                        entry_point: Some(vertex),
                        compilation_options: Default::default(),
                        buffers: if sprite { &buffers } else { &[] },
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: shader,
                        entry_point: Some(fragment),
                        compilation_options: wgpu::PipelineCompilationOptions { constants, ..Default::default() },
                        targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        let all = wgpu::ColorWrites::ALL;
        let post = |fragment| build("vs_screen", fragment, &post_input, LINEAR, None, all, &[]);
        let one = wgpu::BlendFactor::One;
        let blend = |dst_factor| {
            let part = wgpu::BlendComponent { src_factor: one, dst_factor, operation: wgpu::BlendOperation::Add };
            Some(wgpu::BlendState { color: part, alpha: part })
        };
        // The distances in a stay as they are.
        let over = blend(wgpu::BlendFactor::OneMinusSrcAlpha);
        Post {
            join: build("vs_screen", "fs_join", &join_input, LINEAR, None, all, &[]),
            focus: post("fs_focus"),
            motion: post("fs_motion"),
            tiles: post("fs_tiles"),
            glow_start: post("fs_glow_start"),
            glow_down: post("fs_glow_down"),
            glow_up: build("vs_screen", "fs_glow_up", &post_input, LINEAR, blend(one), all, &[]),
            streak: post("fs_streak"),
            streak_add: build(
                "vs_screen",
                "fs_streak_add",
                &post_input,
                LINEAR,
                blend(one),
                wgpu::ColorWrites::COLOR,
                &[],
            ),
            finish: build("vs_screen", "fs_finish", &post_input, COLOR, None, all, &[]),
            fine_glow_start: build("vs_screen", "fs_glow_start", &post_input, LINEAR, None, all, FINE),
            fine_finish: build("vs_screen", "fs_finish", &post_input, COLOR, None, all, FINE),
            sprite: build("vs_sprite", "fs_sprite", &join_input, LINEAR, over, wgpu::ColorWrites::COLOR, &[]),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("smooth"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            join_input,
            post_input,
            sprites: SpriteBuffer::default(),
            buffers: None,
            last: 0,
        }
    }

    /// Gets the buffers for the main pass ready.
    pub fn buffers(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.buffers.as_ref().is_none_or(|b| b.size != size) {
            self.buffers = Some(Buffers::new(device, size));
        }
    }

    pub fn made(&self) -> Option<&Buffers> {
        self.buffers.as_ref()
    }

    /// Everything after the main pass.
    pub fn run(
        &mut self,
        p: &Pass,
        encoder: &mut wgpu::CommandEncoder,
        plan: &Plan,
        sprites: &[Sprite],
        view: &View,
        out: &wgpu::TextureView,
    ) {
        let Some(b) = &self.buffers else { return };
        let film = wgpu::BindGroupEntry { binding: 3, resource: p.film.as_entire_binding() };
        let texture = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let samples = p.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("samples"),
            layout: &self.join_input,
            entries: &[film.clone(), texture(7, &b.samples_color), texture(8, &b.samples_depth)],
        });
        let input = |first, second| {
            p.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: &self.post_input,
                entries: &[
                    film.clone(),
                    texture(4, first),
                    texture(5, second),
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            })
        };
        let mut screen = |pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup, to: &wgpu::TextureView, keep| {
            let load = if keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) };
            let mut pass = begin(encoder, to, load);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, p.globals, &[]);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
        };
        let mut now = 0;
        screen(&self.join, &samples, &b.pair[0].1, false);
        if plan.focus {
            screen(&self.tiles, &input(&b.pair[now].1, &b.pair[now].1), &b.tiles, false);
            screen(&self.focus, &input(&b.pair[now].1, &b.tiles), &b.pair[1 - now].1, false);
            now = 1 - now;
        }
        if !sprites.is_empty() {
            let buffer = self.sprites.fill(p.device, p.queue, &ordered(sprites, view));
            let mut pass = begin(encoder, &b.pair[now].1, wgpu::LoadOp::Load);
            pass.set_pipeline(&self.sprite);
            pass.set_bind_group(0, p.globals, &[]);
            pass.set_bind_group(1, &samples, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..sprites.len() as u32);
        }
        let mut screen = |pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup, to: &wgpu::TextureView, keep| {
            let load = if keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) };
            let mut pass = begin(encoder, to, load);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, p.globals, &[]);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
        };
        if plan.motion {
            screen(&self.tiles, &input(&b.pair[now].1, &b.pair[now].1), &b.tiles, false);
            screen(&self.motion, &input(&b.pair[now].1, &b.tiles), &b.pair[1 - now].1, false);
            now = 1 - now;
        }
        if plan.glow || plan.glare {
            let start = if plan.fine { &self.fine_glow_start } else { &self.glow_start };
            screen(start, &input(&b.pair[now].1, &b.pair[now].1), &b.glow[0], false);
            for w in b.glow.windows(2) {
                screen(&self.glow_down, &input(&w[0], &w[0]), &w[1], false);
            }
            if plan.glare {
                screen(&self.streak, &input(&b.glow[2], &b.glow[2]), &b.streak, false);
                screen(&self.streak_add, &input(&b.streak, &b.streak), &b.pair[now].1, true);
            }
            if plan.glow {
                for w in b.glow.windows(2).rev() {
                    screen(&self.glow_up, &input(&w[1], &w[1]), &w[0], true);
                }
            }
        }
        let finish = if plan.fine { &self.fine_finish } else { &self.finish };
        screen(finish, &input(&b.pair[now].1, &b.glow[0]), out, false);
        self.last = now;
    }

    /// The linear picture before exposure and tone curve, rows from the top;
    /// a: distance. For tests and tools.
    pub fn read(&self, gpu: &Gpu) -> Result<Vec<[f32; 4]>> {
        let b = self.buffers.as_ref().ok_or_else(|| RenderError::Readback("no linear picture".into()))?;
        let bytes = crate::renderer::read_texture(gpu, &b.pair[self.last].0, b.size, 8)?;
        let half = |b: &[u8]| from_half(u16::from_le_bytes([b[0], b[1]]));
        Ok(bytes.chunks_exact(8).map(|p| [half(p), half(&p[2..]), half(&p[4..]), half(&p[6..])]).collect())
    }
}

pub fn uniform() -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

pub(crate) fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("film"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

fn from_half(h: u16) -> f32 {
    let sign = if h >> 15 == 1 { -1.0 } else { 1.0 };
    let (e, m) = (i32::from(h >> 10 & 31), f32::from(h & 1023));
    sign * match e {
        0 => m * 2f32.powi(-24),
        31 if m == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    }
}
