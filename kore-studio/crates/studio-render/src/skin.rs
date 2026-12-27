//! Skinning on the graphics card: a compute pass bends the vertices of each
//! skin before the frame is drawn.

use crate::pipelines::Vertex;
use crate::Renderer;
use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Arc;
use studio_core::skeleton::Influence;
use studio_core::{AssetId, MeshAsset, Project};
use wgpu::util::DeviceExt;

/// A mesh that is drawn bent. The mesh must be used by one object only.
#[derive(Clone, Debug)]
pub struct SkinDraw {
    pub mesh: AssetId,
    /// One per vertex.
    pub weights: Arc<Vec<Influence>>,
    /// Rows of a matrix per bone; or turn, shift and size when `dual`.
    pub bones: Vec<[[f32; 4]; 3]>,
    pub dual: bool,
}

struct Skin {
    /// Kept to notice changes.
    source: Arc<MeshAsset>,
    weights: Arc<Vec<Influence>>,
    count: u32,
    room: u64,
    params: wgpu::Buffer,
    bones: wgpu::Buffer,
    bent: wgpu::Buffer,
    group: wgpu::BindGroup,
}

pub(crate) struct Skins {
    pipeline: Option<wgpu::ComputePipeline>,
    asked: Vec<SkinDraw>,
    skins: HashMap<AssetId, Skin>,
}

const GROUP: u32 = 64;

impl Skins {
    pub(crate) fn new(device: &wgpu::Device) -> Skins {
        let l = device.limits();
        let able = l.max_storage_buffers_per_shader_stage >= 4 && l.max_compute_workgroups_per_dimension > 0;
        let pipeline = able.then(|| {
            let module = device.create_shader_module(wgpu::include_wgsl!("skin.wgsl"));
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("skin"),
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        Skins { pipeline, asked: Vec::new(), skins: HashMap::new() }
    }

    /// Vertices to draw instead of the ones at rest.
    pub(crate) fn vertices(&self, mesh: AssetId) -> Option<&wgpu::Buffer> {
        self.skins.get(&mesh).map(|s| &s.bent)
    }

    /// Bends every skin that was asked for. Work is sent before the frame's own.
    pub(crate) fn bend(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, project: &Project) {
        let asked = std::mem::take(&mut self.asked);
        let mut old = std::mem::take(&mut self.skins);
        let Some(pipeline) = &self.pipeline else { return };
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut any = false;
        for a in &asked {
            let Some(asset) = project.meshes().get(&a.mesh) else { continue };
            let bones = &a.bones;
            let fits = |s: &Skin| {
                Arc::ptr_eq(&s.source, asset) && Arc::ptr_eq(&s.weights, &a.weights) && s.room >= bones.len() as u64
            };
            // The id changes when effects come and go; the buffers stay good.
            if let Some(id) = old.iter().find(|(_, s)| fits(s)).map(|(id, _)| *id) {
                self.skins.extend(old.remove(&id).map(|s| (a.mesh, s)));
            } else {
                let n = asset.data.positions.len();
                let room = n > 0 && a.weights.len() == n && !bones.is_empty();
                let limit = device.limits().max_compute_workgroups_per_dimension as usize * GROUP as usize;
                if !room || n > limit {
                    continue;
                }
                let skin = Skin::new(device, pipeline, asset.clone(), a.weights.clone(), bones.len() as u64);
                self.skins.insert(a.mesh, skin);
            }
            let s = &self.skins[&a.mesh];
            queue.write_buffer(&s.params, 0, bytemuck::cast_slice(&[s.count, u32::from(a.dual), 0, 0]));
            queue.write_buffer(&s.bones, 0, bytemuck::cast_slice(bones));
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &s.group, &[]);
            pass.dispatch_workgroups(s.count.div_ceil(GROUP), 1, 1);
            any = true;
        }
        if any {
            queue.submit([encoder.finish()]);
        }
    }
}

impl Skin {
    fn new(
        device: &wgpu::Device,
        pipeline: &wgpu::ComputePipeline,
        source: Arc<MeshAsset>,
        weights: Arc<Vec<Influence>>,
        bones: u64,
    ) -> Skin {
        use wgpu::BufferUsages as Use;
        let d = &source.data;
        let vertices: Vec<Vertex> = (0..d.positions.len())
            .map(|i| Vertex { position: d.positions[i], normal: d.normals[i], uv: d.uvs[i] })
            .collect();
        let packed: Vec<[u32; 8]> = weights
            .iter()
            .map(|v| {
                let b = v.bones.map(u32::from);
                let w = v.weights.map(f32::to_bits);
                [b[0] | b[1] << 16, b[2] | b[3] << 16, 0, 0, w[0], w[1], w[2], w[3]]
            })
            .collect();
        let filled = |label, contents: &[u8]| {
            let usage = Use::STORAGE;
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        let empty = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        let (rest, influences) = (
            filled("skin: at rest", bytemuck::cast_slice(&vertices)),
            filled("skin: weights", bytemuck::cast_slice(&packed)),
        );
        let params = empty("skin: settings", 16, Use::UNIFORM | Use::COPY_DST);
        let row = size_of::<[[f32; 4]; 3]>() as u64;
        let bone_buffer = empty("skin: bones", bones * row, Use::STORAGE | Use::COPY_DST);
        let size = (vertices.len() * size_of::<Vertex>()) as u64;
        let bent = empty("skin: bent", size, Use::STORAGE | Use::VERTEX);
        let buffers = [&params, &rest, &influences, &bone_buffer, &bent];
        let entries: Vec<_> = buffers
            .iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skin"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        Skin { count: vertices.len() as u32, source, weights, room: bones, params, bones: bone_buffer, bent, group }
    }
}

impl Renderer {
    /// Whether this graphics device can bend meshes.
    pub fn can_bend(&self) -> bool {
        self.skins.pipeline.is_some()
    }

    /// Skins of the next picture; [`Renderer::render`] uses them up.
    pub fn set_skins(&mut self, skins: Vec<SkinDraw>) {
        self.skins.asked = skins;
    }
}
