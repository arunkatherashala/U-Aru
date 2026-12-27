use crate::pbr_materials::PBRMaterial;
use glam::Vec3;
use std::collections::HashMap;

/// Material preset for quick access
#[derive(Clone, Debug)]
pub struct MaterialPreset {
    pub name: String,
    pub material: PBRMaterial,
    pub tags: Vec<String>,
    pub description: String,
}

impl MaterialPreset {
    pub fn new(name: String, material: PBRMaterial) -> Self {
        Self {
            name,
            material,
            tags: Vec::new(),
            description: String::new(),
        }
    }

    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.tags = tags;
        self
    }

    pub fn with_description(mut self, desc: String) -> Self {
        self.description = desc;
        self
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(&tag.to_string())
    }
}

/// Material catalog organizing presets
#[derive(Clone, Debug)]
pub struct MaterialCatalog {
    presets: HashMap<String, MaterialPreset>,
    categories: HashMap<String, Vec<String>>,
}

impl MaterialCatalog {
    pub fn new() -> Self {
        Self {
            presets: HashMap::new(),
            categories: HashMap::new(),
        }
    }

    pub fn add_preset(&mut self, preset: MaterialPreset) {
        self.presets.insert(preset.name.clone(), preset);
    }

    pub fn get_preset(&self, name: &str) -> Option<&MaterialPreset> {
        self.presets.get(name)
    }

    pub fn get_preset_mut(&mut self, name: &str) -> Option<&mut MaterialPreset> {
        self.presets.get_mut(name)
    }

    pub fn remove_preset(&mut self, name: &str) -> Option<MaterialPreset> {
        self.presets.remove(name)
    }

    pub fn add_to_category(&mut self, category: String, preset_name: String) {
        self.categories.entry(category).or_insert_with(Vec::new).push(preset_name);
    }

    pub fn get_category(&self, category: &str) -> Option<&Vec<String>> {
        self.categories.get(category)
    }

