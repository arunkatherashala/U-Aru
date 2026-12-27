//! The world in the copy of a project that is made for one picture.

use crate::terrain::ground;
use crate::{props, scatter, sky, weather, Cache};
use killer_core::world::{Terrain, Water, Weather, WorldDef};
use std::sync::Arc;
use studio_core::glam::Vec3;
use studio_core::{
    AssetId, Atmosphere, Background, Light, LightKind, Material, MeshAsset, Node, NodeId, NodeKind, Primitive, Project,
    RenderSettings, Transform,
};

/// Ids of shown meshes lie far above those of the project. A mesh has the same
/// id in every picture, so the graphics card gets it once.
const TERRAIN: u64 = 1 << 40;
const PROPS: u64 = 1 << 41;
const WATER: u64 = 1 << 42;
const WEATHER: u64 = WATER + 1;
const LAYERS: u64 = 64;

/// Puts terrain, sky, props and weather into a posed copy, as they are `t`
/// seconds into the film. Bodies need nothing here: they move by their clip.
pub fn show(p: &mut Project, t: f32) {
    let w = p.shared_world();
    let empty =
        w.terrain.is_none() && w.sky.is_none() && w.scatters.is_empty() && w.props.is_empty() && w.weather.is_empty();
    if empty {
        return;
    }
    let camera = p.render_camera().map(|(id, _)| p.scene().world(id).w_axis.truncate());
    let eye = camera.unwrap_or(Vec3::Y * 2.0);
    if let Some(s) = &w.sky {
        show_sky(p, s);
    }
    if let Some(t) = &w.terrain {
        show_terrain(p, t, eye);
    }
    show_props(p, &w);
    for (i, w) in w.weather.iter().enumerate() {
        show_weather(p, w, i as u64, t, eye);
    }
}

fn group(p: &mut Project, name: &str) -> NodeId {
    p.show_node(None, Node::new(name, NodeKind::Group))
}

fn object(p: &mut Project, parent: NodeId, name: &str, mesh: AssetId, material: AssetId, t: Transform) {
    p.show_node(Some(parent), Node::new(name, NodeKind::Mesh { mesh, material }).with_transform(t));
}

fn show_sky(p: &mut Project, s: &killer_core::world::Sky) {
    let l = sky::look(s);
    p.show_settings(RenderSettings {
        background: Background::Vertical { top: l.zenith, bottom: l.horizon },
        ambient: l.ambient,
        env_top: l.zenith,
        env_horizon: l.horizon,
        env_bottom: l.ground,
        env_intensity: l.reflections,
        atmosphere: Some(Atmosphere { sky: true, fog: s.fog, fog_start: s.fog_start, stars: s.stars }),
        ..*p.settings()
    });
    // The first sun of the scene becomes the light of this sky.
    let sun = p.scene().walk().into_iter().filter(|v| v.visible).find_map(|v| match p.scene().get(v.id)?.kind {
        NodeKind::Light(l) if l.kind == LightKind::Directional && l.casts_shadow => Some((v.id, l)),
        _ => None,
    });
    let light = Light { color: l.light, intensity: l.light_power, ..sun.map_or(Light::default(), |(_, l)| l) };
    let place = Transform::looking_at(l.to_light * 30.0, Vec3::ZERO);
    match sun {
        Some((id, _)) => {
            let above = p.scene().parent_world(id);
            let local = Transform::from_matrix(&(above.inverse() * place.matrix()));
            p.show_light(id, light, local);
        }
        None => {
            p.show_node(None, Node::new("Sun of the sky", NodeKind::Light(light)).with_transform(place));
        }
    }
}

