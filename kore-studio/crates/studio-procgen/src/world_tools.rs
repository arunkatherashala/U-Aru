//! World composition and management tools.
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldLayer { Terrain, Vegetation, Architecture, Roads, Water }

#[derive(Clone, Debug)]
pub struct Layer {
    pub layer_type: WorldLayer,
    pub data: Vec<f32>,
    pub width: usize,
    pub height: usize,
    pub opacity: f32,
}

impl Layer {
    pub fn new(layer_type: WorldLayer, width: usize, height: usize) -> Self {
        Layer {
            layer_type,
            data: vec![0.0; width * height],
            width,
            height,
            opacity: 1.0,
        }
    }

    pub fn set_opacity(&mut self, opacity: f32) {
        self.opacity = opacity.clamp(0.0, 1.0);
    }

    pub fn get(&self, x: usize, y: usize) -> Option<f32> {
        if x < self.width && y < self.height {
            Some(self.data[y * self.width + x])
        } else {
            None
        }
    }

    pub fn set(&mut self, x: usize, y: usize, value: f32) {
        if x < self.width && y < self.height {
            self.data[y * self.width + x] = value;
        }
    }
}

#[derive(Clone, Debug)]
pub struct World {
    pub layers: Vec<Layer>,
    pub width: usize,
    pub height: usize,
    pub composed: Vec<f32>,
}

impl World {
    pub fn new(width: usize, height: usize) -> Self {
        World {
            layers: Vec::new(),
            width,
            height,
            composed: vec![0.0; width * height],
        }
    }

