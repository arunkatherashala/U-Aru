//! Asset database: registry with tags, kinds, versions, checksums,
//! dependency closure, search, and text serialization (pipeline item 115).
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetKind { Character, Environment, Material, Animation, Audio, Vfx, Script, Texture }

#[derive(Clone, Debug)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub kind: AssetKind,
    pub tags: Vec<String>,
    pub deps: Vec<String>,
    pub version: u32,
    pub checksum: u64,
}

pub fn fnv1a(data: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in data { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

#[derive(Default)]
pub struct AssetDb { assets: HashMap<String, Asset> }

impl AssetDb {
    pub fn new() -> Self { Self::default() }
    pub fn register(&mut self, name: &str, kind: AssetKind, tags: &[&str], deps: &[&str], content: &[u8]) -> String {
        let id = format!("{}-{:08x}", name.to_lowercase().replace(' ', "-"), fnv1a(name.as_bytes()) as u32);
        let version = self.assets.get(&id).map(|a| a.version + 1).unwrap_or(1);
        self.assets.insert(id.clone(), Asset {
            id: id.clone(), name: name.to_string(), kind,
            tags: tags.iter().map(|s| s.to_string()).collect(),
            deps: deps.iter().map(|s| s.to_string()).collect(),
            version, checksum: fnv1a(content),
        });
        id
    }
    pub fn get(&self, id: &str) -> Option<&Asset> { self.assets.get(id) }
    pub fn len(&self) -> usize { self.assets.len() }
    pub fn is_empty(&self) -> bool { self.assets.is_empty() }
    pub fn search(&self, query: &str) -> Vec<&Asset> {
        let q = query.to_lowercase();
        let mut out: Vec<&Asset> = self.assets.values().filter(|a|
            a.name.to_lowercase().contains(&q) || a.tags.iter().any(|t| t.to_lowercase().contains(&q))).collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
    pub fn by_kind(&self, kind: AssetKind) -> Vec<&Asset> {
        let mut out: Vec<&Asset> = self.assets.values().filter(|a| a.kind == kind).collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
    /// Transitive dependency closure (deps first, topological-ish), cycle-safe.
    pub fn closure(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        fn visit(db: &AssetDb, id: &str, seen: &mut HashSet<String>, out: &mut Vec<String>) {
            if !seen.insert(id.to_string()) { return; }
            if let Some(a) = db.assets.get(id) {
                for d in &a.deps { visit(db, d, seen, out); }
                out.push(id.to_string());
            }
        }
        visit(self, id, &mut seen, &mut out);
        out
    }
    pub fn missing_deps(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for a in self.assets.values() {
            for d in &a.deps { if !self.assets.contains_key(d) { out.push((a.id.clone(), d.clone())); } }
        }
        out.sort();
        out
    }
    pub fn serialize(&self) -> String {
        let mut lines: Vec<String> = self.assets.values().map(|a| format!(
            "{}|{}|{:?}|v{}|{:016x}|tags={}|deps={}",
            a.id, a.name, a.kind, a.version, a.checksum, a.tags.join(","), a.deps.join(","))).collect();
        lines.sort();
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn register_search_closure() {
        let mut db = AssetDb::new();
        let mat = db.register("Apple Skin", AssetKind::Material, &["fruit", "pbr"], &[], b"mat-v1");
        let tex = db.register("Apple Albedo", AssetKind::Texture, &["fruit"], &[], b"tex");
        let hero = db.register("Apple King", AssetKind::Character, &["hero", "fruit"], &[&mat, &tex], b"hero");
        assert_eq!(db.len(), 3);
        assert_eq!(db.search("fruit").len(), 3);
        assert_eq!(db.search("king").len(), 1);
        assert_eq!(db.by_kind(AssetKind::Material).len(), 1);
        let closure = db.closure(&hero);
        assert_eq!(closure.len(), 3);
        assert_eq!(closure.last().unwrap(), &hero, "deps first");
        assert!(db.missing_deps().is_empty());
        // re-register bumps version
        db.register("Apple King", AssetKind::Character, &["hero"], &[&mat], b"hero2");
        assert_eq!(db.get(&hero).unwrap().version, 2);
        assert!(db.serialize().contains("Apple King"));
    }
    #[test]
    fn missing_and_cycle_safe() {
        let mut db = AssetDb::new();
        let a = db.register("A", AssetKind::Script, &[], &["ghost-id"], b"a");
        assert_eq!(db.missing_deps().len(), 1);
        assert_eq!(db.closure(&a), vec![a.clone()]);
        assert_ne!(fnv1a(b"x"), fnv1a(b"y"));
    }
}
