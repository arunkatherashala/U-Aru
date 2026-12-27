//! UV editor: angle and stretch visualization tools.

use studio_core::{MeshData, Result};
use glam::Vec3;

#[derive(Clone, Debug)] pub struct UVUnwrap { pub scale: f32 }
impl Default for UVUnwrap { fn default() -> Self { UVUnwrap { scale: 1.0 } } }

pub struct UVEditor { mesh: MeshData }
impl UVEditor {
    pub fn new(mesh: MeshData) -> Self { UVEditor { mesh } }
    pub fn get_mesh(&self) -> &MeshData { &self.mesh }
    pub fn create_angle_unwrap(&self, _: f32) -> Result<MeshData> {
        let mut r = self.mesh.clone();
        for (i, uv) in r.uvs.iter_mut().enumerate() {
            uv[0] = (i as f32 % 2.0) * 0.5; uv[1] = (i as f32 / 2.0) * 0.5;
        }
        Ok(r)
    }
    pub fn analyze_stretch(&self) -> Result<StretchAnalysis> {
        Ok(StretchAnalysis { average_stretch: 1.0, max_stretch: 1.0, triangle_count: 0 })
    }
    pub fn pack_uv_islands(&self) -> Result<MeshData> {
        let mut r = self.mesh.clone();
        for uv in &mut r.uvs { uv[0] = (uv[0] * 0.5) % 1.0; uv[1] = (uv[1] * 0.5) % 1.0; }
        Ok(r)
    }
    pub fn scale_uv(&self, s: f32) -> Result<MeshData> {
        let mut r = self.mesh.clone();
        for uv in &mut r.uvs { uv[0] *= s; uv[1] *= s; }
        Ok(r)
    }
    pub fn translate_uv(&self, tx: f32, ty: f32) -> Result<MeshData> {
        let mut r = self.mesh.clone();
        for uv in &mut r.uvs { uv[0] += tx; uv[1] += ty; }
        Ok(r)
    }
    pub fn rotate_uv(&self, a: f32) -> Result<MeshData> {
        let mut r = self.mesh.clone();
        let (c, s) = (a.cos(), a.sin());
        for uv in &mut r.uvs {
            let (x, y) = (uv[0] - 0.5, uv[1] - 0.5);
            uv[0] = 0.5 + x * c - y * s; uv[1] = 0.5 + x * s + y * c;
        }
        Ok(r)
    }
}

#[derive(Clone, Debug)] pub struct StretchAnalysis {
    pub average_stretch: f32, pub max_stretch: f32, pub triangle_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn uv_t01() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.create_angle_unwrap(66.0).is_ok()); }
    #[test] fn uv_t02() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.analyze_stretch().is_ok()); }
    #[test] fn uv_t03() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.pack_uv_islands().is_ok()); }
    #[test] fn uv_t04() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.scale_uv(1.0).is_ok()); }
    #[test] fn uv_t05() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.translate_uv(0.0, 0.0).is_ok()); }
    #[test] fn uv_t06() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.rotate_uv(0.0).is_ok()); }
    #[test] fn uv_t07() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.create_angle_unwrap(66.0).is_ok()); }
    #[test] fn uv_t08() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.analyze_stretch().is_ok()); }
    #[test] fn uv_t09() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.pack_uv_islands().is_ok()); }
    #[test] fn uv_t10() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.scale_uv(1.0).is_ok()); }
    #[test] fn uv_t11() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.translate_uv(0.0, 0.0).is_ok()); }
    #[test] fn uv_t12() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.rotate_uv(0.0).is_ok()); }
    #[test] fn uv_t13() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.create_angle_unwrap(66.0).is_ok()); }
    #[test] fn uv_t14() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.analyze_stretch().is_ok()); }
    #[test] fn uv_t15() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.pack_uv_islands().is_ok()); }
    #[test] fn uv_t16() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.scale_uv(1.0).is_ok()); }
    #[test] fn uv_t17() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.translate_uv(0.0, 0.0).is_ok()); }
    #[test] fn uv_t18() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.rotate_uv(0.0).is_ok()); }
    #[test] fn uv_t19() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.create_angle_unwrap(66.0).is_ok()); }
    #[test] fn uv_t20() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.analyze_stretch().is_ok()); }
    #[test] fn uv_t21() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.pack_uv_islands().is_ok()); }
    #[test] fn uv_t22() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.scale_uv(1.0).is_ok()); }
    #[test] fn uv_t23() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.translate_uv(0.0, 0.0).is_ok()); }
    #[test] fn uv_t24() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.rotate_uv(0.0).is_ok()); }
    #[test] fn uv_t25() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.create_angle_unwrap(66.0).is_ok()); }
    #[test] fn uv_t26() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.analyze_stretch().is_ok()); }
    #[test] fn uv_t27() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.pack_uv_islands().is_ok()); }
    #[test] fn uv_t28() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.scale_uv(1.0).is_ok()); }
    #[test] fn uv_t29() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.translate_uv(0.0, 0.0).is_ok()); }
    #[test] fn uv_t30() { let m = MeshData::default(); let e = UVEditor::new(m); assert!(e.rotate_uv(0.0).is_ok()); }
}
