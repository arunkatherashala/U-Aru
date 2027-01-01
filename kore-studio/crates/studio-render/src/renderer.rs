//! Draws a project into a [`Target`].

use crate::lights::{choose, plan, Chosen, Film, MAX_LIGHTS};
use crate::occlusion::Occlusion;
use crate::pipelines::{Fine, Instance, Pipelines, Vertex, COLOR, DEPTH, MASK, SAMPLES};
use crate::post_dof::{Pass, Post};
use crate::shadows::{reaches, LOCAL_LAYERS, LOCAL_SIZE, TILE};
use crate::{Gpu, Image, RenderError, Result};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use studio_core::glam::{Mat4, Vec3};
use studio_core::view::View;
use studio_core::{AssetId, Background, LightKind, MeshAsset, NodeId, NodeKind, Project};
use wgpu::util::DeviceExt;

const SHADOW_SIZE: u32 = 4096;

/// Editor-only drawing. The default draws nothing extra.
#[derive(Clone, Debug, Default)]
pub struct Overlay {
    pub grid: bool,
    /// Nodes to outline (with everything below them).
    pub selected: Vec<NodeId>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub triangles: usize,
    pub draws: usize,
    pub instances: usize,
    /// Lights beyond the limit of 8.
    pub lights_dropped: usize,
    /// Lamps that should cast a shadow but found no free shadow map.
    pub shadows_dropped: usize,
    pub particles: usize,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuLight {
    place: [f32; 4],
    color: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    shadow_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    params: [f32; 4],
    env_top: [f32; 4],
    env_horizon: [f32; 4],
    env_bottom: [f32; 4],
    back_a: [f32; 4],
    back_b: [f32; 4],
    grid: [f32; 4],
    lights: [GpuLight; MAX_LIGHTS],
}

struct GpuMesh {
    /// Kept to notice when the asset was replaced.
    source: Arc<MeshAsset>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

/// Colour, depth and selection buffers of one size.
pub struct Target {
    size: (u32, u32),
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    multisampled: wgpu::TextureView,
    depth: wgpu::TextureView,
    mask: wgpu::TextureView,
}

impl Target {
    pub fn new(device: &wgpu::Device, size: (u32, u32)) -> Result<Target> {
        let limit = device.limits().max_texture_dimension_2d;
        if size.0 == 0 || size.1 == 0 || size.0 > limit || size.1 > limit {
            return Err(RenderError::Size(size.0, size.1));
        }
        let texture = |label, format, samples, usage| texture_2d(device, label, size, format, samples, usage);
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        let color = texture("colour", COLOR, 1, attach | read | wgpu::TextureUsages::COPY_SRC);
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        Ok(Target {
            size,
            color_view: color.create_view(&Default::default()),
            color,
            multisampled: view(texture("colour 4x", COLOR, SAMPLES, attach)),
            depth: view(texture("depth 4x", DEPTH, SAMPLES, attach)),
            mask: view(texture("selection", MASK, 1, attach | read)),
        })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The finished picture, sRGB-encoded in an `Rgba8Unorm` texture.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.color_view
    }

