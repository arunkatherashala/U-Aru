//! Road and path generation using splines.
use glam::Vec3;
use rand::Rng;

#[derive(Clone, Debug)]
pub struct SplineSegment {
    pub p0: Vec3,
    pub p1: Vec3,
    pub p2: Vec3,
    pub p3: Vec3,
}

impl SplineSegment {
    pub fn new(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3) -> Self {
        SplineSegment { p0, p1, p2, p3 }
    }

    pub fn evaluate(&self, t: f32) -> Vec3 {
        let t2 = t * t;
        let t3 = t2 * t;
        let mt = 1.0 - t;
        let mt2 = mt * mt;
        let mt3 = mt2 * mt;
        let m = 0.5;

        self.p0 * (-mt3 * m)
            + self.p1 * (mt3 * (2.0 - m) + t3 * (m - 2.0) + 2.0 * m * mt * (t + 1.0))
            + self.p2 * (mt3 * (m - 2.0) + t3 * (2.0 - m) + 2.0 * m * t * (1.0 - mt))
            + self.p3 * (t3 * m)
    }

    pub fn derivative(&self, t: f32) -> Vec3 {
        let m = 0.5;
        let t2 = t * t;
        let mt = 1.0 - t;
        let mt2 = mt * mt;

        (-3.0 * mt2 * m) * self.p0
            + (3.0 * mt2 * (2.0 - m) - 6.0 * mt * m - 3.0 * t2 * (m - 2.0) + 6.0 * t * m * (1.0 - t)) * self.p1
            + (3.0 * mt2 * (m - 2.0) - 6.0 * mt * m + 3.0 * t2 * (2.0 - m) + 6.0 * t * m * mt) * self.p2
            + (3.0 * t2 * m) * self.p3
    }
}

#[derive(Clone, Debug)]
pub struct Road {
    pub path: Vec<Vec3>,
    pub width: f32,
    pub segments: Vec<SplineSegment>,
}

impl Road {
    pub fn new(width: f32) -> Self {
        Road { path: Vec::new(), width, segments: Vec::new() }
    }

    pub fn add_point(&mut self, point: Vec3) { self.path.push(point); }

    pub fn generate_spline(&mut self) {
        if self.path.len() < 2 { return; }
        self.segments.clear();
        for i in 0..self.path.len().saturating_sub(1) {
            let p0 = if i == 0 {
                self.path[0] * 2.0 - self.path[1]
            } else {
                self.path[i - 1]
            };
            let p1 = self.path[i];
            let p2 = self.path[i + 1];
            let p3 = if i + 2 < self.path.len() {
                self.path[i + 2]
            } else {
                self.path[i + 1] * 2.0 - self.path[i]
            };
            self.segments.push(SplineSegment::new(p0, p1, p2, p3));
        }
    }

    pub fn length(&self) -> f32 {
        self.path.windows(2).map(|w| (w[1] - w[0]).length()).sum()
    }

    pub fn sample_points(&self, sample_distance: f32) -> Vec<Vec3> {
        let mut points = Vec::new();
        for window in self.path.windows(2) {
            let segment_length = (window[1] - window[0]).length();
            if segment_length > 0.0 {
                let samples = (segment_length / sample_distance).ceil() as usize;
                for i in 1..=samples {
                    let t = i as f32 / samples as f32;
                    points.push(window[0] + (window[1] - window[0]) * t);
                }
            }
        }
        points
    }

    pub fn width_at(&self, _t: f32) -> f32 { self.width }
}

#[derive(Clone, Debug)]
pub struct Intersection {
    pub position: Vec3,
    pub connected_roads: Vec<usize>,
}

impl Intersection {
    pub fn new(position: Vec3) -> Self {
        Intersection { position, connected_roads: Vec::new() }
    }

    pub fn connect_road(&mut self, road_id: usize) { self.connected_roads.push(road_id); }
}

#[derive(Clone, Debug)]
pub struct RoadNetwork {
    pub roads: Vec<Road>,
    pub intersections: Vec<Intersection>,
}

impl RoadNetwork {
    pub fn new() -> Self {
        RoadNetwork { roads: Vec::new(), intersections: Vec::new() }
    }

    pub fn add_road(&mut self, road: Road) -> usize {
        let id = self.roads.len();
        self.roads.push(road);
        id
    }

    pub fn add_intersection(&mut self, intersection: Intersection) -> usize {
        let id = self.intersections.len();
        self.intersections.push(intersection);
        id
    }

    pub fn total_length(&self) -> f32 { self.roads.iter().map(|r| r.length()).sum() }
    pub fn road_count(&self) -> usize { self.roads.len() }
    pub fn intersection_count(&self) -> usize { self.intersections.len() }
}

#[derive(Clone, Debug)]
pub struct RoadNetworkConfig {
    pub road_width: f32,
    pub grid_spacing: f32,
    pub seed: u32,
}

impl Default for RoadNetworkConfig {
    fn default() -> Self {
        RoadNetworkConfig { road_width: 8.0, grid_spacing: 100.0, seed: 42 }
    }
}

