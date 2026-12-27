//! Asset browser
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssetTag { pub name: String, pub category: String, }

#[derive(Debug, Clone)]
pub struct Asset { pub id: String, pub name: String, pub asset_type: String, pub file_path: String, pub version: u32, pub tags: HashSet<String>, }

#[derive(Debug, Clone)]
pub struct SearchQuery { pub keyword: String, pub asset_type_filter: Option<String>, pub tag_filter: Vec<String>, }

pub struct AssetBrowser { assets: HashMap<String, Asset>, tags: HashMap<String, AssetTag>, }

impl AssetBrowser {
    pub fn new() -> Self { AssetBrowser { assets: HashMap::new(), tags: HashMap::new(), } }

    pub fn add_asset(&mut self, id: String, name: String, asset_type: String, file_path: String) -> bool {
        if self.assets.contains_key(&id) { return false; }
        self.assets.insert(id.clone(), Asset { id, name, asset_type, file_path, version: 1, tags: HashSet::new(), });
        true
    }

    pub fn get_asset(&self, id: &str) -> Option<&Asset> { self.assets.get(id) }
    pub fn get_asset_mut(&mut self, id: &str) -> Option<&mut Asset> { self.assets.get_mut(id) }
    pub fn add_tag_to_asset(&mut self, asset_id: &str, tag: String) -> bool { if let Some(a) = self.assets.get_mut(asset_id) { a.tags.insert(tag); return true; } false }
    pub fn remove_tag_from_asset(&mut self, asset_id: &str, tag: &str) -> bool { if let Some(a) = self.assets.get_mut(asset_id) { return a.tags.remove(tag); } false }
    pub fn create_tag(&mut self, name: String, category: String) -> bool { if self.tags.contains_key(&name) { return false; } self.tags.insert(name.clone(), AssetTag { name, category, }); true }
    pub fn get_tag(&self, name: &str) -> Option<&AssetTag> { self.tags.get(name) }

    pub fn search(&self, query: SearchQuery) -> Vec<&Asset> {
        self.assets.values().filter(|a| {
            if !query.keyword.is_empty() && !a.name.to_lowercase().contains(&query.keyword.to_lowercase()) { return false; }
            if let Some(ref f) = query.asset_type_filter { if a.asset_type != *f { return false; } }
            for tag in &query.tag_filter { if !a.tags.contains(tag) { return false; } }
            true
        }).collect()
    }