    pub fn add_layer(&mut self, layer: Layer) {
        self.layers.push(layer);
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn compose(&mut self) {
        self.composed = vec![0.0; self.width * self.height];
        for layer in &self.layers {
            for y in 0..self.height {
                for x in 0..self.width {
                    let idx = y * self.width + x;
                    if idx < layer.data.len() {
                        self.composed[idx] = self.composed[idx] * (1.0 - layer.opacity)
                            + layer.data[idx] * layer.opacity;
                    }
                }
            }
        }
    }

    pub fn get_composed(&self, x: usize, y: usize) -> Option<f32> {
        if x < self.width && y < self.height {
            Some(self.composed[y * self.width + x])
        } else {
            None
        }
    }
}

#[derive(Clone, Debug)]
pub struct LODConfig {
    pub lod_levels: usize,
    pub base_distance: f32,
    pub distance_multiplier: f32,
}

impl Default for LODConfig {
    fn default() -> Self {
        LODConfig {
            lod_levels: 4,
            base_distance: 100.0,
            distance_multiplier: 2.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LODLevel {
    pub level: usize,
    pub data: Vec<f32>,
    pub scale: usize,
}

impl LODLevel {
    pub fn new(level: usize, source_width: usize, scale: usize) -> Self {
        let new_width = source_width / scale.max(1);
        LODLevel {
            level,
            data: vec![0.0; new_width * new_width],
            scale,
        }
    }

    pub fn distance_threshold(&self, config: &LODConfig) -> f32 {
        config.base_distance * config.distance_multiplier.powi(self.level as i32)
    }
}

pub struct LODManager {
    pub config: LODConfig,
    pub lods: Vec<LODLevel>,
}

impl LODManager {
    pub fn new(config: LODConfig, source_width: usize) -> Self {
        let mut lods = Vec::new();
        for level in 0..config.lod_levels {
            let scale = 2_usize.pow(level as u32);
            lods.push(LODLevel::new(level, source_width, scale));
        }
        LODManager { config, lods }
    }

    pub fn generate_from_source(&mut self, source: &[f32], source_width: usize) {
        for lod_level in &mut self.lods {
            let scale = lod_level.scale;
            let new_width = source_width / scale;
            for y in 0..new_width {
                for x in 0..new_width {
                    let idx = y * new_width + x;
                    if idx < lod_level.data.len() {
                        let src_x = (x * scale).min(source_width - 1);
                        let src_y = (y * scale).min(source_width - 1);
                        let src_idx = src_y * source_width + src_x;
                        if src_idx < source.len() {
                            lod_level.data[idx] = source[src_idx];
                        }
                    }
                }
            }
        }
    }

    pub fn select_lod(&self, distance: f32) -> usize {
        for (i, lod) in self.lods.iter().enumerate() {
            if distance < lod.distance_threshold(&self.config) {
                return i;
            }
        }
        self.lods.len() - 1
    }
}

#[derive(Clone, Debug)]
pub struct StreamingChunk {
    pub chunk_id: (i32, i32),
    pub position: Vec3,
    pub size: f32,
    pub data: Vec<f32>,
    pub loaded: bool,
}

impl StreamingChunk {
    pub fn new(chunk_id: (i32, i32), position: Vec3, size: f32) -> Self {
        StreamingChunk {
            chunk_id,
            position,
            size,
            data: vec![0.0; (size as usize) * (size as usize)],
            loaded: false,
        }
    }

    pub fn contains_point(&self, point: Vec3) -> bool {
        point.x >= self.position.x
            && point.x < self.position.x + self.size
            && point.z >= self.position.z
            && point.z < self.position.z + self.size
    }

    pub fn mark_loaded(&mut self) {
        self.loaded = true;
    }

    pub fn mark_unloaded(&mut self) {
        self.loaded = false;
    }
}

pub struct StreamingWorld {
    pub chunks: Vec<StreamingChunk>,
    pub chunk_size: f32,
    pub view_distance: f32,
}

impl StreamingWorld {
    pub fn new(chunk_size: f32, view_distance: f32) -> Self {
        StreamingWorld {
            chunks: Vec::new(),
            chunk_size,
            view_distance,
        }
    }

    pub fn add_chunk(&mut self, chunk: StreamingChunk) -> usize {
        let id = self.chunks.len();
        self.chunks.push(chunk);
        id
    }

    pub fn update_visibility(&mut self, viewer_pos: Vec3) {
        for chunk in &mut self.chunks {
            let distance = (chunk.position - viewer_pos).length();
            if distance < self.view_distance {
                chunk.mark_loaded();
            } else {
                chunk.mark_unloaded();
            }
        }
    }

    pub fn loaded_chunk_count(&self) -> usize {
        self.chunks.iter().filter(|c| c.loaded).count()
    }

    pub fn get_chunk_at(&self, position: Vec3) -> Option<&StreamingChunk> {
        self.chunks.iter().find(|c| c.contains_point(position))
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }
}

pub struct WorldGridGenerator;

impl WorldGridGenerator {
    pub fn create_grid(grid_width: usize, grid_height: usize, chunk_size: f32) -> Vec<StreamingChunk> {
        let mut chunks = Vec::new();
        for y in 0..grid_height {
            for x in 0..grid_width {
                let pos = Vec3::new(
                    (x as f32) * chunk_size,
                    0.0,
                    (y as f32) * chunk_size,
                );
                chunks.push(StreamingChunk::new((x as i32, y as i32), pos, chunk_size));
            }
        }
        chunks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_world_layer_creation() {
        let layer = Layer::new(WorldLayer::Terrain, 64, 64);
        assert_eq!(layer.layer_type, WorldLayer::Terrain);
        assert_eq!(layer.width, 64);
        assert_eq!(layer.height, 64);
    }

    #[test]
    fn test_layer_set_get() {
        let mut layer = Layer::new(WorldLayer::Vegetation, 10, 10);
        layer.set(5, 5, 42.0);
        assert_eq!(layer.get(5, 5), Some(42.0));
    }

    #[test]
    fn test_layer_opacity() {
        let mut layer = Layer::new(WorldLayer::Water, 32, 32);
        layer.set_opacity(0.5);
        assert_eq!(layer.opacity, 0.5);
    }

    #[test]
    fn test_layer_opacity_clamping() {
        let mut layer = Layer::new(WorldLayer::Architecture, 32, 32);
        layer.set_opacity(1.5);
        assert_eq!(layer.opacity, 1.0);
    }

    #[test]
    fn test_world_creation() {
        let world = World::new(128, 128);
        assert_eq!(world.width, 128);
        assert_eq!(world.height, 128);
        assert_eq!(world.layer_count(), 0);
    }

    #[test]
    fn test_world_add_layer() {
        let mut world = World::new(64, 64);
        let layer = Layer::new(WorldLayer::Terrain, 64, 64);
        world.add_layer(layer);
        assert_eq!(world.layer_count(), 1);
    }

    #[test]
    fn test_world_compose() {
        let mut world = World::new(10, 10);
        let mut layer1 = Layer::new(WorldLayer::Terrain, 10, 10);
        for i in 0..layer1.data.len() {
            layer1.data[i] = 1.0;
        }
        layer1.set_opacity(1.0);
        world.add_layer(layer1);
        world.compose();
        assert_eq!(world.get_composed(5, 5), Some(1.0));
    }

    #[test]
    fn test_world_layer_blending() {
        let mut world = World::new(10, 10);
        let mut layer1 = Layer::new(WorldLayer::Terrain, 10, 10);
        for i in 0..layer1.data.len() {
            layer1.data[i] = 1.0;
        }
        let mut layer2 = Layer::new(WorldLayer::Vegetation, 10, 10);
        for i in 0..layer2.data.len() {
            layer2.data[i] = 3.0;
        }
        layer2.set_opacity(0.5);
        world.add_layer(layer1);
        world.add_layer(layer2);
        world.compose();
        assert_eq!(world.get_composed(5, 5), Some(2.0));
    }

    #[test]
    fn test_lod_config_default() {
        let config = LODConfig::default();
        assert_eq!(config.lod_levels, 4);
        assert_eq!(config.base_distance, 100.0);
    }

    #[test]
    fn test_lod_level_creation() {
        let lod = LODLevel::new(0, 256, 1);
        assert_eq!(lod.level, 0);
        assert_eq!(lod.scale, 1);
    }

    #[test]
    fn test_lod_distance_threshold() {
        let config = LODConfig::default();
        let lod0 = LODLevel::new(0, 256, 1);
        let lod1 = LODLevel::new(1, 256, 2);
        let dist0 = lod0.distance_threshold(&config);
        let dist1 = lod1.distance_threshold(&config);
        assert!(dist1 > dist0);
    }

    #[test]
    fn test_lod_manager_creation() {
        let config = LODConfig::default();
        let manager = LODManager::new(config, 256);
        assert_eq!(manager.lods.len(), 4);
    }

    #[test]
    fn test_lod_manager_generate() {
        let config = LODConfig::default();
        let mut manager = LODManager::new(config, 128);
        let source = vec![1.0; 128 * 128];
        manager.generate_from_source(&source, 128);
        assert!(manager.lods[0].data.iter().any(|&x| x != 0.0));
    }

    #[test]
    fn test_lod_manager_select() {
        let config = LODConfig::default();
        let manager = LODManager::new(config, 256);
        let lod_near = manager.select_lod(50.0);
        let lod_far = manager.select_lod(1000.0);
        assert!(lod_far >= lod_near);
    }

    #[test]
    fn test_streaming_chunk_creation() {
        let chunk = StreamingChunk::new((0, 0), Vec3::ZERO, 100.0);
        assert_eq!(chunk.chunk_id, (0, 0));
        assert_eq!(chunk.size, 100.0);
        assert!(!chunk.loaded);
    }

    #[test]
    fn test_streaming_chunk_contains_point() {
        let chunk = StreamingChunk::new((0, 0), Vec3::new(0.0, 0.0, 0.0), 100.0);
        assert!(chunk.contains_point(Vec3::new(50.0, 0.0, 50.0)));
        assert!(!chunk.contains_point(Vec3::new(150.0, 0.0, 50.0)));
    }

    #[test]
    fn test_streaming_chunk_load_unload() {
        let mut chunk = StreamingChunk::new((0, 0), Vec3::ZERO, 100.0);
        assert!(!chunk.loaded);
        chunk.mark_loaded();
        assert!(chunk.loaded);
        chunk.mark_unloaded();
        assert!(!chunk.loaded);
    }

    #[test]
    fn test_streaming_world_creation() {
        let world = StreamingWorld::new(100.0, 500.0);
        assert_eq!(world.chunk_size, 100.0);
        assert_eq!(world.view_distance, 500.0);
    }

    #[test]
    fn test_streaming_world_add_chunk() {
        let mut world = StreamingWorld::new(100.0, 500.0);
        let chunk = StreamingChunk::new((0, 0), Vec3::ZERO, 100.0);
        world.add_chunk(chunk);
        assert_eq!(world.chunk_count(), 1);
    }

    #[test]
    fn test_streaming_world_update_visibility() {
        let mut world = StreamingWorld::new(100.0, 300.0);
        let chunk1 = StreamingChunk::new((0, 0), Vec3::new(0.0, 0.0, 0.0), 100.0);
        let chunk2 = StreamingChunk::new((1, 0), Vec3::new(100.0, 0.0, 0.0), 100.0);
        world.add_chunk(chunk1);
        world.add_chunk(chunk2);
        world.update_visibility(Vec3::new(50.0, 0.0, 50.0));
        assert!(world.loaded_chunk_count() > 0);
    }

    #[test]
    fn test_streaming_world_get_chunk_at() {
        let mut world = StreamingWorld::new(100.0, 500.0);
        let chunk = StreamingChunk::new((0, 0), Vec3::ZERO, 100.0);
        world.add_chunk(chunk);
        let found = world.get_chunk_at(Vec3::new(50.0, 0.0, 50.0));
        assert!(found.is_some());
    }

    #[test]
    fn test_world_grid_generator() {
        let chunks = WorldGridGenerator::create_grid(3, 3, 100.0);
        assert_eq!(chunks.len(), 9);
        assert_eq!(chunks[0].position, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(chunks[1].position, Vec3::new(100.0, 0.0, 0.0));
    }

    #[test]
    fn test_world_layer_types() {
        let types = vec![
            WorldLayer::Terrain,
            WorldLayer::Vegetation,
            WorldLayer::Architecture,
            WorldLayer::Roads,
            WorldLayer::Water,
        ];
        for layer_type in types {
            let layer = Layer::new(layer_type, 32, 32);
            assert_eq!(layer.layer_type, layer_type);
        }
    }
}