pub struct RoadNetworkGenerator {
    config: RoadNetworkConfig,
    rng: rand::rngs::StdRng,
}

impl RoadNetworkGenerator {
    pub fn new(config: RoadNetworkConfig) -> Self {
        let rng = rand::rngs::StdRng::seed_from_u64(config.seed as u64);
        RoadNetworkGenerator { config, rng }
    }

    pub fn generate_grid(&mut self, width: f32, height: f32) -> RoadNetwork {
        let mut network = RoadNetwork::new();
        let cols = (width / self.config.grid_spacing).ceil() as usize;
        let rows = (height / self.config.grid_spacing).ceil() as usize;

        for row in 0..rows {
            let y = row as f32 * self.config.grid_spacing;
            let mut road = Road::new(self.config.road_width);
            for col in 0..cols {
                let x = col as f32 * self.config.grid_spacing;
                let z = y + self.rng.gen_range(-2.0..2.0);
                road.add_point(Vec3::new(x, 0.0, z));
            }
            road.generate_spline();
            network.add_road(road);
        }

        for col in 0..cols {
            let x = col as f32 * self.config.grid_spacing;
            let mut road = Road::new(self.config.road_width);
            for row in 0..rows {
                let y = row as f32 * self.config.grid_spacing;
                let z = x + self.rng.gen_range(-2.0..2.0);
                road.add_point(Vec3::new(z, 0.0, y));
            }
            road.generate_spline();
            network.add_road(road);
        }

        for row in 0..rows {
            for col in 0..cols {
                let pos = Vec3::new(
                    col as f32 * self.config.grid_spacing,
                    0.0,
                    row as f32 * self.config.grid_spacing,
                );
                let mut intersection = Intersection::new(pos);
                intersection.connect_road(row * cols + col);
                intersection.connect_road(cols * rows + col * rows + row);
                network.add_intersection(intersection);
            }
        }

        network
    }

    pub fn generate_organic(&mut self, width: f32, height: f32, road_count: usize) -> RoadNetwork {
        let mut network = RoadNetwork::new();
        for _ in 0..road_count {
            let mut road = Road::new(self.config.road_width);
            let start = Vec3::new(
                self.rng.gen_range(0.0..width),
                0.0,
                self.rng.gen_range(0.0..height),
            );
            let mut current = start;
            road.add_point(current);
            for _ in 0..20 {
                let angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
                let distance = self.rng.gen_range(5.0..20.0);
                let next = Vec3::new(
                    (current.x + distance * angle.cos()).clamp(0.0, width),
                    0.0,
                    (current.z + distance * angle.sin()).clamp(0.0, height),
                );
                road.add_point(next);
                current = next;
            }
            road.generate_spline();
            network.add_road(road);
        }
        network
    }
}

#[derive(Clone, Debug)]
pub struct TerrainDeformation {
    pub falloff_distance: f32,
    pub deformation_amount: f32,
}

impl Default for TerrainDeformation {
    fn default() -> Self {
        TerrainDeformation { falloff_distance: 15.0, deformation_amount: 2.0 }
    }
}