    pub fn read(&self, gpu: &Gpu) -> Result<Image> {
        let (width, height) = self.size;
        Ok(Image::from_rgba(width, height, &read_texture(gpu, &self.color, self.size, 4)?))
    }
}

/// Bytes of a texture with `pixel` bytes per pixel, rows from the top.
pub(crate) fn read_texture(gpu: &Gpu, texture: &wgpu::Texture, size: (u32, u32), pixel: u32) -> Result<Vec<u8>> {
    let (width, height) = size;
    let row = (width * pixel).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: row as u64 * height as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        texture.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.wait()?;
    let fail = |e: String| RenderError::Readback(e);
    rx.recv().map_err(|e| fail(e.to_string()))?.map_err(|e| fail(e.to_string()))?;
    let data = buffer.slice(..).get_mapped_range().map_err(|e| fail(e.to_string()))?;
    let mut rgba = Vec::with_capacity(width as usize * height as usize * pixel as usize);
    for line in data.chunks_exact(row as usize) {
        rgba.extend_from_slice(&line[..(width * pixel) as usize]);
    }
    Ok(rgba)
}

fn texture_2d(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    sample_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

pub struct Renderer {
    pipelines: Pipelines,
    globals: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    shadow_group: wgpu::BindGroup,
    /// Shadow maps of lamps; one small layer until a lamp needs them.
    local_maps: wgpu::Texture,
    /// `Globals` with the matrix of one shadow map each.
    shadow_globals: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    film: wgpu::Buffer,
    occlusion: Occlusion,
    /// Without and with haze.
    fine: [Option<Fine>; 2],
    post: Post,
    /// Renders through the linear buffers even where nothing needs them.
    pub(crate) always_linear: bool,
    meshes: HashMap<AssetId, GpuMesh>,
    instances: wgpu::Buffer,
    instance_capacity: u64,
    pub(crate) skins: crate::skin::Skins,
}

/// Middle and radius of a ball around one instance.
type Ball = (Vec3, f32);

/// Instances of one mesh, as ranges in the instance buffer.
struct Draw {
    mesh: AssetId,
    all: std::ops::Range<u32>,
    /// The selected ones come first.
    selected: std::ops::Range<u32>,
}

impl Renderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let pipelines = Pipelines::new(device);
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &pipelines.globals,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let size = SHADOW_SIZE.min(device.limits().max_texture_dimension_2d);
        let shadow_view = texture_2d(
            device,
            "shadow map",
            (size, size),
            DEPTH,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let film = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("film"),
            size: size_of::<Film>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let local_maps = local_maps(device, 1, 1);
        let occlusion = Occlusion::new(device);
        let shadow_group =
            shadow_group(device, &pipelines, &shadow_view, &sampler, &local_maps, &film, occlusion.map());
        let instance_capacity = 256;
        Renderer {
            instances: instance_buffer(device, instance_capacity),
            occlusion,
            fine: [None, None],
            post: Post::new(device, &pipelines.shader, &pipelines.globals),
            pipelines,
            shadow_sampler: sampler,
            local_maps,
            shadow_globals: Vec::new(),
            film,
            always_linear: false,
            globals,
            globals_group,
            shadow_view,
            shadow_group,
            meshes: HashMap::new(),
            instance_capacity,
            skins: crate::skin::Skins::new(device),
        }
    }

    /// Records and submits one frame. Does not wait for the GPU.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &Project,
        view: &View,
        target: &Target,
        overlay: &Overlay,
    ) -> Stats {
        self.sync_meshes(device, project);
        self.skins.bend(device, queue, project);
        let (instances, draws, glass, balls, mut stats) = self.collect(project, overlay, view.eye);
        if instances.len() as u64 > self.instance_capacity {
            self.instance_capacity = (instances.len() as u64).next_power_of_two();
            self.instances = instance_buffer(device, self.instance_capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&instances));
        let chosen = choose(project);
        let plan = plan(project, view, target.size, &chosen);
        let linear = plan.linear || self.always_linear;
        let globals = globals(project, view, &chosen);
        stats.lights_dropped = chosen.dropped;
        stats.shadows_dropped = plan.shadows_dropped;
        stats.particles = project.shown.sprites.len();
        queue.write_buffer(&self.film, 0, bytemuck::bytes_of(&plan.film));
        if plan.fine {
            let haze = project.settings().atmosphere.is_some_and(|a| a.fog > 0.0);
            self.fine[usize::from(haze)].get_or_insert_with(|| Fine::new(device, &self.pipelines, haze));
            self.occlusion.prepare(device, &self.pipelines);
        }
        let more_maps = !plan.locals.is_empty() && self.local_maps.depth_or_array_layers() == 1;
        if more_maps {
            self.local_maps = local_maps(device, LOCAL_SIZE, LOCAL_LAYERS as u32);
        }
        let other_size = plan.fine && self.occlusion.fit(device, target.size);
        if more_maps || other_size {
            let (view, sampler) = (&self.shadow_view, &self.shadow_sampler);
            self.shadow_group = shadow_group(
                device,
                &self.pipelines,
                view,
                sampler,
                &self.local_maps,
                &self.film,
                self.occlusion.map(),
            );
        }
        let cascades = if globals.params[3] > 0.5 { plan.cascades } else { 0 };
        let maps = plan.film.cascade_proj[..cascades].iter().copied();
        let maps: Vec<_> = maps.map(|m| Mat4::from_cols_array_2d(&m)).chain(plan.locals.iter().copied()).collect();
        self.write_shadow_globals(device, queue, &globals, &maps);
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));