    pub fn get_assets_by_type(&self, asset_type: &str) -> Vec<&Asset> { self.assets.values().filter(|a| a.asset_type == asset_type).collect() }
    pub fn get_assets_by_tag(&self, tag: &str) -> Vec<&Asset> { self.assets.values().filter(|a| a.tags.contains(tag)).collect() }
    pub fn increment_version(&mut self, asset_id: &str) -> bool { if let Some(a) = self.assets.get_mut(asset_id) { a.version += 1; return true; } false }
    pub fn get_asset_versions(&self, asset_id: &str) -> Option<u32> { self.assets.get(asset_id).map(|a| a.version) }
    pub fn delete_asset(&mut self, asset_id: &str) -> bool { self.assets.remove(asset_id).is_some() }
    pub fn asset_count(&self) -> usize { self.assets.len() }
    pub fn tag_count(&self) -> usize { self.tags.len() }
    pub fn get_all_tags(&self) -> Vec<&AssetTag> { self.tags.values().collect() }
    pub fn get_all_asset_types(&self) -> HashSet<String> { self.assets.values().map(|a| a.asset_type.clone()).collect() }
    pub fn bulk_tag_assets(&mut self, asset_ids: Vec<&str>, tag: String) -> usize { let mut c = 0; for id in asset_ids { if self.add_tag_to_asset(id, tag.clone()) { c += 1; } } c }
    pub fn exists(&self, asset_id: &str) -> bool { self.assets.contains_key(asset_id) }
    pub fn rename_asset(&mut self, asset_id: &str, new_name: String) -> bool { if let Some(a) = self.assets.get_mut(asset_id) { a.name = new_name; return true; } false }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn t1() { let b = AssetBrowser::new(); assert_eq!(b.asset_count(), 0); }
    #[test] fn t2() { let mut b = AssetBrowser::new(); assert!(b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string())); }
    #[test] fn t3() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); assert!(!b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string())); }
    #[test] fn t4() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); let a = b.get_asset("a1").unwrap(); assert_eq!(a.name, "Char"); }
    #[test] fn t5() { let mut b = AssetBrowser::new(); assert!(b.create_tag("hero".to_string(), "char".to_string())); }
    #[test] fn t6() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); assert!(b.add_tag_to_asset("a1", "hero".to_string())); }
    #[test] fn t7() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.add_tag_to_asset("a1", "hero".to_string()); assert!(b.remove_tag_from_asset("a1", "hero")); }
    #[test] fn t8() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Hero".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); let q = SearchQuery { keyword: "Hero".to_string(), asset_type_filter: None, tag_filter: vec![], }; assert_eq!(b.search(q).len(), 1); }
    #[test] fn t9() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.add_asset("a2".to_string(), "Tex".to_string(), "texture".to_string(), "/assets/char.tx".to_string()); let models = b.get_assets_by_type("model"); assert_eq!(models.len(), 1); }
    #[test] fn t10() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.increment_version("a1"); assert_eq!(b.get_asset_versions("a1"), Some(2)); }
    #[test] fn t11() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); assert!(b.delete_asset("a1")); }
    #[test] fn t12() { let mut b = AssetBrowser::new(); b.create_tag("hero".to_string(), "char".to_string()); b.create_tag("vil".to_string(), "char".to_string()); assert_eq!(b.tag_count(), 2); }
    #[test] fn t13() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char1".to_string(), "model".to_string(), "/assets/char1.fbx".to_string()); b.add_asset("a2".to_string(), "Char2".to_string(), "model".to_string(), "/assets/char2.fbx".to_string()); let c = b.bulk_tag_assets(vec!["a1", "a2"], "hero".to_string()); assert_eq!(c, 2); }
    #[test] fn t14() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); assert!(b.exists("a1")); }
    #[test] fn t15() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.rename_asset("a1", "NewName".to_string()); assert_eq!(b.get_asset("a1").unwrap().name, "NewName"); }
    #[test] fn t16() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.add_asset("a2".to_string(), "Tex".to_string(), "texture".to_string(), "/assets/char.tx".to_string()); let types = b.get_all_asset_types(); assert_eq!(types.len(), 2); }
    #[test] fn t17() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.add_tag_to_asset("a1", "hero".to_string()); b.add_tag_to_asset("a1", "main".to_string()); let a = b.get_asset("a1").unwrap(); assert_eq!(a.tags.len(), 2); }
    #[test] fn t18() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); let q = SearchQuery { keyword: "".to_string(), asset_type_filter: None, tag_filter: vec![], }; assert_eq!(b.search(q).len(), 1); }
    #[test] fn t19() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Character".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); let q = SearchQuery { keyword: "character".to_string(), asset_type_filter: None, tag_filter: vec![], }; assert_eq!(b.search(q).len(), 1); }
    #[test] fn t20() { let mut b = AssetBrowser::new(); b.create_tag("t1".to_string(), "c1".to_string()); let t = b.get_tag("t1"); assert!(t.is_some()); }
    #[test] fn t21() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.add_asset("a2".to_string(), "Char2".to_string(), "model".to_string(), "/assets/char2.fbx".to_string()); b.add_tag_to_asset("a1", "hero".to_string()); let a = b.get_assets_by_tag("hero"); assert_eq!(a.len(), 1); }
    #[test] fn t22() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.increment_version("a1"); b.increment_version("a1"); assert_eq!(b.get_asset_versions("a1"), Some(3)); }
    #[test] fn t23() { let b = AssetBrowser::new(); assert!(!b.exists("a1")); }
    #[test] fn t24() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); let v = b.get_asset_versions("a1").unwrap(); assert!(v > 0); }
    #[test] fn t25() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.delete_asset("a1"); assert_eq!(b.asset_count(), 0); }
    #[test] fn t26() { let mut b = AssetBrowser::new(); for i in 1..11 { b.add_asset(format!("a{}", i), format!("Asset{}", i), "model".to_string(), "/assets/f.fbx".to_string()); } assert_eq!(b.asset_count(), 10); }
    #[test] fn t27() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); let mut a = b.get_asset_mut("a1").unwrap(); a.version = 5; assert_eq!(b.get_asset_versions("a1"), Some(5)); }
    #[test] fn t28() { let mut b = AssetBrowser::new(); let q = SearchQuery { keyword: "test".to_string(), asset_type_filter: None, tag_filter: vec![], }; let r = b.search(q); assert_eq!(r.len(), 0); }
    #[test] fn t29() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); b.add_asset("a2".to_string(), "Char2".to_string(), "model".to_string(), "/assets/char2.fbx".to_string()); b.add_tag_to_asset("a1", "hero".to_string()); let q = SearchQuery { keyword: "".to_string(), asset_type_filter: Some("model".to_string()), tag_filter: vec![], }; assert_eq!(b.search(q).len(), 2); }
    #[test] fn t30() { let mut b = AssetBrowser::new(); b.add_asset("a1".to_string(), "Char".to_string(), "model".to_string(), "/assets/char.fbx".to_string()); let tags = b.get_all_tags(); assert_eq!(tags.len(), 0); }
}
