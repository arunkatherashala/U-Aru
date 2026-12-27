//! Procedural tree generation using L-systems.
//! Features: L-system based growth, branch angle/length parameters, leaf placement, wood materials
use glam::Vec3;
use rand::Rng;

#[derive(Clone, Debug)]
pub struct LSystem {
    pub axiom: String,
    pub rules: std::collections::HashMap<char, String>,
    pub iterations: usize,
}

impl Default for LSystem {
    fn default() -> Self {
        let mut rules = std::collections::HashMap::new();
        rules.insert('X', "F[+X][-X]FX".to_string());
        rules.insert('F', "FF".to_string());
        LSystem { axiom: "X".to_string(), rules, iterations: 5 }
    }
}

impl LSystem {
    pub fn expand(&self) -> String {
        let mut current = self.axiom.clone();
        for _ in 0..self.iterations {
            let mut next = String::new();
            for ch in current.chars() {
                if let Some(rule) = self.rules.get(&ch) {
                    next.push_str(rule);
                } else {
                    next.push(ch);
                }
            }
            current = next;
        }
        current
    }
}

#[derive(Clone, Debug)]
pub struct TreeConfig {
    pub base_length: f32,
    pub base_angle: f32,
    pub angle_variation: f32,
    pub length_reduction: f32,
    pub seed: u32,
    pub branch_probability: f32,
}

