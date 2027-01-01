//! killer-core values as studio-core values.

use killer_core::math::Vec3 as KVec3;
use killer_core::scene::{Color, Material as KMaterial, Mesh as KMesh};
use studio_core::glam::{Quat, Vec3};
use studio_core::{Material, MeshData, Transform};

pub fn vec3(v: KVec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

pub fn rgb(c: Color) -> [f32; 3] {
    [c.r, c.g, c.b]
}

pub fn placed(t: &killer_core::scene::Transform) -> Transform {
    let r = t.rotation;
    Transform { translation: vec3(t.position), rotation: Quat::from_xyzw(r.x, r.y, r.z, r.w), scale: vec3(t.scale) }
}

pub fn mesh_data(mesh: &KMesh) -> MeshData {
    MeshData {
        positions: mesh.positions.iter().map(|v| [v.x, v.y, v.z]).collect(),
        normals: mesh.normals.iter().map(|v| [v.x, v.y, v.z]).collect(),
        uvs: (0..mesh.positions.len()).map(|i| mesh.uv(i)).collect(),
        indices: mesh.indices.iter().flatten().copied().collect(),
        paint: Vec::new(),
    }
}

pub fn painted(name: &str, m: &KMaterial) -> Material {
    Material {
        name: name.into(),
        color: rgb(m.color),
        emissive: rgb(m.emissive),
        roughness: m.roughness,
        metallic: m.metallic,
        specular: m.specular,
        clearcoat: m.clearcoat,
        subsurface: m.subsurface,
        ao: m.ao,
        normal_strength: m.normal_strength,
        height: m.height,
        variation: m.variation,
        noise_scale: m.noise_scale,
        seed: m.seed,
        // What lies behind glass shows through, but is not bent.
        opacity: m.alpha * (1.0 - 0.85 * m.transmission),
        pattern: m.pattern,
        // Only what has an effect, so that plain surfaces stay plain.
        detail: if m.pattern == 0 { 0.0 } else { m.detail },
        pore: if m.pattern == 0 { 0.0 } else { m.pore },
        wear: m.wear,
        sheen: m.sheen,
        fold_shade: m.fold_shade,
        fold_freq: if m.fold_shade > 0.0 { m.fold_freq } else { 6.0 },
        curl_shade: m.curl_shade,
    }
}
