use std::collections::HashMap;

/// Scene breakdown categories
#[derive(Clone, Debug, PartialEq)]
pub enum BreakdownCategory {
    Cast,
    Locations,
    Equipment,
    Wardrobe,
    Props,
    Special,
    Vehicles,
}

/// Individual breakdown item
#[derive(Clone, Debug)]
pub struct BreakdownItem {
    pub id: String,
    pub category: BreakdownCategory,
    pub description: String,
    pub quantity: u32,
    pub notes: String,
}

impl BreakdownItem {
    pub fn new(id: String, category: BreakdownCategory, description: String) -> Self {
        Self {
            id,
            category,
            description,
            quantity: 1,
            notes: String::new(),
        }
    }

    pub fn with_quantity(mut self, qty: u32) -> Self {
        self.quantity = qty;
        self
    }

    pub fn with_notes(mut self, notes: String) -> Self {
        self.notes = notes;
        self
    }
}

/// Scene breakdown with all extracted elements
pub struct SceneBreakdown {
    pub scene_id: String,
    pub scene_name: String,
    pub items: Vec<BreakdownItem>,
    pub metadata: HashMap<String, String>,
}

impl SceneBreakdown {
    pub fn new(scene_id: String, scene_name: String) -> Self {
        Self {
            scene_id,
            scene_name,
            items: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn add_item(&mut self, item: BreakdownItem) {
        self.items.push(item);
    }

    pub fn add_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn get_items_by_category(&self, category: BreakdownCategory) -> Vec<&BreakdownItem> {
        self.items
            .iter()
            .filter(|item| item.category == category)
            .collect()
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn total_quantity(&self) -> u32 {
        self.items.iter().map(|i| i.quantity).sum()
    }

    pub fn has_category(&self, category: &BreakdownCategory) -> bool {
        self.items.iter().any(|i| &i.category == category)
    }
}

/// Project-wide breakdown summary
pub struct ProjectBreakdown {
    pub project_name: String,
    pub scenes: HashMap<String, SceneBreakdown>,
}

impl ProjectBreakdown {
    pub fn new(project_name: String) -> Self {
        Self {
            project_name,
            scenes: HashMap::new(),
        }
    }

    pub fn add_scene(&mut self, scene: SceneBreakdown) {
        self.scenes.insert(scene.scene_id.clone(), scene);
    }

    pub fn get_scene(&self, scene_id: &str) -> Option<&SceneBreakdown> {
        self.scenes.get(scene_id)
    }

    pub fn get_scene_mut(&mut self, scene_id: &str) -> Option<&mut SceneBreakdown> {
        self.scenes.get_mut(scene_id)
    }

    pub fn scene_count(&self) -> usize {
        self.scenes.len()
    }

    pub fn all_items_count(&self) -> usize {
        self.scenes.values().map(|s| s.item_count()).sum()
    }

    pub fn get_all_items_by_category(&self, category: BreakdownCategory) -> Vec<&BreakdownItem> {
        self.scenes
            .values()
            .flat_map(|scene| scene.get_items_by_category(category.clone()))
            .collect()
    }
}

impl Default for ProjectBreakdown {
    fn default() -> Self {
        Self::new("Untitled Project".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_breakdown_item_creation() {
        let item = BreakdownItem::new(
            "item_1".to_string(),
            BreakdownCategory::Props,
            "Coffee cup".to_string(),
        );
        assert_eq!(item.id, "item_1");
        assert_eq!(item.category, BreakdownCategory::Props);
        assert_eq!(item.description, "Coffee cup");
        assert_eq!(item.quantity, 1);
    }

    #[test]
    fn test_breakdown_item_with_quantity() {
        let item = BreakdownItem::new(
            "item_1".to_string(),
            BreakdownCategory::Props,
            "Chair".to_string(),
        )
        .with_quantity(5);
        assert_eq!(item.quantity, 5);
    }

    #[test]
    fn test_breakdown_item_with_notes() {
        let item = BreakdownItem::new(
            "item_1".to_string(),
            BreakdownCategory::Equipment,
            "Camera".to_string(),
        )
        .with_notes("Red 4K".to_string());
        assert_eq!(item.notes, "Red 4K");
    }

    #[test]
    fn test_scene_breakdown_creation() {
        let breakdown = SceneBreakdown::new("s01".to_string(), "Opening Scene".to_string());
        assert_eq!(breakdown.scene_id, "s01");
        assert_eq!(breakdown.scene_name, "Opening Scene");
        assert_eq!(breakdown.item_count(), 0);
    }

    #[test]
    fn test_scene_breakdown_add_item() {
        let mut breakdown = SceneBreakdown::new("s01".to_string(), "Scene".to_string());
        let item = BreakdownItem::new(
            "item_1".to_string(),
            BreakdownCategory::Props,
            "Gun".to_string(),
        );
        breakdown.add_item(item);
        assert_eq!(breakdown.item_count(), 1);
    }

    #[test]
    fn test_scene_breakdown_add_metadata() {
        let mut breakdown = SceneBreakdown::new("s01".to_string(), "Scene".to_string());
        breakdown.add_metadata("location".to_string(), "New York".to_string());
        assert_eq!(breakdown.metadata.get("location"), Some(&"New York".to_string()));
    }

    #[test]
    fn test_scene_breakdown_get_items_by_category() {
        let mut breakdown = SceneBreakdown::new("s01".to_string(), "Scene".to_string());
        breakdown.add_item(BreakdownItem::new(
            "i1".to_string(),
            BreakdownCategory::Props,
            "Cup".to_string(),
        ));
        breakdown.add_item(BreakdownItem::new(
            "i2".to_string(),
            BreakdownCategory::Props,
            "Glass".to_string(),
        ));
        breakdown.add_item(BreakdownItem::new(
            "i3".to_string(),
            BreakdownCategory::Equipment,
            "Light".to_string(),
        ));
        let props = breakdown.get_items_by_category(BreakdownCategory::Props);
        assert_eq!(props.len(), 2);
    }

    #[test]
    fn test_scene_breakdown_total_quantity() {
        let mut breakdown = SceneBreakdown::new("s01".to_string(), "Scene".to_string());
        breakdown.add_item(
            BreakdownItem::new("i1".to_string(), BreakdownCategory::Props, "Cup".to_string())
                .with_quantity(3),
        );
        breakdown.add_item(
            BreakdownItem::new("i2".to_string(), BreakdownCategory::Props, "Glass".to_string())
                .with_quantity(2),
        );
        assert_eq!(breakdown.total_quantity(), 5);
    }

    #[test]
    fn test_scene_breakdown_has_category() {
        let mut breakdown = SceneBreakdown::new("s01".to_string(), "Scene".to_string());
        breakdown.add_item(BreakdownItem::new(
            "i1".to_string(),
            BreakdownCategory::Props,
            "Cup".to_string(),
        ));
        assert!(breakdown.has_category(&BreakdownCategory::Props));
        assert!(!breakdown.has_category(&BreakdownCategory::Wardrobe));
    }

    #[test]
    fn test_project_breakdown_creation() {
        let pb = ProjectBreakdown::new("My Project".to_string());
        assert_eq!(pb.project_name, "My Project");
        assert_eq!(pb.scene_count(), 0);
    }

    #[test]
    fn test_project_breakdown_default() {
        let pb = ProjectBreakdown::default();
        assert_eq!(pb.project_name, "Untitled Project");
    }

    #[test]
    fn test_project_breakdown_add_scene() {
        let mut pb = ProjectBreakdown::new("Project".to_string());
        let scene = SceneBreakdown::new("s01".to_string(), "Scene 1".to_string());
        pb.add_scene(scene);
        assert_eq!(pb.scene_count(), 1);
    }

    #[test]
    fn test_project_breakdown_get_scene() {
        let mut pb = ProjectBreakdown::new("Project".to_string());
        let scene = SceneBreakdown::new("s01".to_string(), "Scene 1".to_string());
        pb.add_scene(scene);
        let retrieved = pb.get_scene("s01");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().scene_name, "Scene 1");
    }

    #[test]
    fn test_project_breakdown_all_items_count() {
        let mut pb = ProjectBreakdown::new("Project".to_string());
        let mut scene1 = SceneBreakdown::new("s01".to_string(), "Scene 1".to_string());
        scene1.add_item(BreakdownItem::new(
            "i1".to_string(),
            BreakdownCategory::Props,
            "Cup".to_string(),
        ));
        scene1.add_item(BreakdownItem::new(
            "i2".to_string(),
            BreakdownCategory::Props,
            "Glass".to_string(),
        ));
        pb.add_scene(scene1);

        let mut scene2 = SceneBreakdown::new("s02".to_string(), "Scene 2".to_string());
        scene2.add_item(BreakdownItem::new(
            "i3".to_string(),
            BreakdownCategory::Equipment,
            "Light".to_string(),
        ));
        pb.add_scene(scene2);

        assert_eq!(pb.all_items_count(), 3);
    }

    #[test]
    fn test_project_breakdown_get_all_items_by_category() {
        let mut pb = ProjectBreakdown::new("Project".to_string());
        let mut scene = SceneBreakdown::new("s01".to_string(), "Scene 1".to_string());
        scene.add_item(BreakdownItem::new(
            "i1".to_string(),
            BreakdownCategory::Props,
            "Cup".to_string(),
        ));
        scene.add_item(BreakdownItem::new(
            "i2".to_string(),
            BreakdownCategory::Props,
            "Glass".to_string(),
        ));
        pb.add_scene(scene);

        let items = pb.get_all_items_by_category(BreakdownCategory::Props);
        assert_eq!(items.len(), 2);
    }
}