impl Default for TreeConfig {
    fn default() -> Self {
        TreeConfig {
            base_length: 10.0,
            base_angle: 25.0,
            angle_variation: 5.0,
            length_reduction: 0.9,
            seed: 42,
            branch_probability: 0.9,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Branch {
    pub start: Vec3,
    pub end: Vec3,
    pub radius: f32,
    pub depth: usize,
}

#[derive(Clone, Debug)]
pub struct Leaf {
    pub position: Vec3,
    pub normal: Vec3,
    pub size: f32,
}

#[derive(Clone, Debug)]
pub struct Tree {
    pub branches: Vec<Branch>,
    pub leaves: Vec<Leaf>,
    pub root: Vec3,
}

impl Tree {
    pub fn new(root: Vec3) -> Self {
        Tree { branches: Vec::new(), leaves: Vec::new(), root }
    }

    pub fn add_branch(&mut self, branch: Branch) {
        self.branches.push(branch);
    }

    pub fn add_leaf(&mut self, leaf: Leaf) {
        self.leaves.push(leaf);
    }

    pub fn leaf_count(&self) -> usize {
        self.leaves.len()
    }

    pub fn branch_count(&self) -> usize {
        self.branches.len()
    }

    pub fn max_depth(&self) -> usize {
        self.branches.iter().map(|b| b.depth).max().unwrap_or(0)
    }

    pub fn height(&self) -> f32 {
        let mut max_y = self.root.y;
        for branch in &self.branches {
            max_y = max_y.max(branch.end.y);
        }
        max_y - self.root.y
    }
}

pub struct TreeGenerator {
    config: TreeConfig,
    lsystem: LSystem,
    rng: rand::rngs::StdRng,
}

impl TreeGenerator {
    pub fn new(config: TreeConfig, lsystem: LSystem) -> Self {
        let rng = rand::rngs::StdRng::seed_from_u64(config.seed as u64);
        TreeGenerator { config, lsystem, rng }
    }

    pub fn generate(&mut self, root: Vec3) -> Tree {
        let mut tree = Tree::new(root);
        let instructions = self.lsystem.expand();
        self._generate_recursive(&instructions, root, 0, &mut tree);
        self._add_leaves(&mut tree);
        tree
    }

    fn _generate_recursive(&mut self, instructions: &str, pos: Vec3, depth: usize, tree: &mut Tree) {
        let mut stack = Vec::new();
        let mut current_pos = pos;
        let mut current_angle = 90.0;
        let mut length = self.config.base_length * self.config.length_reduction.powi(depth as i32);
        let angle = self.config.base_angle + self.rng.gen_range(-self.config.angle_variation..self.config.angle_variation);

        for ch in instructions.chars() {
            match ch {
                'F' => {
                    let rad = current_angle.to_radians();
                    let direction = Vec3::new(rad.cos(), rad.sin(), 0.0);
                    let new_pos = current_pos + direction * length;
                    if self.rng.gen::<f32>() < self.config.branch_probability {
                        let radius = 0.5 * self.config.length_reduction.powi(depth as i32);
                        tree.add_branch(Branch { start: current_pos, end: new_pos, radius, depth });
                    }
                    current_pos = new_pos;
                    length *= self.config.length_reduction;
                }
                '+' => { current_angle -= angle; }
                '-' => { current_angle += angle; }
                '[' => { stack.push((current_pos, current_angle, length, depth)); }
                ']' => { if let Some((pos, ang, len, d)) = stack.pop() {
                    current_pos = pos; current_angle = ang; length = len;
                }}
                _ => {}
            }
        }
    }

    fn _add_leaves(&mut self, tree: &mut Tree) {
        for branch in &tree.branches {
            if branch.depth >= tree.max_depth().saturating_sub(2) {
                let leaf_count = (3.0 + self.rng.gen::<f32>() * 2.0) as usize;
                for _ in 0..leaf_count {
                    let offset = Vec3::new(self.rng.gen_range(-2.0..2.0), self.rng.gen_range(-1.0..2.0), self.rng.gen_range(-2.0..2.0));
                    let pos = branch.end + offset;
                    let normal = (pos - branch.end).normalize();
                    tree.add_leaf(Leaf { position: pos, normal, size: 0.5 + self.rng.gen::<f32>() * 0.5 });
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct WoodMaterial {
    pub color: Vec3,
    pub roughness: f32,
    pub metallic: f32,
}

impl Default for WoodMaterial {
    fn default() -> Self {
        WoodMaterial {
            color: Vec3::new(0.4, 0.3, 0.2),
            roughness: 0.6,
            metallic: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lsystem_default() {
        let lsys = LSystem::default();
        assert_eq!(lsys.axiom, "X");
        assert!(lsys.rules.contains_key(&'X'));
    }

    #[test]
    fn test_lsystem_expand() {
        let mut rules = std::collections::HashMap::new();
        rules.insert('A', "B".to_string());
        let lsys = LSystem { axiom: "A".to_string(), rules, iterations: 1 };
        let result = lsys.expand();
        assert_eq!(result, "B");
    }

    #[test]
    fn test_lsystem_multiple_iterations() {
        let mut rules = std::collections::HashMap::new();
        rules.insert('A', "AA".to_string());
        let lsys = LSystem { axiom: "A".to_string(), rules, iterations: 3 };
        let result = lsys.expand();
        assert_eq!(result, "AAAAAAAA");
    }

    #[test]
    fn test_tree_config_default() {
        let config = TreeConfig::default();
        assert_eq!(config.base_length, 10.0);
        assert_eq!(config.base_angle, 25.0);
    }

    #[test]
    fn test_tree_creation() {
        let root = Vec3::new(0.0, 0.0, 0.0);
        let tree = Tree::new(root);
        assert_eq!(tree.root, root);
        assert_eq!(tree.branches.len(), 0);
        assert_eq!(tree.leaves.len(), 0);
    }

    #[test]
    fn test_tree_add_branch() {
        let mut tree = Tree::new(Vec3::ZERO);
        let branch = Branch { start: Vec3::ZERO, end: Vec3::new(1.0, 2.0, 0.0), radius: 0.5, depth: 0 };
        tree.add_branch(branch);
        assert_eq!(tree.branches.len(), 1);
    }

    #[test]
    fn test_tree_add_leaf() {
        let mut tree = Tree::new(Vec3::ZERO);
        let leaf = Leaf { position: Vec3::new(1.0, 1.0, 0.0), normal: Vec3::Y, size: 0.5 };
        tree.add_leaf(leaf);
        assert_eq!(tree.leaf_count(), 1);
    }

    #[test]
    fn test_tree_height_calculation() {
        let mut tree = Tree::new(Vec3::new(0.0, 0.0, 0.0));
        tree.add_branch(Branch { start: Vec3::ZERO, end: Vec3::new(0.0, 10.0, 0.0), radius: 0.5, depth: 0 });
        assert_eq!(tree.height(), 10.0);
    }

    #[test]
    fn test_tree_max_depth() {
        let mut tree = Tree::new(Vec3::ZERO);
        tree.add_branch(Branch { start: Vec3::ZERO, end: Vec3::new(1.0, 1.0, 0.0), radius: 0.5, depth: 0 });
        tree.add_branch(Branch { start: Vec3::new(1.0, 1.0, 0.0), end: Vec3::new(2.0, 2.0, 0.0), radius: 0.3, depth: 2 });
        assert_eq!(tree.max_depth(), 2);
    }

    #[test]
    fn test_tree_generator_creation() {
        let config = TreeConfig::default();
        let lsys = LSystem::default();
        let gen = TreeGenerator::new(config, lsys);
        assert_eq!(gen.config.seed, 42);
    }

    #[test]
    fn test_tree_generation() {
        let config = TreeConfig { seed: 123, ..Default::default() };
        let lsys = LSystem { iterations: 2, ..Default::default() };
        let mut gen = TreeGenerator::new(config, lsys);
        let tree = gen.generate(Vec3::ZERO);
        assert!(tree.branches.len() > 0);
    }

    #[test]
    fn test_tree_deterministic() {
        let config = TreeConfig { seed: 999, ..Default::default() };
        let lsys = LSystem { iterations: 3, ..Default::default() };
        let mut gen1 = TreeGenerator::new(config.clone(), lsys.clone());
        let mut gen2 = TreeGenerator::new(config, lsys);
        let tree1 = gen1.generate(Vec3::ZERO);
        let tree2 = gen2.generate(Vec3::ZERO);
        assert_eq!(tree1.branches.len(), tree2.branches.len());
        for i in 0..tree1.branches.len() {
            assert_eq!(tree1.branches[i].start, tree2.branches[i].start);
            assert_eq!(tree1.branches[i].end, tree2.branches[i].end);
        }
    }

    #[test]
    fn test_tree_has_leaves() {
        let config = TreeConfig { seed: 456, ..Default::default() };
        let lsys = LSystem { iterations: 3, ..Default::default() };
        let mut gen = TreeGenerator::new(config, lsys);
        let tree = gen.generate(Vec3::ZERO);
        assert!(tree.leaves.len() > 0);
    }

    #[test]
    fn test_tree_leaf_properties() {
        let config = TreeConfig::default();
        let lsys = LSystem::default();
        let mut gen = TreeGenerator::new(config, lsys);
        let tree = gen.generate(Vec3::ZERO);
        for leaf in &tree.leaves {
            assert!(leaf.size > 0.0);
            assert!((leaf.normal.length() - 1.0).abs() < 0.01);
        }
    }

    #[test]
    fn test_wood_material_default() {
        let mat = WoodMaterial::default();
        assert_eq!(mat.roughness, 0.6);
        assert_eq!(mat.metallic, 0.0);
    }

    #[test]
    fn test_tree_different_seeds() {
        let mut config1 = TreeConfig::default();
        let mut config2 = TreeConfig::default();
        config1.seed = 111;
        config2.seed = 222;
        let lsys = LSystem::default();
        let mut gen1 = TreeGenerator::new(config1, lsys.clone());
        let mut gen2 = TreeGenerator::new(config2, lsys);
        let tree1 = gen1.generate(Vec3::ZERO);
        let tree2 = gen2.generate(Vec3::ZERO);
        let different = tree1.branches.len() != tree2.branches.len()
            || tree1.branches[0].end != tree2.branches[0].end;
        assert!(different);
    }

    #[test]
    fn test_tree_branch_count() {
        let config = TreeConfig { seed: 777, ..Default::default() };
        let lsys = LSystem { iterations: 4, ..Default::default() };
        let mut gen = TreeGenerator::new(config, lsys);
        let tree = gen.generate(Vec3::ZERO);
        assert_eq!(tree.branch_count(), tree.branches.len());
    }

    #[test]
    fn test_tree_root_location() {
        let root = Vec3::new(5.0, 10.0, 3.0);
        let config = TreeConfig::default();
        let lsys = LSystem::default();
        let mut gen = TreeGenerator::new(config, lsys);
        let tree = gen.generate(root);
        assert_eq!(tree.root, root);
    }
}
