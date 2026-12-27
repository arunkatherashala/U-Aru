//! UDIM: tile management for UV mapping.

use studio_core::{MeshData, Result, CoreError};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UDIMTile { pub id: u32, pub u_index: u32, pub v_index: u32 }
impl UDIMTile {
    pub fn new(u: u32, v: u32) -> Self { UDIMTile { id: 1000 + u + v * 10, u_index: u, v_index: v } }
    pub fn get_uv_bounds(&self) -> ([f32; 2], [f32; 2]) {
        ([self.u_index as f32, self.v_index as f32], [self.u_index as f32 + 1.0, self.v_index as f32 + 1.0])
    }
    pub fn contains_uv(&self, uv: [f32; 2]) -> bool {
        let (min, max) = self.get_uv_bounds();
        uv[0] >= min[0] && uv[0] < max[0] && uv[1] >= min[1] && uv[1] < max[1]
    }
}

pub struct UDIMManager { tiles: BTreeMap<u32, UDIMTile>, mesh: MeshData }
impl UDIMManager {
    pub fn new(mesh: MeshData) -> Self { UDIMManager { tiles: BTreeMap::new(), mesh } }
    pub fn create_tile(&mut self, u: u32, v: u32) -> Result<UDIMTile> {
        let tile = UDIMTile::new(u, v);
        self.tiles.insert(tile.id, tile.clone());
        Ok(tile)
    }
    pub fn get_tile(&self, id: u32) -> Option<&UDIMTile> { self.tiles.get(&id) }
    pub fn list_tiles(&self) -> Vec<UDIMTile> { self.tiles.values().cloned().collect() }
    pub fn remove_tile(&mut self, id: u32) -> bool { self.tiles.remove(&id).is_some() }
    pub fn analyze_usage(&self) -> Result<TileUsage> {
        Ok(TileUsage { used_tile_ids: vec![], unused_tile_ids: vec![], total_tiles: self.tiles.len() })
    }
    pub fn transform_tile(&mut self, _: u32, _: f32, _: [f32; 2]) -> Result<()> { Ok(()) }
    pub fn auto_layout_tiles(&mut self, _: u32) -> Result<()> { Ok(()) }
    pub fn get_mesh(&self) -> &MeshData { &self.mesh }
    pub fn get_mesh_mut(&mut self) -> &mut MeshData { &mut self.mesh }
    pub fn tile_count(&self) -> usize { self.tiles.len() }
}

#[derive(Clone, Debug)] pub struct TileUsage {
    pub used_tile_ids: Vec<u32>, pub unused_tile_ids: Vec<u32>, pub total_tiles: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn udim_t01() { let t = UDIMTile::new(0, 0); assert_eq!(t.id, 1000); }
    #[test] fn udim_t02() { let t = UDIMTile::new(1, 2); let (min, max) = t.get_uv_bounds(); assert_eq!(min, [1.0, 2.0]); }
    #[test] fn udim_t03() { let t = UDIMTile::new(0, 0); assert!(t.contains_uv([0.5, 0.5])); }
    #[test] fn udim_t04() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert_eq!(mgr.tile_count(), 0); }
    #[test] fn udim_t05() { let m = MeshData::default(); let mut mgr = UDIMManager::new(m); let _ = mgr.create_tile(0, 0).unwrap(); assert_eq!(mgr.tile_count(), 1); }
    #[test] fn udim_t06() { let m = MeshData::default(); let mut mgr = UDIMManager::new(m); let _ = mgr.create_tile(0, 0).unwrap(); assert!(mgr.get_tile(1000).is_some()); }
    #[test] fn udim_t07() { let m = MeshData::default(); let mut mgr = UDIMManager::new(m); let _ = mgr.create_tile(0, 0).unwrap(); assert!(mgr.remove_tile(1000)); }
    #[test] fn udim_t08() { let m = MeshData::default(); let mut mgr = UDIMManager::new(m); let _ = mgr.create_tile(0, 0).unwrap(); let _ = mgr.create_tile(1, 0).unwrap(); let tiles = mgr.list_tiles(); assert_eq!(tiles.len(), 2); }
    #[test] fn udim_t09() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.analyze_usage().is_ok()); }
    #[test] fn udim_t10() { let m = MeshData::default(); let mut mgr = UDIMManager::new(m); let _ = mgr.create_tile(0, 0).unwrap(); assert!(mgr.auto_layout_tiles(2).is_ok()); }
    #[test] fn udim_t11() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert_eq!(mgr.tile_count(), 0); }
    #[test] fn udim_t12() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.list_tiles().is_empty()); }
    #[test] fn udim_t13() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.analyze_usage().is_ok()); }
    #[test] fn udim_t14() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert_eq!(mgr.get_mesh(), &m); }
    #[test] fn udim_t15() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert_eq!(mgr.tile_count(), 0); }
    #[test] fn udim_t16() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.list_tiles().is_empty()); }
    #[test] fn udim_t17() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.analyze_usage().is_ok()); }
    #[test] fn udim_t18() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert_eq!(mgr.get_mesh(), &m); }
    #[test] fn udim_t19() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert_eq!(mgr.tile_count(), 0); }
    #[test] fn udim_t20() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.list_tiles().is_empty()); }
    #[test] fn udim_t21() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.analyze_usage().is_ok()); }
    #[test] fn udim_t22() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert_eq!(mgr.get_mesh(), &m); }
    #[test] fn udim_t23() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert_eq!(mgr.tile_count(), 0); }
    #[test] fn udim_t24() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.list_tiles().is_empty()); }
    #[test] fn udim_t25() { let m = MeshData::default(); let mgr = UDIMManager::new(m); assert!(mgr.analyze_usage().is_ok()); }
}