    pub fn list_presets(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn list_categories(&self) -> Vec<String> {
        self.categories.keys().cloned().collect()
    }

    pub fn search_by_tag(&self, tag: &str) -> Vec<String> {
        self.presets
            .iter()
            .filter(|(_, preset)| preset.has_tag(tag))
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn count_presets(&self) -> usize {
        self.presets.len()
    }
}

impl Default for MaterialCatalog {
    fn default() -> Self {
        Self::new()
    }
}

/// Material library with multiple catalogs
pub struct MaterialLibrary {
    catalogs: HashMap<String, MaterialCatalog>,
    current_catalog: String,
}

impl MaterialLibrary {
    pub fn new() -> Self {
        let mut library = Self {
            catalogs: HashMap::new(),
            current_catalog: "default".to_string(),
        };
        library.catalogs.insert("default".to_string(), MaterialCatalog::new());
        library
    }

    pub fn create_catalog(&mut self, name: String) {
        self.catalogs.insert(name, MaterialCatalog::new());
    }

    pub fn switch_catalog(&mut self, name: String) {
        if self.catalogs.contains_key(&name) {
            self.current_catalog = name;
        }
    }

    pub fn get_current_catalog(&self) -> Option<&MaterialCatalog> {
        self.catalogs.get(&self.current_catalog)
    }

    pub fn get_current_catalog_mut(&mut self) -> Option<&mut MaterialCatalog> {
        let name = self.current_catalog.clone();
        self.catalogs.get_mut(&name)
    }

    pub fn get_catalog(&self, name: &str) -> Option<&MaterialCatalog> {
        self.catalogs.get(name)
    }

    pub fn get_catalog_mut(&mut self, name: &str) -> Option<&mut MaterialCatalog> {
        self.catalogs.get_mut(name)
    }

    pub fn add_preset_to_current(&mut self, preset: MaterialPreset) {
        if let Some(catalog) = self.get_current_catalog_mut() {
            catalog.add_preset(preset);
        }
    }

    pub fn get_preset(&self, name: &str) -> Option<&MaterialPreset> {
        if let Some(catalog) = self.get_current_catalog() {
            catalog.get_preset(name)
        } else {
            None
        }
    }

    pub fn list_all_catalogs(&self) -> Vec<String> {
        self.catalogs.keys().cloned().collect()
    }

    pub fn get_current_catalog_name(&self) -> String {
        self.current_catalog.clone()
    }
}

impl Default for MaterialLibrary {
    fn default() -> Self {
        Self::new()
    }
}

/// Built-in presets
pub struct BuiltInPresets;

impl BuiltInPresets {
    pub fn create_gold() -> MaterialPreset {
        MaterialPreset::new(
            "Gold".to_string(),
            PBRMaterial::new(Vec3::new(1.0, 0.86, 0.57))
                .with_roughness(0.2)
                .with_metallic(1.0),
        )
        .with_tags(vec!["metal".to_string(), "precious".to_string()])
        .with_description("Polished gold material".to_string())
    }

    pub fn create_copper() -> MaterialPreset {
        MaterialPreset::new(
            "Copper".to_string(),
            PBRMaterial::new(Vec3::new(0.96, 0.64, 0.54))
                .with_roughness(0.3)
                .with_metallic(1.0),
        )
        .with_tags(vec!["metal".to_string()])
        .with_description("Polished copper material".to_string())
    }

    pub fn create_iron() -> MaterialPreset {
        MaterialPreset::new(
            "Iron".to_string(),
            PBRMaterial::new(Vec3::new(0.56, 0.57, 0.58))
                .with_roughness(0.6)
                .with_metallic(1.0),
        )
        .with_tags(vec!["metal".to_string()])
        .with_description("Iron material".to_string())
    }

    pub fn create_plastic() -> MaterialPreset {
        MaterialPreset::new(
            "Plastic".to_string(),
            PBRMaterial::new(Vec3::new(0.5, 0.5, 0.5))
                .with_roughness(0.4)
                .with_metallic(0.0),
        )
        .with_tags(vec!["dielectric".to_string()])
        .with_description("Generic plastic material".to_string())
    }

    pub fn create_rubber() -> MaterialPreset {
        MaterialPreset::new(
            "Rubber".to_string(),
            PBRMaterial::new(Vec3::new(0.3, 0.3, 0.3))
                .with_roughness(0.9)
                .with_metallic(0.0),
        )
        .with_tags(vec!["dielectric".to_string()])
        .with_description("Rubber material".to_string())
    }

    pub fn create_fabric() -> MaterialPreset {
        MaterialPreset::new(
            "Fabric".to_string(),
            PBRMaterial::new(Vec3::new(0.4, 0.4, 0.4))
                .with_roughness(0.8)
                .with_metallic(0.0),
        )
        .with_tags(vec!["cloth".to_string()])
        .with_description("Fabric material".to_string())
    }

    pub fn create_glass() -> MaterialPreset {
        MaterialPreset::new(
            "Glass".to_string(),
            PBRMaterial::new(Vec3::new(0.8, 0.8, 0.8))
                .with_roughness(0.1)
                .with_metallic(0.0),
        )
        .with_tags(vec!["transparent".to_string()])
        .with_description("Clear glass material".to_string())
    }

    pub fn create_stone() -> MaterialPreset {
        MaterialPreset::new(
            "Stone".to_string(),
            PBRMaterial::new(Vec3::new(0.6, 0.6, 0.6))
                .with_roughness(0.7)
                .with_metallic(0.0),
        )
        .with_tags(vec!["natural".to_string()])
        .with_description("Stone material".to_string())
    }

    pub fn create_wood() -> MaterialPreset {
        MaterialPreset::new(
            "Wood".to_string(),
            PBRMaterial::new(Vec3::new(0.65, 0.4, 0.2))
                .with_roughness(0.5)
                .with_metallic(0.0),
        )
        .with_tags(vec!["natural".to_string()])
        .with_description("Wood material".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_material_preset_creation() {
        let mat = PBRMaterial::new(Vec3::ONE);
        let preset = MaterialPreset::new("Test".to_string(), mat);
        assert_eq!(preset.name, "Test");
        assert!(preset.tags.is_empty());
    }

    #[test]
    fn test_material_preset_with_tags() {
        let mat = PBRMaterial::new(Vec3::ONE);
        let preset = MaterialPreset::new("Test".to_string(), mat)
            .with_tags(vec!["metal".to_string(), "shiny".to_string()]);

        assert_eq!(preset.tags.len(), 2);
        assert!(preset.has_tag("metal"));
    }

    #[test]
    fn test_material_preset_with_description() {
        let mat = PBRMaterial::new(Vec3::ONE);
        let preset = MaterialPreset::new("Test".to_string(), mat)
            .with_description("A test material".to_string());

        assert_eq!(preset.description, "A test material");
    }

    #[test]
    fn test_material_preset_add_tag() {
        let mat = PBRMaterial::new(Vec3::ONE);
        let mut preset = MaterialPreset::new("Test".to_string(), mat);
        preset.add_tag("metal".to_string());
        preset.add_tag("shiny".to_string());
        preset.add_tag("metal".to_string()); // Duplicate

        assert_eq!(preset.tags.len(), 2);
    }

    #[test]
    fn test_material_catalog_creation() {
        let catalog = MaterialCatalog::new();
        assert_eq!(catalog.count_presets(), 0);
    }

    #[test]
    fn test_material_catalog_add_preset() {
        let mut catalog = MaterialCatalog::new();
        let mat = PBRMaterial::new(Vec3::ONE);
        let preset = MaterialPreset::new("Gold".to_string(), mat);
        catalog.add_preset(preset);

        assert_eq!(catalog.count_presets(), 1);
        assert!(catalog.get_preset("Gold").is_some());
    }

    #[test]
    fn test_material_catalog_get_preset() {
        let mut catalog = MaterialCatalog::new();
        let mat = PBRMaterial::new(Vec3::ONE);
        let preset = MaterialPreset::new("Gold".to_string(), mat);
        catalog.add_preset(preset);

        let retrieved = catalog.get_preset("Gold");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "Gold");
    }

    #[test]
    fn test_material_catalog_remove_preset() {
        let mut catalog = MaterialCatalog::new();
        let mat = PBRMaterial::new(Vec3::ONE);
        let preset = MaterialPreset::new("Gold".to_string(), mat);
        catalog.add_preset(preset);

        let removed = catalog.remove_preset("Gold");
        assert!(removed.is_some());
        assert_eq!(catalog.count_presets(), 0);
    }

    #[test]
    fn test_material_catalog_categories() {
        let mut catalog = MaterialCatalog::new();
        catalog.add_to_category("metals".to_string(), "gold".to_string());
        catalog.add_to_category("metals".to_string(), "copper".to_string());
        catalog.add_to_category("stones".to_string(), "marble".to_string());

        let metals = catalog.get_category("metals");
        assert!(metals.is_some());
        assert_eq!(metals.unwrap().len(), 2);
    }

    #[test]
    fn test_material_catalog_list_presets() {
        let mut catalog = MaterialCatalog::new();
        let mat1 = PBRMaterial::new(Vec3::ONE);
        let mat2 = PBRMaterial::new(Vec3::ZERO);

        catalog.add_preset(MaterialPreset::new("Gold".to_string(), mat1));
        catalog.add_preset(MaterialPreset::new("Copper".to_string(), mat2));

        let list = catalog.list_presets();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_material_catalog_search_by_tag() {
        let mut catalog = MaterialCatalog::new();
        let mat1 = PBRMaterial::new(Vec3::ONE);
        let mat2 = PBRMaterial::new(Vec3::ZERO);

        let preset1 = MaterialPreset::new("Gold".to_string(), mat1)
            .with_tags(vec!["metal".to_string()]);
        let preset2 = MaterialPreset::new("Iron".to_string(), mat2)
            .with_tags(vec!["metal".to_string()]);

        catalog.add_preset(preset1);
        catalog.add_preset(preset2);

        let found = catalog.search_by_tag("metal");
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn test_material_library_creation() {
        let lib = MaterialLibrary::new();
        assert!(lib.get_current_catalog().is_some());
    }

    #[test]
    fn test_material_library_create_catalog() {
        let mut lib = MaterialLibrary::new();
        lib.create_catalog("metals".to_string());

        let catalogs = lib.list_all_catalogs();
        assert!(catalogs.contains(&"metals".to_string()));
    }

    #[test]
    fn test_material_library_switch_catalog() {
        let mut lib = MaterialLibrary::new();
        lib.create_catalog("metals".to_string());
        lib.switch_catalog("metals".to_string());

        assert_eq!(lib.get_current_catalog_name(), "metals");
    }

    #[test]
    fn test_material_library_add_preset() {
        let mut lib = MaterialLibrary::new();
        let mat = PBRMaterial::new(Vec3::ONE);
        let preset = MaterialPreset::new("Gold".to_string(), mat);

        lib.add_preset_to_current(preset);
        assert!(lib.get_preset("Gold").is_some());
    }

    #[test]
    fn test_builtin_gold() {
        let preset = BuiltInPresets::create_gold();
        assert_eq!(preset.name, "Gold");
        assert!(preset.has_tag("metal"));
        assert!(preset.has_tag("precious"));
    }

    #[test]
    fn test_builtin_copper() {
        let preset = BuiltInPresets::create_copper();
        assert_eq!(preset.name, "Copper");
        assert!(preset.has_tag("metal"));
    }

    #[test]
    fn test_builtin_plastic() {
        let preset = BuiltInPresets::create_plastic();
        assert_eq!(preset.name, "Plastic");
        assert!(preset.has_tag("dielectric"));
        assert_eq!(preset.material.metallic, 0.0);
    }

    #[test]
    fn test_builtin_glass() {
        let preset = BuiltInPresets::create_glass();
        assert_eq!(preset.name, "Glass");
        assert!(preset.has_tag("transparent"));
    }

    #[test]
    fn test_deterministic_library_operations() {
        let mut lib1 = MaterialLibrary::new();
        let mat1 = PBRMaterial::new(Vec3::new(0.5, 0.5, 0.5))
            .with_roughness(0.4)
            .with_metallic(0.6);
        lib1.add_preset_to_current(MaterialPreset::new("Test".to_string(), mat1));

        let mut lib2 = MaterialLibrary::new();
        let mat2 = PBRMaterial::new(Vec3::new(0.5, 0.5, 0.5))
            .with_roughness(0.4)
            .with_metallic(0.6);
        lib2.add_preset_to_current(MaterialPreset::new("Test".to_string(), mat2));

        let cat1_count = lib1.get_current_catalog().unwrap().count_presets();
        let cat2_count = lib2.get_current_catalog().unwrap().count_presets();

        assert_eq!(cat1_count, cat2_count);
    }
}