        let mut encoder = device.create_command_encoder(&Default::default());
        {
            // Always cleared, so a removed light leaves no old shadow.
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                depth_stencil_attachment: clear_depth(&self.shadow_view, 1.0, wgpu::StoreOp::Store),
                ..Default::default()
            });
            if globals.params[3] > 0.5 {
                pass.set_pipeline(&self.pipelines.shadow);
                if cascades == 0 {
                    self.draw_meshes(&mut pass, &self.globals_group, &draws, |d| d.all.clone());
                }
                for (i, ((_, group), map)) in self.shadow_globals.iter().zip(&maps).take(cascades).enumerate() {
                    let (x, y, size) = ((i as u32 & 1) * TILE, (i as u32 >> 1) * TILE, TILE);
                    pass.set_viewport(x as f32, y as f32, size as f32, size as f32, 0.0, 1.0);
                    pass.set_scissor_rect(x, y, size, size);
                    self.draw_shadow(&mut pass, group, &draws, &balls, map);
                }
            }
        }
        for (i, ((_, group), map)) in self.shadow_globals.iter().zip(&maps).skip(cascades).enumerate() {
            let layer = self.local_maps.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lamp shadow"),
                depth_stencil_attachment: clear_depth(&layer, 1.0, wgpu::StoreOp::Store),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipelines.shadow);
            self.draw_shadow(&mut pass, group, &draws, &balls, map);
        }
        if let Some(depth) = self.occlusion.depth().filter(|_| plan.fine) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("distances"),
                depth_stencil_attachment: clear_depth(depth, 0.0, wgpu::StoreOp::Store),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipelines.distances);
            self.draw_meshes(&mut pass, &self.globals_group, &draws, |d| d.all.clone());
            drop(pass);
            self.occlusion.run(device, &mut encoder, &self.globals_group, &self.film);
        }
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        {
            if linear {
                self.post.buffers(device, target.size);
            }
            let (colors, depth) = match self.post.made().filter(|_| linear) {
                Some(b) => {
                    (color(&b.samples_color, None, clear), clear_depth(&b.samples_depth, 0.0, wgpu::StoreOp::Store))
                }
                None => (
                    color(&target.multisampled, Some(&target.color_view), clear),
                    clear_depth(&target.depth, 0.0, wgpu::StoreOp::Discard),
                ),
            };
            let p = &self.pipelines;
            let hazy = project.settings().atmosphere.is_some_and(|a| a.fog > 0.0);
            let (film_mesh, film_glass) = match (plan.fine, hazy) {
                (true, _) => {
                    let fine = self.fine[usize::from(hazy)].as_ref().expect("made above");
                    (&fine.solid, &fine.glass)
                }
                (false, true) => (&p.mesh_film_haze, &p.glass_film_haze),
                (false, false) => (&p.mesh_film, &p.glass_film),
            };
            let (backdrop, mesh, grid) =
                if linear { (&p.backdrop_film, film_mesh, &p.grid_film) } else { (&p.backdrop, &p.mesh, &p.grid) };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[colors],
                depth_stencil_attachment: depth,
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_bind_group(1, &self.shadow_group, &[]);
            pass.set_pipeline(backdrop);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(mesh);
            self.draw_meshes(&mut pass, &self.globals_group, &draws, |d| d.all.clone());
            if overlay.grid {
                pass.set_pipeline(grid);
                pass.draw(0..6, 0..1);
            }
            if !glass.is_empty() {
                pass.set_pipeline(if linear { film_glass } else { &p.glass });
                self.draw_meshes(&mut pass, &self.globals_group, &glass, |d| d.all.clone());
            }
        }
        if linear {
            let shared = Pass { device, queue, globals: &self.globals_group, film: &self.film };
            let sprites = &project.shown.sprites;
            self.post.run(&shared, &mut encoder, &plan, sprites, view, &target.color_view);
        }
        if draws.iter().chain(&glass).any(|d| !d.selected.is_empty()) {
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("selection"),
                    color_attachments: &[color(&target.mask, None, clear)],
                    ..Default::default()
                });
                pass.set_pipeline(&self.pipelines.mask);
                self.draw_meshes(&mut pass, &self.globals_group, &draws, |d| d.selected.clone());
                self.draw_meshes(&mut pass, &self.globals_group, &glass, |d| d.selected.clone());
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("selection"),
                layout: &self.pipelines.mask_input,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&target.mask),
                }],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("outline"),
                color_attachments: &[color(&target.color_view, None, wgpu::LoadOp::Load)],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipelines.outline);
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_bind_group(1, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        stats
    }

    pub(crate) fn read_linear(&self, gpu: &Gpu) -> Result<Vec<[f32; 4]>> {
        self.post.read(gpu)
    }

    fn write_shadow_globals(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, globals: &Globals, maps: &[Mat4]) {
        while self.shadow_globals.len() < maps.len() {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadow globals"),
                size: size_of::<Globals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow globals"),
                layout: &self.pipelines.globals,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
            });
            self.shadow_globals.push((buffer, group));
        }
        for (m, (buffer, _)) in maps.iter().zip(&self.shadow_globals) {
            queue.write_buffer(
                buffer,
                0,
                bytemuck::bytes_of(&Globals { shadow_proj: m.to_cols_array_2d(), ..*globals }),
            );
        }
    }

    /// Draws the instances that one shadow map can see.
    fn draw_shadow(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        globals: &wgpu::BindGroup,
        draws: &[Draw],
        balls: &[Ball],
        map: &Mat4,
    ) {
        let mut seen = Vec::new();
        for d in draws {
            for i in d.all.clone() {
                let (center, radius) = balls[i as usize];
                if !reaches(map, center, radius) {
                    continue;
                }
                match seen.last_mut() {
                    Some(Draw { mesh, all, .. }) if *mesh == d.mesh && all.end == i => all.end = i + 1,
                    _ => seen.push(Draw { mesh: d.mesh, all: i..i + 1, selected: 0..0 }),
                }
            }
        }
        self.draw_meshes(pass, globals, &seen, |d| d.all.clone());
    }

    fn draw_meshes(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        globals: &wgpu::BindGroup,
        draws: &[Draw],
        range: impl Fn(&Draw) -> std::ops::Range<u32>,
    ) {
        pass.set_bind_group(0, globals, &[]);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for d in draws {
            let r = range(d);
            if r.is_empty() {
                continue;
            }
            let m = &self.meshes[&d.mesh];
            pass.set_vertex_buffer(0, self.skins.vertices(d.mesh).unwrap_or(&m.vertices).slice(..));
            pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..m.count, 0, r);
        }
    }

    /// Uploads new and changed meshes and drops removed ones.
    fn sync_meshes(&mut self, device: &wgpu::Device, project: &Project) {
        self.meshes.retain(|id, m| project.meshes().get(id).is_some_and(|a| Arc::ptr_eq(a, &m.source)));
        for (id, asset) in project.meshes() {
            if asset.data.indices.is_empty() || self.meshes.contains_key(id) {
                continue;
            }
            let d = &asset.data;
            let vertices: Vec<Vertex> = d
                .positions
                .iter()
                .zip(&d.normals)
                .zip(&d.uvs)
                .map(|((p, n), uv)| Vertex { position: *p, normal: *n, uv: *uv })
                .collect();
            let buffer = |label, contents: &[u8], usage| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
            };
            let mesh = GpuMesh {
                source: asset.clone(),
                vertices: buffer("vertices", bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX),
                indices: buffer("indices", bytemuck::cast_slice(&d.indices), wgpu::BufferUsages::INDEX),
                count: d.indices.len() as u32,
            };
            self.meshes.insert(*id, mesh);
        }
    }

    /// Solid meshes, then see-through ones from far to near. The latter throw no shadow.
    fn collect(
        &self,
        project: &Project,
        overlay: &Overlay,
        eye: Vec3,
    ) -> (Vec<Instance>, Vec<Draw>, Vec<Draw>, Vec<Ball>, Stats) {
        let scene = project.scene();
        // Per mesh: selected instances, then the others.
        let mut by_mesh: BTreeMap<AssetId, [Vec<(Instance, Ball)>; 2]> = BTreeMap::new();
        let mut clear: Vec<(AssetId, Instance, Ball, bool)> = Vec::new();
        // Depth of the selected node we are below, if any.
        let mut inside: Option<usize> = None;
        for v in scene.walk() {
            if inside.is_some_and(|d| v.depth <= d) {
                inside = None;
            }
            if inside.is_none() && overlay.selected.contains(&v.id) {
                inside = Some(v.depth);
            }
            let Some(NodeKind::Mesh { mesh, material }) = scene.get(v.id).map(|n| n.kind) else { continue };
            if v.visible && self.meshes.contains_key(&mesh) {
                let b = project.meshes()[&mesh].aabb.transformed(&v.world);
                let ball = if b.is_empty() { (Vec3::ZERO, 0.0) } else { (b.center(), b.radius()) };
                let look = &project.materials()[&material];
                let i = instance(&v.world, look);
                if look.opacity < 1.0 {
                    if look.opacity > 0.0 {
                        clear.push((mesh, i, ball, inside.is_some()));
                    }
                    continue;
                }
                by_mesh.entry(mesh).or_default()[usize::from(inside.is_none())].push((i, ball));
            }
        }
        let (mut instances, mut draws, mut balls) = (Vec::new(), Vec::new(), Vec::new());
        let mut stats = Stats::default();
        for (mesh, [selected, others]) in by_mesh {
            let start = instances.len() as u32;
            let split = start + selected.len() as u32;
            for (i, ball) in selected.into_iter().chain(others) {
                instances.push(i);
                balls.push(ball);
            }
            let end = instances.len() as u32;
            stats.triangles += (end - start) as usize * self.meshes[&mesh].count as usize / 3;
            draws.push(Draw { mesh, all: start..end, selected: start..split });
        }
        clear.sort_by(|a, b| eye.distance_squared(b.2 .0).total_cmp(&eye.distance_squared(a.2 .0)));
        let mut glass = Vec::new();
        for (mesh, i, ball, selected) in clear {
            let at = instances.len() as u32;
            instances.push(i);
            balls.push(ball);
            stats.triangles += self.meshes[&mesh].count as usize / 3;
            glass.push(Draw { mesh, all: at..at + 1, selected: at..at + u32::from(selected) });
        }
        stats.draws = draws.len() + glass.len();
        stats.instances = instances.len();
        (instances, draws, glass, balls, stats)
    }
}

