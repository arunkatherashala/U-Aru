//! Procedural tree generation using L-system algorithms.
//!
//! Generates realistic trees with branching patterns, leaf distribution,
//! and performance-optimized LOD systems for real-time rendering.

use crate::{Random, Seed, Vec3};

/// A branch segment in the tree structure
#[derive(Debug, Clone)]
pub struct Branch {
    pub start: Vec3,
    pub end: Vec3,
    pub radius: f32,
    pub depth: u32,
}

/// A complete tree with branches and leaves
#[derive(Debug, Clone)]
pub struct Tree {
    pub position: Vec3,
    pub branches: Vec<Branch>,
    pub leaf_count: u32,
    pub height: f32,
    pub seed: Seed,
}

impl Tree {
    pub fn generate(position: Vec3, seed: Seed) -> Self {
        let mut tree = Tree {
            position,
            branches: Vec::new(),
            leaf_count: 0,
            height: 0.0,
            seed,
        };

        tree.grow_lsystem();
        tree
    }

    fn grow_lsystem(&mut self) {
        let mut rng = Random::new(self.seed, 0);

        // Start axiom: a single trunk
        let trunk_height = 20.0 + rng.next_f32() * 10.0;
        let trunk_end = Vec3::new(
            self.position.x,
            self.position.y,
            self.position.z + trunk_height,
        );

        let root_branch = Branch {
            start: self.position,
            end: trunk_end,
            radius: 1.5,
            depth: 0,
        };

        self.branches.push(root_branch.clone());
        self.height = trunk_height;

        // Recursively generate branches
        self.generate_branches(trunk_end, 0, 1.5, &mut rng);
    }

    fn generate_branches(&mut self, start: Vec3, depth: u32, radius: f32, rng: &mut Random) {
        if depth >= 8 {
            // Reached max depth, place leaves
            self.leaf_count += (100 * (8 - depth) as u32).max(10);
            return;
        }

        // Branch angle (increases with depth)
        let angle_variation = 20.0 + (depth as f32 * 5.0);
        let angle1 = 25.0 + (rng.next_f32() * angle_variation - angle_variation / 2.0);
        let angle2 = -25.0 + (rng.next_f32() * angle_variation - angle_variation / 2.0);

        let branch_length = 15.0 * (1.0 - depth as f32 * 0.1).max(0.3);
        let new_radius = radius * 0.7;

        // First branch
        let angle1_rad = angle1.to_radians();
        let dir1 = Vec3::new(
            angle1_rad.sin(),
            angle1_rad.cos() * 0.3,
            angle1_rad.cos() * 0.9,
        );
        let end1 = Vec3::new(
            start.x + dir1.x * branch_length,
            start.y + dir1.y * branch_length,
            start.z + dir1.z * branch_length,
        );

        self.branches.push(Branch {
            start,
            end: end1,
            radius: new_radius,
            depth: depth + 1,
        });

        // Second branch
        let angle2_rad = angle2.to_radians();
        let dir2 = Vec3::new(
            angle2_rad.sin(),
            angle2_rad.cos() * 0.3,
            angle2_rad.cos() * 0.9,
        );
        let end2 = Vec3::new(
            start.x + dir2.x * branch_length,
            start.y + dir2.y * branch_length,
            start.z + dir2.z * branch_length,
        );

        self.branches.push(Branch {
            start,
            end: end2,
            radius: new_radius,
            depth: depth + 1,
        });

        // Recursively continue
        self.generate_branches(end1, depth + 1, new_radius, rng);
        self.generate_branches(end2, depth + 1, new_radius, rng);
    }

    pub fn get_lod(&self, distance: f32) -> usize {
        if distance < 100.0 {
            0 // Full detail
        } else if distance < 500.0 {
            1 // Medium detail
        } else {
            2 // Low detail (billboard)
        }
    }

    pub fn get_lod_branch_count(&self, lod: usize) -> usize {
        match lod {
            0 => self.branches.len(),
            1 => (self.branches.len() * 2 / 3).max(1),
            _ => (self.branches.len() / 2).max(1),
        }
    }

    pub fn get_lod_leaf_count(&self, lod: usize) -> u32 {
        match lod {
            0 => self.leaf_count,
            1 => (self.leaf_count * 2 / 3).max(10),
            _ => (self.leaf_count / 3).max(5),
        }
    }
}

