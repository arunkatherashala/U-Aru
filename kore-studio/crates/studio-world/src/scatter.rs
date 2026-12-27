//! Places of scattered props.

use crate::terrain::{ground, Ground};
use crate::{Cache, Random};
use killer_core::world::{PropPlace, Scatter, Terrain};
use std::collections::HashMap;
use std::sync::Arc;
use studio_core::glam::{Quat, Vec2, Vec3};
use studio_core::Transform;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub transform: Transform,
    pub variant: u32,
}

/// Most pieces of one rule; more would only slow the picture down.
pub const MOST: usize = 20_000;
/// Side of the ground when there is no terrain.
const OPEN: f32 = 100.0;

pub fn places(t: Option<&Terrain>, s: &Scatter) -> Arc<Vec<Place>> {
    static STORE: Cache<(Option<Terrain>, Scatter), Vec<Place>> = Cache::new(32);
    STORE.get(&(t.cloned(), s.clone()), || find(t.map(ground).as_deref(), s))
}

fn at(g: Option<&Ground>, x: f32, z: f32) -> (f32, Vec3) {
    g.map_or((0.0, Vec3::Y), |g| g.at(x, z))
}

fn find(g: Option<&Ground>, s: &Scatter) -> Vec<Place> {
    let side = g.map_or(OPEN, |g| g.def.size);
    let [ax, az, radius] = s.area;
    let round = radius > 0.0;
    let size = if round { std::f32::consts::PI * radius * radius } else { side * side };
    let wanted = ((s.density * size).round() as usize).min(MOST);
    let mut out: Vec<Place> = Vec::new();
    let mut places: Vec<Vec2> = Vec::new();
    // Squares as wide as the least distance: only neighbours can be too near.
    let mut near: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let square = |p: Vec2| ((p.x / s.spacing.max(0.01)).floor() as i32, (p.y / s.spacing.max(0.01)).floor() as i32);
    for i in 0..wanted {
        let mut r = Random::new(s.seed, i as u32);
        // A place that is not allowed is tried elsewhere only when another piece
        // is in the way, so that forbidden ground lowers the number of pieces.
        for _ in 0..6 {
            let (a, b) = (r.unit(), r.unit());
            let p = if round {
                let (sin, cos) = (a * std::f32::consts::TAU).sin_cos();
                Vec2::new(ax, az) + Vec2::new(cos, sin) * radius * b.sqrt()
            } else {
                Vec2::new(a - 0.5, b - 0.5) * side
            };
            if p.abs().max_element() > side * 0.5 {
                break;
            }
            let (height, normal) = at(g, p.x, p.y);
            let slope = normal.y.clamp(-1.0, 1.0).acos().to_degrees();
            let within = |v: f32, r: [f32; 2]| (r[0]..=r[1]).contains(&v);
            let avoided = s.avoid.iter().any(|c| p.distance(Vec2::new(c[0], c[1])) < c[2]);
            if avoided || !within(slope, s.slope) || !within(height, s.level) {
                break;
            }
            let (cx, cz) = square(p);
            let crowded = s.spacing > 0.0
                && (-1..=1)
                    .flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j)))
                    .any(|c| near.get(&c).is_some_and(|l| l.iter().any(|k| places[*k].distance(p) < s.spacing)));
            if crowded {
                continue;
            }
            near.entry((cx, cz)).or_default().push(places.len());
            places.push(p);
            let scale = s.scale[0] + (s.scale[1] - s.scale[0]) * r.unit();
            let turn = Quat::from_rotation_y(r.unit() * std::f32::consts::TAU);
            let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(normal, s.lean.clamp(0.0, 1.0)).normalize());
            let variant = ((r.unit() * s.variants as f32) as u32).min(s.variants - 1);
            let transform = Transform {
                translation: Vec3::new(p.x, height, p.y),
                rotation: lean * turn,
                scale: Vec3::splat(scale),
            };
            out.push(Place { transform, variant });
            break;
        }
    }
    out
}

/// Where a prop set down by hand stands.
pub fn stand(t: Option<&Terrain>, p: &PropPlace) -> Transform {
    let g = t.map(ground);
    let (height, _) = at(g.as_deref(), p.at[0], p.at[1]);
    Transform {
        translation: Vec3::new(p.at[0], height + p.lift, p.at[1]),
        rotation: Quat::from_rotation_y(p.turn.to_radians()),
        scale: Vec3::splat(p.scale),
    }
}