fn show_terrain(p: &mut Project, t: &Terrain, eye: Vec3) {
    let g = ground(t);
    let parent = group(p, &t.name);
    let materials: Vec<AssetId> = g
        .def
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| {
            p.show_material(Material {
                name: l.name.clone(),
                color: l.color,
                roughness: l.roughness,
                variation: l.variation,
                specular: 0.2,
                ao: 0.1,
                normal_strength: 0.35,
                noise_scale: 9.0,
                seed: i as f32,
                ..Material::default()
            })
        })
        .collect();
    let side = g.chunks_per_side();
    let chunks = g.build_all(|cx, cz| g.step(cx, cz, eye));
    for (i, parts) in chunks.iter().enumerate() {
        for (layer, mesh) in parts.iter() {
            let id = AssetId(TERRAIN + i as u64 * LAYERS + (*layer as u64).min(LAYERS - 1));
            p.show_mesh_at(id, mesh.clone());
            let name = format!("Ground {} {}", i as u32 % side, i as u32 / side);
            object(p, parent, &name, id, materials[*layer], Transform::default());
        }
    }
    if let Some(w) = &t.water {
        show_water(p, parent, w, t.size);
    }
}

fn show_water(p: &mut Project, parent: NodeId, w: &Water, size: f32) {
    static STORE: Cache<u32, Arc<MeshAsset>> = Cache::new(4);
    let mesh =
        STORE.get(&size.to_bits(), || Arc::new(MeshAsset::primitive(Primitive::Plane { size, subdivisions: 8 })));
    let id = AssetId(WATER);
    p.show_mesh_at(id, (*mesh).clone());
    let material = p.show_material(Material {
        name: "water".into(),
        color: w.color,
        roughness: w.roughness,
        specular: 0.9,
        clearcoat: 1.0,
        normal_strength: 0.12,
        noise_scale: size * 0.4,
        ..Material::default()
    });
    object(p, parent, "Water", id, material, Transform::at(Vec3::Y * w.level));
}

fn show_props(p: &mut Project, w: &WorldDef) {
    // Number of each prop in the order of names, for lasting ids.
    let mut names: Vec<&str> = w.scatters.iter().map(|s| &*s.prop).chain(w.props.iter().map(|q| &*q.prop)).collect();
    names.sort_unstable();
    names.dedup();
    // Mesh and material of each part, looked up once per picture and shape.
    type Shown = ((usize, u32), Vec<(AssetId, AssetId)>);
    let mut known: Vec<Shown> = Vec::new();
    let mut put = |p: &mut Project, parent: NodeId, name: &str, prop: &str, variant: u32, t: Transform| {
        let key = (names.binary_search(&prop).unwrap_or(0), variant);
        let i = known.iter().position(|(k, _)| *k == key).unwrap_or_else(|| {
            let made = props::prop(prop, variant);
            let parts = made.parts.iter().enumerate().map(|(i, (paint, mesh))| {
                let own = (key.0 as u64) << 20 | u64::from(variant % 1024) << 10 | (i as u64).min(1023);
                p.show_mesh_at(AssetId(PROPS + own), mesh.clone());
                (AssetId(PROPS + own), p.show_material(paint.clone()))
            });
            known.push((key, parts.collect()));
            known.len() - 1
        });
        for (mesh, material) in &known[i].1 {
            object(p, parent, name, *mesh, *material, t);
        }
    };
    for s in &w.scatters {
        let parent = group(p, &s.name);
        for place in scatter::places(w.terrain.as_ref(), s).iter() {
            put(p, parent, &s.prop, &s.prop, place.variant, place.transform);
        }
    }
    for q in &w.props {
        let parent = group(p, &q.name);
        put(p, parent, &q.name, &q.prop, q.variant, scatter::stand(w.terrain.as_ref(), q));
    }
}

fn show_weather(p: &mut Project, w: &Weather, number: u64, t: f32, eye: Vec3) {
    let data = weather::mesh(w, t, eye);
    if data.indices.is_empty() {
        return;
    }
    let Ok(mesh) = MeshAsset::imported(&w.preset, data) else { return };
    let id = AssetId(WEATHER + number);
    p.show_mesh_at(id, Arc::new(mesh));
    let material = p.show_material(Material {
        name: w.preset.clone(),
        color: w.color,
        emissive: w.color.map(|c| c * 0.35),
        roughness: 0.6,
        ..Material::default()
    });
    let parent = group(p, &w.preset);
    object(p, parent, &w.preset, id, material, Transform::default());
}
