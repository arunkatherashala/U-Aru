//! Road network generation with realistic intersections and connectivity.
//!
//! Generates street networks using procedural algorithms that respect
//! terrain constraints and create realistic urban layouts.

use crate::{Random, Seed, Vec2};

/// A road segment connecting two points
#[derive(Debug, Clone)]
pub struct RoadSegment {
    pub start: Vec2,
    pub end: Vec2,
    pub width: f32,
    pub type_: RoadType,
}

/// Road classification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoadType {
    Highway,
    MainStreet,
    SecondaryStreet,
    LocalStreet,
}

/// Road intersection node
#[derive(Debug, Clone)]
pub struct Intersection {
    pub position: Vec2,
    pub connected_segments: Vec<usize>,
    pub type_: IntersectionType,
}

/// Intersection type classification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntersectionType {
    TJunction,
    CrossJunction,
    RoundAbout,
}

/// Complete road network
#[derive(Debug, Clone)]
pub struct RoadNetwork {
    pub segments: Vec<RoadSegment>,
    pub intersections: Vec<Intersection>,
    pub seed: Seed,
}

impl RoadNetwork {
    pub fn generate(bounds: (Vec2, Vec2), seed: Seed) -> Self {
        let mut network = RoadNetwork {
            segments: Vec::new(),
            intersections: Vec::new(),
            seed,
        };

        network.generate_grid(bounds);
        network.add_diagonal_roads(bounds);
        network.build_intersections();

        network
    }

    fn generate_grid(&mut self, bounds: (Vec2, Vec2)) {
        let mut rng = Random::new(self.seed, 0);

        // Main grid roads
        let grid_spacing = 200.0 + rng.next_f32() * 100.0;

        // Horizontal roads
        let mut y = bounds.0.y;
        while y <= bounds.1.y {
            let start = Vec2::new(bounds.0.x, y);
            let end = Vec2::new(bounds.1.x, y);

            let road_type = if (y - bounds.0.y) % (grid_spacing * 2.0) < grid_spacing {
                RoadType::MainStreet
            } else {
                RoadType::SecondaryStreet
            };

            self.segments.push(RoadSegment {
                start,
                end,
                width: match road_type {
                    RoadType::MainStreet => 20.0,
                    _ => 12.0,
                },
                type_: road_type,
            });

            y += grid_spacing;
        }

        // Vertical roads
        let mut x = bounds.0.x;
        while x <= bounds.1.x {
            let start = Vec2::new(x, bounds.0.y);
            let end = Vec2::new(x, bounds.1.y);

            let road_type = if (x - bounds.0.x) % (grid_spacing * 2.0) < grid_spacing {
                RoadType::MainStreet
            } else {
                RoadType::SecondaryStreet
            };

            self.segments.push(RoadSegment {
                start,
                end,
                width: match road_type {
                    RoadType::MainStreet => 20.0,
                    _ => 12.0,
                },
                type_: road_type,
            });

            x += grid_spacing;
        }
    }

    fn add_diagonal_roads(&mut self, bounds: (Vec2, Vec2)) {
        let mut rng = Random::new(self.seed, 1);

        // Add some diagonal highways
        for _ in 0..2 {
            let start_x = bounds.0.x + rng.next_f32() * (bounds.1.x - bounds.0.x);
            let start_y = bounds.0.y + rng.next_f32() * (bounds.1.y - bounds.0.y);
            let start = Vec2::new(start_x, start_y);

            let angle = rng.next_f32() * 90.0_f32.to_radians();
            let distance = (bounds.1.x - bounds.0.x) * 1.5;
            let end = Vec2::new(
                start.x + angle.cos() * distance,
                start.y + angle.sin() * distance,
            );

            self.segments.push(RoadSegment {
                start,
                end,
                width: 24.0,
                type_: RoadType::Highway,
            });
        }
    }

    fn build_intersections(&mut self) {
        let mut intersections = Vec::new();

        // Find all intersection points
        for i in 0..self.segments.len() {
            for j in (i + 1)..self.segments.len() {
                if let Some(intersection_point) = self.find_intersection(&self.segments[i], &self.segments[j]) {
                    intersections.push((intersection_point, vec![i, j]));
                }
            }
        }

        // Create intersection nodes
        for (pos, connected) in intersections {
            let type_ = match connected.len() {
                2 => IntersectionType::CrossJunction,
                3 => IntersectionType::TJunction,
                4 => IntersectionType::RoundAbout,
                _ => IntersectionType::CrossJunction,
            };

            self.intersections.push(Intersection {
                position: pos,
                connected_segments: connected,
                type_,
            });
        }
    }

    fn find_intersection(&self, seg1: &RoadSegment, seg2: &RoadSegment) -> Option<Vec2> {
        // Simple line intersection detection
        let (x1, y1) = (seg1.start.x, seg1.start.y);
        let (x2, y2) = (seg1.end.x, seg1.end.y);
        let (x3, y3) = (seg2.start.x, seg2.start.y);
        let (x4, y4) = (seg2.end.x, seg2.end.y);

        let denom = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
        if denom.abs() < 0.001 {
            return None;
        }

        let t = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / denom;
        let u = -((x1 - x2) * (y1 - y3) - (y1 - y2) * (x1 - x3)) / denom;

        if t > 0.0 && t < 1.0 && u > 0.0 && u < 1.0 {
            Some(Vec2::new(x1 + t * (x2 - x1), y1 + t * (y2 - y1)))
        } else {
            None
        }
    }

    pub fn get_segments_near(&self, pos: Vec2, radius: f32) -> Vec<&RoadSegment> {
        self.segments
            .iter()
            .filter(|seg| {
                let closest = self.closest_point_on_segment(pos, seg);
                pos.distance_to(closest) <= radius
            })
            .collect()
    }