pub fn apply_road_deformation(
    heightmap: &mut [f32],
    width: usize,
    height: usize,
    road_network: &RoadNetwork,
    deformation: &TerrainDeformation,
) {
    for road in &road_network.roads {
        for point in road.sample_points(1.0) {
            let px = point.x.clamp(0.0, (width - 1) as f32) as usize;
            let pz = point.z.clamp(0.0, (height - 1) as f32) as usize;
            if px < width && pz < height {
                for dy in -(deformation.falloff_distance as i32)..=(deformation.falloff_distance as i32) {
                    for dx in -(deformation.falloff_distance as i32)..=(deformation.falloff_distance as i32) {
                        let ny = (pz as i32 + dy) as usize;
                        let nx = (px as i32 + dx) as usize;
                        if nx < width && ny < height {
                            let dist = ((dx * dx + dy * dy) as f32).sqrt();
                            let falloff = (1.0 - dist / deformation.falloff_distance).max(0.0);
                            let idx = ny * width + nx;
                            if idx < heightmap.len() {
                                heightmap[idx] -= deformation.deformation_amount * falloff;
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spline_segment_creation() {
        let seg = SplineSegment::new(Vec3::ZERO, Vec3::ONE, Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0));
        assert_eq!(seg.p0, Vec3::ZERO);
        assert_eq!(seg.p1, Vec3::ONE);
    }

    #[test]
    fn test_spline_evaluate() {
        let seg = SplineSegment::new(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0));
        let mid = seg.evaluate(0.5);
        assert!(mid.x > 0.0 && mid.x < 3.0);
    }

    #[test]
    fn test_road_creation() {
        let road = Road::new(8.0);
        assert_eq!(road.width, 8.0);
        assert_eq!(road.path.len(), 0);
    }

    #[test]
    fn test_road_add_point() {
        let mut road = Road::new(8.0);
        road.add_point(Vec3::ZERO);
        road.add_point(Vec3::new(10.0, 0.0, 0.0));
        assert_eq!(road.path.len(), 2);
    }

    #[test]
    fn test_road_generate_spline() {
        let mut road = Road::new(8.0);
        road.add_point(Vec3::ZERO);
        road.add_point(Vec3::new(10.0, 0.0, 0.0));
        road.add_point(Vec3::new(20.0, 0.0, 0.0));
        road.generate_spline();
        assert!(road.segments.len() > 0);
    }

    #[test]
    fn test_road_length() {
        let mut road = Road::new(8.0);
        road.add_point(Vec3::ZERO);
        road.add_point(Vec3::new(10.0, 0.0, 0.0));
        road.add_point(Vec3::new(20.0, 0.0, 0.0));
        let length = road.length();
        assert!(length > 0.0);
    }

    #[test]
    fn test_road_sample_points() {
        let mut road = Road::new(8.0);
        road.add_point(Vec3::ZERO);
        road.add_point(Vec3::new(100.0, 0.0, 0.0));
        let samples = road.sample_points(10.0);
        assert!(samples.len() > 0);
    }

    #[test]
    fn test_intersection_creation() {
        let inter = Intersection::new(Vec3::new(50.0, 0.0, 50.0));
        assert_eq!(inter.position, Vec3::new(50.0, 0.0, 50.0));
        assert_eq!(inter.connected_roads.len(), 0);
    }

    #[test]
    fn test_intersection_connect_road() {
        let mut inter = Intersection::new(Vec3::ZERO);
        inter.connect_road(0);
        inter.connect_road(1);
        assert_eq!(inter.connected_roads.len(), 2);
    }

    #[test]
    fn test_road_network_creation() {
        let network = RoadNetwork::new();
        assert_eq!(network.road_count(), 0);
        assert_eq!(network.intersection_count(), 0);
    }

    #[test]
    fn test_road_network_add_road() {
        let mut network = RoadNetwork::new();
        let road = Road::new(8.0);
        let id = network.add_road(road);
        assert_eq!(id, 0);
        assert_eq!(network.road_count(), 1);
    }

    #[test]
    fn test_road_network_add_intersection() {
        let mut network = RoadNetwork::new();
        let inter = Intersection::new(Vec3::ZERO);
        let id = network.add_intersection(inter);
        assert_eq!(id, 0);
        assert_eq!(network.intersection_count(), 1);
    }

    #[test]
    fn test_road_network_generator_creation() {
        let config = RoadNetworkConfig::default();
        let gen = RoadNetworkGenerator::new(config);
    }

    #[test]
    fn test_generate_grid_network() {
        let config = RoadNetworkConfig { seed: 123, grid_spacing: 50.0, ..Default::default() };
        let mut gen = RoadNetworkGenerator::new(config);
        let network = gen.generate_grid(200.0, 200.0);
        assert!(network.road_count() > 0);
        assert!(network.intersection_count() > 0);
    }

    #[test]
    fn test_generate_organic_network() {
        let config = RoadNetworkConfig { seed: 456, ..Default::default() };
        let mut gen = RoadNetworkGenerator::new(config);
        let network = gen.generate_organic(200.0, 200.0, 5);
        assert_eq!(network.road_count(), 5);
    }

    #[test]
    fn test_road_network_total_length() {
        let mut network = RoadNetwork::new();
        let mut road = Road::new(8.0);
        road.add_point(Vec3::ZERO);
        road.add_point(Vec3::new(50.0, 0.0, 0.0));
        network.add_road(road);
        assert!(network.total_length() > 0.0);
    }

    #[test]
    fn test_terrain_deformation_default() {
        let deform = TerrainDeformation::default();
        assert_eq!(deform.falloff_distance, 15.0);
    }

    #[test]
    fn test_apply_road_deformation() {
        let mut heightmap = vec![100.0; 100 * 100];
        let mut network = RoadNetwork::new();
        let mut road = Road::new(8.0);
        road.add_point(Vec3::new(50.0, 0.0, 25.0));
        road.add_point(Vec3::new(50.0, 0.0, 75.0));
        network.add_road(road);
        apply_road_deformation(&mut heightmap, 100, 100, &network, &TerrainDeformation::default());
        let after_sum: f32 = heightmap.iter().sum();
        assert!(after_sum < 100.0 * 100.0 * 100.0);
    }

    #[test]
    fn test_road_deterministic_grid() {
        let config = RoadNetworkConfig { seed: 789, grid_spacing: 50.0, ..Default::default() };
        let mut gen1 = RoadNetworkGenerator::new(config.clone());
        let net1 = gen1.generate_grid(200.0, 200.0);
        let mut gen2 = RoadNetworkGenerator::new(config);
        let net2 = gen2.generate_grid(200.0, 200.0);
        assert_eq!(net1.road_count(), net2.road_count());
        assert_eq!(net1.intersection_count(), net2.intersection_count());
    }

    #[test]
    fn test_road_width_variation() {
        let road = Road::new(8.5);
        assert_eq!(road.width_at(0.0), 8.5);
        assert_eq!(road.width_at(0.5), 8.5);
    }
}