fn clear_depth(
    view: &wgpu::TextureView,
    value: f32,
    store: wgpu::StoreOp,
) -> Option<wgpu::RenderPassDepthStencilAttachment<'_>> {
    Some(wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(value), store }),
        stencil_ops: None,
    })
}

fn color<'a>(
    view: &'a wgpu::TextureView,
    resolve_target: Option<&'a wgpu::TextureView>,
    load: wgpu::LoadOp<wgpu::Color>,
) -> Option<wgpu::RenderPassColorAttachment<'a>> {
    let store = if resolve_target.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
    Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target,
        ops: wgpu::Operations { load, store },
    })
}

fn local_maps(device: &wgpu::Device, size: u32, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lamp shadow maps"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn shadow_group(
    device: &wgpu::Device,
    pipelines: &Pipelines,
    sun: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    lamps: &wgpu::Texture,
    film: &wgpu::Buffer,
    open: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let lamps = lamps.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("shadow"),
        layout: &pipelines.shadow_input,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(sun) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&lamps) },
            wgpu::BindGroupEntry { binding: 3, resource: film.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(open) },
        ],
    })
}

fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instances"),
        size: capacity * size_of::<Instance>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn instance(world: &Mat4, m: &studio_core::Material) -> Instance {
    let with = |c: [f32; 3], a: f32| {
        let [r, g, b] = c.map(srgb_to_linear);
        [r, g, b, a]
    };
    Instance {
        rows: [world.row(0).to_array(), world.row(1).to_array(), world.row(2).to_array()],
        color_roughness: with(m.color, m.roughness),
        emissive_metallic: with(m.emissive, m.metallic),
        spec_coat_sss_ao: [m.specular, m.clearcoat, m.subsurface, m.ao],
        normal_height_var_noise: [m.normal_strength, m.height, m.variation, m.noise_scale],
        seed: [m.seed, m.opacity.clamp(0.0, 1.0), 0.0, 0.0],
        pattern: [m.pattern.into(), m.detail, m.pore, m.wear],
        cloth: [m.sheen, m.fold_shade, m.fold_freq, m.curl_shade],
    }
}