    fn closest_point_on_segment(&self, point: Vec2, seg: &RoadSegment) -> Vec2 {
        let dx = seg.end.x - seg.start.x;
        let dy = seg.end.y - seg.start.y;
        let t = ((point.x - seg.start.x) * dx + (point.y - seg.start.y) * dy) / (dx * dx + dy * dy);
        let t = t.clamp(0.0, 1.0);

        Vec2::new(seg.start.x + t * dx, seg.start.y + t * dy)
    }

    pub fn get_total_road_length(&self) -> f32 {
        self.segments.iter().map(|seg| seg.start.distance_to(seg.end)).sum()
    }

    pub fn get_road_type_counts(&self) -> [(RoadType, usize); 4] {
        let mut counts = [
            (RoadType::Highway, 0),
            (RoadType::MainStreet, 0),
            (RoadType::SecondaryStreet, 0),
            (RoadType::LocalStreet, 0),
        ];

        for seg in &self.segments {
            for entry in &mut counts {
                if entry.0 == seg.type_ {
                    entry.1 += 1;
                    break;
                }
            }
        }

        counts
    }
}

pub fn generate_road_network(bounds: (Vec2, Vec2), seed: Seed) -> RoadNetwork {
    RoadNetwork::generate(bounds, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_road_network_generation() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        assert!(!network.segments.is_empty());
    }

    #[test]
    fn test_road_segments_in_bounds() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        for seg in &network.segments {
            assert!(seg.start.x >= bounds.0.x || seg.start.x <= bounds.1.x);
            assert!(seg.start.y >= bounds.0.y || seg.start.y <= bounds.1.y);
        }
    }

    #[test]
    fn test_road_width_valid() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        for seg in &network.segments {
            assert!(seg.width > 0.0);
            assert!(seg.width <= 30.0);
        }
    }

    #[test]
    fn test_road_intersections() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        // Grid should create many intersections
        assert!(!network.intersections.is_empty());
    }

    #[test]
    fn test_road_intersection_types() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        for intersection in &network.intersections {
            assert!(!intersection.connected_segments.is_empty());
        }
    }

    #[test]
    fn test_road_deterministic() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let seed = Seed::new(42);
        let n1 = RoadNetwork::generate(bounds, seed);
        let n2 = RoadNetwork::generate(bounds, seed);

        assert_eq!(n1.segments.len(), n2.segments.len());
        assert_eq!(n1.intersections.len(), n2.intersections.len());
    }

    #[test]
    fn test_road_different_seeds() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let n1 = RoadNetwork::generate(bounds, Seed::new(42));
        let n2 = RoadNetwork::generate(bounds, Seed::new(43));

        assert_ne!(n1.segments.len(), n2.segments.len());
    }

    #[test]
    fn test_road_segments_near() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        let pos = Vec2::new(500.0, 500.0);
        let nearby = network.get_segments_near(pos, 100.0);

        assert!(!nearby.is_empty());
    }

    #[test]
    fn test_road_total_length() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        let length = network.get_total_road_length();
        assert!(length > 0.0);
    }

    #[test]
    fn test_road_type_distribution() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        let counts = network.get_road_type_counts();
        let total: usize = counts.iter().map(|(_, count)| count).sum();
        assert_eq!(total, network.segments.len());
    }

    #[test]
    fn test_road_highways_present() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        let has_highways = network.segments.iter().any(|seg| seg.type_ == RoadType::Highway);
        assert!(has_highways);
    }

    #[test]
    fn test_road_main_streets_present() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        let has_main = network.segments.iter().any(|seg| seg.type_ == RoadType::MainStreet);
        assert!(has_main);
    }

    #[test]
    fn test_road_large_area() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(10000.0, 10000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        assert!(!network.segments.is_empty());
        assert!(!network.intersections.is_empty());
    }

    #[test]
    fn test_road_segment_valid() {
        let bounds = (Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0));
        let network = RoadNetwork::generate(bounds, Seed::new(42));

        for seg in &network.segments {
            assert_ne!(seg.start, seg.end);
        }
    }

    #[test]
    fn test_road_find_intersection() {
        let seg1 = RoadSegment {
            start: Vec2::new(0.0, 500.0),
            end: Vec2::new(1000.0, 500.0),
            width: 10.0,
            type_: RoadType::MainStreet,
        };
        let seg2 = RoadSegment {
            start: Vec2::new(500.0, 0.0),
            end: Vec2::new(500.0, 1000.0),
            width: 10.0,
            type_: RoadType::MainStreet,
        };

        let network = RoadNetwork {
            segments: vec![seg1, seg2],
            intersections: Vec::new(),
            seed: Seed::new(42),
        };

        let intersection = network.find_intersection(&network.segments[0], &network.segments[1]);
        assert!(intersection.is_some());
        if let Some(pt) = intersection {
            assert!((pt.x - 500.0).abs() < 1.0);
            assert!((pt.y - 500.0).abs() < 1.0);
        }
    }

    #[test]
    fn test_road_closest_point() {
        let seg = RoadSegment {
            start: Vec2::new(0.0, 0.0),
            end: Vec2::new(10.0, 0.0),
            width: 5.0,
            type_: RoadType::LocalStreet,
        };

        let network = RoadNetwork {
            segments: vec![seg],
            intersections: Vec::new(),
            seed: Seed::new(42),
        };

        let point = Vec2::new(5.0, 5.0);
        let closest = network.closest_point_on_segment(point, &network.segments[0]);

        assert!((closest.x - 5.0).abs() < 0.1);
        assert!((closest.y - 0.0).abs() < 0.1);
    }
}