pub fn generate_forest(trees_count: usize, seed: Seed) -> Vec<Tree> {
    let mut rng = Random::new(seed, 1);
    let mut trees = Vec::new();

    for i in 0..trees_count {
        let x = rng.next_f32() * 1000.0;
        let y = rng.next_f32() * 1000.0;
        let z = rng.next_f32() * 50.0;
        let pos = Vec3::new(x, y, z);

        let tree_seed = Seed::new(seed.0.wrapping_add(i as u32));
        trees.push(Tree::generate(pos, tree_seed));
    }

    trees
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tree_generation() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));
        assert!(!tree.branches.is_empty());
        assert!(tree.leaf_count > 0);
    }

    #[test]
    fn test_tree_height() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));
        assert!(tree.height > 10.0);
        assert!(tree.height < 50.0);
    }

    #[test]
    fn test_tree_branches_valid() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));

        for branch in &tree.branches {
            assert!(branch.radius > 0.0);
            assert!(branch.depth <= 8);
            assert_ne!(branch.start, branch.end);
        }
    }

    #[test]
    fn test_tree_deterministic() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let seed = Seed::new(42);
        let tree1 = Tree::generate(pos, seed);
        let tree2 = Tree::generate(pos, seed);

        assert_eq!(tree1.branches.len(), tree2.branches.len());
        assert_eq!(tree1.leaf_count, tree2.leaf_count);
    }

    #[test]
    fn test_tree_different_seeds() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree1 = Tree::generate(pos, Seed::new(42));
        let tree2 = Tree::generate(pos, Seed::new(43));

        assert_ne!(tree1.branches.len(), tree2.branches.len());
    }

    #[test]
    fn test_tree_lod_full() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));

        let lod = tree.get_lod(50.0);
        assert_eq!(lod, 0);

        let branch_count = tree.get_lod_branch_count(lod);
        assert_eq!(branch_count, tree.branches.len());
    }

    #[test]
    fn test_tree_lod_medium() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));

        let lod = tree.get_lod(300.0);
        assert_eq!(lod, 1);

        let branch_count = tree.get_lod_branch_count(lod);
        assert!(branch_count < tree.branches.len());
        assert!(branch_count > tree.branches.len() / 2);
    }

    #[test]
    fn test_tree_lod_low() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));

        let lod = tree.get_lod(1000.0);
        assert_eq!(lod, 2);

        let branch_count = tree.get_lod_branch_count(lod);
        assert!(branch_count <= tree.branches.len() / 2);
    }

    #[test]
    fn test_tree_lod_leaf_count() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));

        let lod0_leaves = tree.get_lod_leaf_count(0);
        let lod1_leaves = tree.get_lod_leaf_count(1);
        let lod2_leaves = tree.get_lod_leaf_count(2);

        assert_eq!(lod0_leaves, tree.leaf_count);
        assert!(lod1_leaves <= tree.leaf_count);
        assert!(lod2_leaves <= lod1_leaves);
    }

    #[test]
    fn test_forest_generation() {
        let forest = generate_forest(100, Seed::new(42));
        assert_eq!(forest.len(), 100);
    }

    #[test]
    fn test_forest_unique_positions() {
        let forest = generate_forest(50, Seed::new(42));

        for (i, tree1) in forest.iter().enumerate() {
            for tree2 in forest.iter().skip(i + 1) {
                assert_ne!(tree1.position.x, tree2.position.x);
            }
        }
    }

    #[test]
    fn test_forest_deterministic() {
        let seed = Seed::new(42);
        let forest1 = generate_forest(50, seed);
        let forest2 = generate_forest(50, seed);

        assert_eq!(forest1.len(), forest2.len());
        for (tree1, tree2) in forest1.iter().zip(forest2.iter()) {
            assert_eq!(tree1.position.x, tree2.position.x);
            assert_eq!(tree1.position.y, tree2.position.y);
        }
    }

    #[test]
    fn test_forest_in_bounds() {
        let forest = generate_forest(100, Seed::new(42));

        for tree in &forest {
            assert!(tree.position.x >= 0.0 && tree.position.x <= 1000.0);
            assert!(tree.position.y >= 0.0 && tree.position.y <= 1000.0);
        }
    }

    #[test]
    fn test_tree_branch_hierarchy() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));

        // Count branches by depth
        let mut depth_counts = vec![0; 9];
        for branch in &tree.branches {
            depth_counts[branch.depth as usize] += 1;
        }

        // Depth 0 should have exactly 1 (trunk)
        assert_eq!(depth_counts[0], 1);

        // Higher depths should have fewer branches (roughly)
        assert!(depth_counts[1] > 0);
        assert!(depth_counts[7] <= depth_counts[1]);
    }

    #[test]
    fn test_tree_radius_decreases() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));

        for branch in &tree.branches {
            if branch.depth > 0 {
                assert!(branch.radius < 1.5);
            }
        }
    }

    #[test]
    fn test_tree_large_forest() {
        let forest = generate_forest(1000, Seed::new(42));
        assert_eq!(forest.len(), 1000);

        let total_leaves: u32 = forest.iter().map(|t| t.leaf_count).sum();
        assert!(total_leaves > 10000);
    }

    #[test]
    fn test_tree_lod_distance_transitions() {
        let pos = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::generate(pos, Seed::new(42));

        assert_eq!(tree.get_lod(50.0), 0);
        assert_eq!(tree.get_lod(100.0), 0);
        assert_eq!(tree.get_lod(200.0), 1);
        assert_eq!(tree.get_lod(400.0), 1);
        assert_eq!(tree.get_lod(1000.0), 2);
    }
}
