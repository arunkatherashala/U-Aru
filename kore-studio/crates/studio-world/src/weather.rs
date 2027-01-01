//! Rain and snow: where every piece is at a moment.
//!
//! The places follow from the time alone, without steps, so any frame can be
//! asked for first. They are drawn by the particle system of the renderer: the
//! pieces become [`sprites`] (merge wave 2; before, [`mesh`] drew them as one
//! stand-in mesh, which is kept for tools that have no sprite path).

use crate::Random;
use killer_core::world::Weather;
use studio_core::glam::Vec3;
use studio_core::particles::Sprite;
use studio_core::MeshData;

/// The pieces around `eye`, `t` seconds after the start of the film. Empty
/// when it is not falling then.
pub fn pieces(w: &Weather, t: f32, eye: Vec3) -> Vec<Vec3> {
    let local = t - w.start;
    if local < 0.0 || (w.seconds > 0.0 && local > w.seconds) {
        return Vec::new();
    }
    let (side, tall) = (w.area[0], w.area[1]);
    // The box moves with the camera but the pieces do not: they come in on the
    // side where others leave.
    let wrap = |v: f32, middle: f32, size: f32| middle + (v - middle + size * 0.5).rem_euclid(size) - size * 0.5;
    (0..w.count)
        .map(|i| {
            let mut r = Random::new(w.seed, i);
            let (x, y, z) = (r.unit() * side, r.unit() * tall, r.unit() * side);
            let (speed, phase) = (0.85 + 0.3 * r.unit(), r.unit() * std::f32::consts::TAU);
            let sway = (local * (1.3 + phase * 0.2) + phase).sin() * w.sway;
            let sway_z = (local * (1.1 + phase * 0.15) + phase * 2.0).cos() * w.sway;
            Vec3::new(
                wrap(x + w.wind[0] * local, eye.x, side) + sway,
                wrap(y - w.fall * speed * local, eye.y, tall),
                wrap(z + w.wind[1] * local, eye.z, side) + sway_z,
            )
        })
        .collect()
}

/// All pieces as one mesh: two crossed strips along the way they fall.
pub fn mesh(w: &Weather, t: f32, eye: Vec3) -> MeshData {
    let fall = Vec3::new(w.wind[0], -w.fall, w.wind[1]).normalize_or(Vec3::NEG_Y);
    let (a, b) = fall.any_orthonormal_pair();
    let along = fall * (w.size[1] * 0.5);
    let mut m = MeshData::default();
    for p in pieces(w, t, eye) {
        for (side, normal) in [(a, b), (b, a)] {
            let (side, first) = (side * (w.size[0] * 0.5), m.positions.len() as u32);
            for c in [p - side - along, p + side - along, p + side + along, p - side + along] {
                m.positions.push(c.to_array());
                m.normals.push(normal.to_array());
                m.uvs.push([0.0; 2]);
            }
            m.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    m.fix_winding();
    m
}

fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// All pieces as particles: a thin piece is a spark stretched along its way, a
/// round one a soft flake. Same places as [`pieces`].
pub fn sprites(w: &Weather, t: f32, eye: Vec3) -> Vec<Sprite> {
    let fall = Vec3::new(w.wind[0], -w.fall, w.wind[1]).normalize_or(Vec3::NEG_Y);
    let half = fall * (w.size[1] * 0.5);
    let look = if w.size[1] > 3.0 * w.size[0] { 2.0 } else { 0.0 };
    let [r, g, b] = w.color.map(linear);
    pieces(w, t, eye)
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let mut dice = Random::new(w.seed, i as u32 + 0x5eed);
            [
                [p.x, p.y, p.z, w.size[0] * 0.5],
                [r, g, b, 0.75],
                [half.x, half.y, half.z, dice.unit() * std::f32::consts::TAU],
                [look, 0.0, 0.5, dice.unit()],
            ]
        })
        .collect()
}
