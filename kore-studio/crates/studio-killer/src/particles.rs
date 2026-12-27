//! Puts the particles of running emitters into a posed copy.

use std::sync::Arc;
use studio_core::glam::Vec3;
use studio_core::particles::{emit, tail, Place, Surface};
use studio_core::timeline::EffectKind;
use studio_core::{NodeId, NodeKind, Project};

pub(crate) fn show(p: &mut Project, t: f32) {
    let timeline = p.shared_timeline();
    let mut sprites = Vec::new();
    for e in &timeline.effects {
        let EffectKind::Emitter { recipe, scale, strength } = &e.kind else { continue };
        // The script was checked when it was loaded; a recipe that is gone since shows nothing.
        let Ok(layers) = killer_vm::content::recipe(&timeline.recipes, recipe) else { continue };
        let local = t - e.start;
        // The last particles live on after the emitter has stopped.
        if !(0.0..=e.seconds + tail(layers)).contains(&local) {
            continue;
        }
        let follow = e.follow.map(NodeId);
        let base = follow.map_or(Vec3::ZERO, |n| p.scene().world(n).w_axis.truncate());
        let surface = layers.iter().any(|l| l.from == studio_core::particles::From::Surface);
        let surface = follow.filter(|_| surface).map(|n| surface_of(p, n));
        let at = (base + Vec3::from_array(e.at)).to_array();
        let place = Place { at, scale: *scale, strength: *strength, surface: surface.as_ref() };
        emit(layers, e.seed, local, e.seconds, &place, &mut sprites);
    }
    if !sprites.is_empty() {
        Arc::make_mut(&mut p.shown.sprites).extend(sprites);
    }
}

/// All triangles of a node and what is below it.
fn surface_of(p: &Project, node: NodeId) -> Surface {
    let mut corners = Vec::new();
    for id in p.scene().descendants(node) {
        let Some(NodeKind::Mesh { mesh, .. }) = p.scene().get(id).map(|n| n.kind) else { continue };
        let Some(asset) = p.meshes().get(&mesh) else { continue };
        let world = p.scene().world(id);
        let place = |i: u32| world.transform_point3(Vec3::from_array(asset.data.positions[i as usize])).to_array();
        corners.extend(asset.data.indices.chunks_exact(3).map(|t| [place(t[0]), place(t[1]), place(t[2])]));
    }
    Surface::new(corners)
}

#[cfg(test)]
mod tests {
    use crate::film::frame_at;
    use studio_core::glam::Vec3;

    const FILM: &str = r#"
        let rock = studio.object("Rock", shape = "cube", size = 2, at = [5, 1, 0])
        studio.emitter("glow", "skin", from = "surface", rate = 400, speed = 0, life = 1)
        studio.effect("Glow", emitter = "glow", of = rock, start = 1, for = 2, seed = 4)
        studio.effect("Boom", emitter = "explosion", at = [0, 1, 0], start = 2, for = 1, seed = 4, scale = 0.5)
        let cam = studio.stage_camera("Cam", at = [0, 1, 9], shutter = 180)
        clip "pan" { track position of cam { key 0, [0, 1, 9]  key 4, [4, 1, 9] } }
        movie { shot "a" { duration 4  camera cam  play "pan" } }
    "#;

    #[test]
    fn emitters_run_in_their_time_and_leave_the_project_alone() {
        let p = crate::project_from_script(FILM).unwrap();
        let count = |t: f32| frame_at(&p, t).first.shown.sprites.len();
        assert_eq!(count(0.5), 0);
        assert!((350..=401).contains(&count(1.99)), "{}", count(1.99));
        assert!(count(2.3) > 600);
        // On the surface of the cube.
        let f = frame_at(&p, 1.8).first;
        for s in f.shown.sprites.iter() {
            let d = (Vec3::new(s[0][0], s[0][1], s[0][2]) - Vec3::new(5.0, 1.0, 0.0)).abs();
            assert!((d.max_element() - 1.0).abs() < 1e-4, "{d}");
        }
        assert_eq!(p.shown, Default::default());
        assert_eq!(frame_at(&p, 2.3), frame_at(&p, 2.3));
    }

    #[test]
    fn the_open_shutter_knows_where_the_camera_was() {
        let p = crate::project_from_script(FILM).unwrap();
        let f = frame_at(&p, 2.0).first;
        let (before, _) = f.shown.camera_before.unwrap();
        // Half a frame of 1/30 s at 1 m/s.
        assert!((before.w_axis.x - (2.0 - 0.5 / 30.0)).abs() < 1e-4, "{before}");
    }
}