fn srgb_to_linear(v: f32) -> f32 {
    let v = v.max(0.0);
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn globals(project: &Project, view: &View, chosen: &Chosen) -> Globals {
    let s = project.settings();
    let linear = |c: [f32; 3], a: f32| {
        let [r, g, b] = c.map(srgb_to_linear);
        [r, g, b, a]
    };
    let (back_a, back_b) = match s.background {
        Background::Vertical { top, bottom } => (linear(top, 0.0), linear(bottom, 0.0)),
        Background::Radial { center, edge } => (linear(center, 1.0), linear(edge, 0.0)),
    };
    let air = s.atmosphere.unwrap_or_default();
    let (mut back_a, mut back_b) = (back_a, back_b);
    if air.sky {
        (back_a[3], back_b[3]) = (2.0, air.stars);
    }
    let shadow = chosen.sun.map(|s| s.travel());
    let mut lights = Vec::new();
    // Lamps in physical units are in `Film`.
    for v in chosen.all.iter().filter(|v| !v.light.lamp.physical) {
        let (l, travel) = (v.light, v.travel());
        let key = chosen.sun.is_some_and(|s| s.id == v.id);
        let place = match l.kind {
            LightKind::Directional => travel.extend(0.0),
            _ => v.world.w_axis.truncate().extend(1.0),
        };
        let light = GpuLight {
            place: place.to_array(),
            color: [l.color[0], l.color[1], l.color[2], l.intensity],
            params: [l.radius, l.specular as u8 as f32, key as u8 as f32, 0.0],
        };
        if key {
            lights.insert(0, light);
        } else {
            lights.push(light);
        }
    }
    let count = lights.len() as f32;
    lights.resize(MAX_LIGHTS, bytemuck::Zeroable::zeroed());

    let bounds = project.bounds(&[]);
    let shadow = shadow.filter(|_| !bounds.is_empty());
    let radius = bounds.radius().max(0.1);
    let shadow_proj = shadow.map_or(Mat4::IDENTITY, |d| shadow_projection(d, bounds.center(), radius));
    let height = view.eye.y.abs().max(1.0);
    let ahead = view.eye + view.forward() * height;
    Globals {
        view_proj: view.view_proj().to_cols_array_2d(),
        shadow_proj: shadow_proj.to_cols_array_2d(),
        eye: view.eye.extend(count).to_array(),
        params: [
            s.ambient,
            s.env_intensity,
            2.0 * radius / SHADOW_SIZE as f32,
            if shadow.is_some() { 1.0 } else { 0.0 },
        ],
        env_top: linear(s.env_top, air.fog),
        env_horizon: linear(s.env_horizon, air.fog_start),
        env_bottom: linear(s.env_bottom, 0.0),
        back_a,
        back_b,
        grid: [ahead.x, 0.0, ahead.z, (height * 25.0).clamp(40.0, 4000.0)],
        lights: lights.try_into().unwrap_or_else(|_| unreachable!("resized to the limit")),
    }
}

/// Parallel projection along `dir` that holds the whole scene sphere.
fn shadow_projection(dir: Vec3, center: Vec3, radius: f32) -> Mat4 {
    let up = if dir.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
    let right = dir.cross(up).normalize();
    let up = right.cross(dir);
    let (x, y, z) = (right / radius, up / radius, dir / (2.0 * radius));
    let c = |v: Vec3, offset: f32| v.extend(offset - v.dot(center));
    Mat4::from_cols(c(x, 0.0), c(y, 0.0), c(z, 0.5), Vec3::ZERO.extend(1.0)).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_box_holds_the_scene() {
        let (c, r) = (Vec3::new(3.0, 1.0, -2.0), 5.0);
        for dir in [Vec3::NEG_Y, Vec3::new(-0.4, -0.8, -0.4).normalize()] {
            let m = shadow_projection(dir, c, r);
            for d in [Vec3::X, Vec3::Y, Vec3::Z, dir, -dir] {
                let p = m.transform_point3(c + d * r);
                assert!(p.x.abs() <= 1.0001 && p.y.abs() <= 1.0001 && (-1e-4..=1.0001).contains(&p.z), "{p}");
            }
            assert!(m.transform_point3(c + dir).z > m.transform_point3(c).z, "deeper along the light");
        }
    }
}
