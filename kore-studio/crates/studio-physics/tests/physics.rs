//! Acceptance tests W6 to W9 and W11, W12 of docs/P5_world.md.

use std::sync::Arc;
use studio_physics::glam::{Quat, Vec2, Vec3};
use studio_physics::{fracture, BodyDef, HeightField, Hull, Kind, Shape, World};

const DT: f32 = 1.0 / 120.0;
const G: f32 = 9.81;

fn floor(friction: f32) -> BodyDef {
    let shape = Shape::cuboid(Vec3::new(60.0, 1.0, 60.0));
    BodyDef { friction, ..BodyDef::new(Kind::Fixed, shape, Vec3::NEG_Y) }
}

fn still_world(sleeping: bool) -> World {
    let mut w = World::default();
    w.sleeping = sleeping;
    w
}

/// One step. Comparisons with NaN are false, so it must not get that far.
fn step(w: &mut World) {
    w.step(DT);
    assert!(w.is_finite(), "a body is nowhere");
}

fn run(w: &mut World, seconds: f32) {
    for _ in 0..(seconds / DT).round() as u32 {
        step(w);
    }
}

struct Rng(u64);
impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

/// Box, sphere, capsule or convex piece of 0.3 to 1 m.
fn mixed(i: usize, r: &mut Rng) -> Shape {
    let s = r.range(0.3, 1.0) * 0.5;
    match i % 4 {
        0 => Shape::cuboid(Vec3::new(s, s * r.range(0.6, 1.0), s)),
        1 => Shape::Sphere { radius: s },
        2 => Shape::Capsule { radius: s * 0.5, half: s * 0.5 },
        _ => {
            let p: Vec<Vec3> =
                (0..14).map(|_| Vec3::new(r.unit() - 0.5, r.unit() - 0.5, r.unit() - 0.5) * 2.0 * s).collect();
            Shape::Convex(Arc::new(Hull::of_points(&p)))
        }
    }
}

fn hilly() -> HeightField {
    let (side, cell) = (81, 0.5);
    let heights = (0..side * side)
        .map(|i| {
            let (x, z) = ((i % side) as f32 * cell - 20.0, (i / side) as f32 * cell - 20.0);
            // A bowl with waves.
            (x * x + z * z) * 0.012 + (x * 0.6).sin() * 0.4 + (z * 0.5).cos() * 0.4
        })
        .collect();
    HeightField { side, heights: Arc::new(heights), origin: Vec2::splat(-20.0), cell }
}

#[test]
fn w6_free_fall() {
    let mut w = World::default();
    let b = w.add(BodyDef::new(Kind::Free, Shape::Sphere { radius: 0.5 }, Vec3::Y * 100.0));
    run(&mut w, 2.0);
    let (fell, want) = (100.0 - w.body(b).position().y, 0.5 * G * 4.0);
    println!("W6 free fall: {fell} m, formula {want}");
    assert!((fell / want - 1.0).abs() <= 0.01);
}

#[test]
fn w6_sliding_stops_after_the_distance_of_the_formula() {
    let mut w = World::default();
    w.add(floor(0.5));
    let shape = Shape::cuboid(Vec3::new(0.5, 0.2, 0.5));
    let v = 6.0;
    let b = w.add(BodyDef { friction: 0.5, velocity: Vec3::X * v, ..BodyDef::new(Kind::Free, shape, Vec3::Y * 0.2) });
    run(&mut w, 4.0);
    let (went, want) = (w.body(b).position().x, v * v / (2.0 * 0.5 * G));
    println!("W6 sliding: {went} m, formula {want}");
    assert!((went / want - 1.0).abs() <= 0.05);
}

#[test]
fn w6_a_sphere_rolls_down_with_five_sevenths() {
    let angle = 20.0f32.to_radians();
    let turn = Quat::from_rotation_z(-angle);
    let mut w = World::default();
    let slope = BodyDef { rotation: turn, friction: 0.8, position: turn * Vec3::NEG_Y, ..floor(0.8) };
    w.add(slope);
    let shape = Shape::Sphere { radius: 0.5 };
    let b = w.add(BodyDef { friction: 0.8, ..BodyDef::new(Kind::Free, shape, turn * (Vec3::Y * 0.5)) });
    let start = w.body(b).position();
    run(&mut w, 2.0);
    let (went, want) = (w.body(b).position().distance(start), 0.5 * 5.0 / 7.0 * G * angle.sin() * 4.0);
    println!("W6 rolling: {went} m, formula {want}");
    assert!((went / want - 1.0).abs() <= 0.05);
}

#[test]
fn w6_bounce_height() {
    for e in [0.5f32, 0.8] {
        let mut w = World::default();
        w.add(floor(0.5));
        let shape = Shape::Sphere { radius: 0.25 };
        let b = w.add(BodyDef { bounce: e, ..BodyDef::new(Kind::Free, shape, Vec3::Y * 2.25) });
        let (mut hit, mut top) = (false, 0.0f32);
        for _ in 0..300 {
            step(&mut w);
            let rising = w.body(b).velocity().y > 0.0;
            hit |= rising;
            if hit && !rising && top > 0.0 {
                break;
            }
            if hit {
                top = top.max(w.body(b).position().y - 0.25);
            }
        }
        println!("W6 bounce {e}: {top} m, formula {}", e * e * 2.0);
        assert!((top / (e * e * 2.0) - 1.0).abs() <= 0.1);
    }
}

#[test]
fn w6_energy_never_rises() {
    let mut w = still_world(false);
    w.add(floor(0.0));
    for (x, z) in [(-6.0, 0.0), (6.0, 0.0), (0.0, -6.0), (0.0, 6.0)] {
        let half = if x == 0.0 { Vec3::new(7.0, 20.0, 1.0) } else { Vec3::new(1.0, 20.0, 7.0) };
        w.add(BodyDef { friction: 0.0, ..BodyDef::new(Kind::Fixed, Shape::cuboid(half), Vec3::new(x, 19.0, z)) });
    }
    let mut r = Rng(7);
    for i in 0..100 {
        let at = Vec3::new((i % 5) as f32 * 1.8 - 3.6, 1.0 + (i / 25) as f32 * 1.6, (i / 5 % 5) as f32 * 1.8 - 3.6);
        let spin = Vec3::new(r.range(-3.0, 3.0), r.range(-3.0, 3.0), r.range(-3.0, 3.0));
        let velocity = Vec3::new(r.range(-3.0, 3.0), 0.0, r.range(-3.0, 3.0));
        w.add(BodyDef { friction: 0.0, spin, velocity, ..BodyDef::new(Kind::Free, mixed(i, &mut r), at) });
    }
    let start = w.energy();
    let (mut least, mut rise) = (start, 0.0f64);
    for _ in 0..1200 {
        step(&mut w);
        let e = w.energy();
        rise = rise.max(e - least);
        least = least.min(e);
    }
    println!("W6 energy: start {start:.0} J, end {:.0} J, largest rise {:.3} %", w.energy(), rise / start * 100.0);
    assert!(rise <= 0.01 * start);
}

#[test]
fn w7_nothing_falls_through_or_stays_inside() {
    let mut w = still_world(false);
    let ground = hilly();
    w.set_terrain(ground.clone(), 0.7);
    let mut r = Rng(11);
    for i in 0..200 {
        let at = Vec3::new((i % 8) as f32 * 1.3 - 4.5, 4.0 + (i / 64) as f32 * 1.4, (i / 8 % 8) as f32 * 1.3 - 4.5);
        let spin = Vec3::new(r.range(-4.0, 4.0), r.range(-4.0, 4.0), r.range(-4.0, 4.0));
        w.add(BodyDef { spin, ..BodyDef::new(Kind::Free, mixed(i, &mut r), at) });
    }
    let mut worst = 0.0f32;
    for s in 0..1200 {
        step(&mut w);
        if s > 600 {
            worst = worst.max(w.deepest_overlap());
        }
    }
    let deepest = w.deepest_overlap();
    for (_, b) in w.bodies() {
        let p = b.position();
        let (h, _) = ground.sample(p.x, p.z).expect("still on the terrain");
        assert!(p.y > h - 0.02, "{p} fell through {h}");
    }
    println!("W7 overlap: {:.2} mm after 10 s, {:.2} mm worst of the last 5 s", deepest * 1e3, worst * 1e3);
    assert!(deepest <= 0.02);
}

#[test]
fn w8_a_stack_of_50_boxes_stands() {
    // Without sleep, so that the solver alone holds it.
    let mut w = still_world(false);
    w.add(floor(0.6));
    let ids: Vec<usize> = (0..50)
        .map(|i| {
            let at = Vec3::Y * (0.5 + i as f32);
            w.add(BodyDef::new(Kind::Free, Shape::cuboid(Vec3::splat(0.5)), at))
        })
        .collect();
    run(&mut w, 10.0);
    let lean = ids.iter().map(|i| {
        (w.body(*i).rotation() * Vec3::Y)
            .cross(Vec3::Y)
            .length()
            .atan2((w.body(*i).rotation() * Vec3::Y).y)
            .to_degrees()
    });
    let lean = lean.fold(0.0, f32::max);
    let top = w.body(ids[49]).position();
    let side = Vec2::new(top.x, top.z).length();
    let speed = ids.iter().map(|i| w.body(*i).velocity().length()).fold(0.0, f32::max);
    let deepest = w.deepest_overlap();
    println!(
        "W8 stack: lean {lean:.4} degrees, side {:.3} mm, top at {:.3} m, overlap {:.2} mm, speed {:.3} mm/s",
        side * 1e3,
        top.y,
        deepest * 1e3,
        speed * 1e3
    );
    assert!(lean <= 1.0 && side <= 0.05 && deepest <= 0.02 && speed <= 0.01);
}

#[test]
fn w9_a_chain_of_10_keeps_its_joints() {
    let mut w = World::default();
    let mut last = None;
    let joints: Vec<usize> = (0..10)
        .map(|i| {
            // Starts sideways and swings down.
            let at = Vec3::new(0.5 + i as f32, 12.0, 0.0);
            let shape = Shape::cuboid(Vec3::new(0.4, 0.1, 0.1));
            let b = w.add(BodyDef::new(Kind::Free, shape, at));
            let j = w.tie(b, last, at - Vec3::X * 0.5, None);
            last = Some(b);
            j
        })
        .collect();
    let mut worst = 0.0f32;
    for _ in 0..1200 {
        step(&mut w);
        worst = joints.iter().map(|j| w.joint_gap(*j)).fold(worst, f32::max);
    }
    println!("W9 chain: widest gap {:.3} mm", worst * 1e3);
    assert!(worst <= 0.01);
}

#[test]
fn w9_a_hinge_keeps_its_axis() {
    let mut w = World::default();
    let door = Shape::cuboid(Vec3::new(0.5, 1.0, 0.03));
    let spin = Vec3::Y * 2.0;
    let b = w.add(BodyDef { spin, ..BodyDef::new(Kind::Free, door, Vec3::new(0.5, 1.0, 0.0)) });
    let j = w.tie(b, None, Vec3::Y, Some(Vec3::Y));
    let ball = Shape::Sphere { radius: 0.2 };
    let hit = BodyDef {
        velocity: Vec3::Z * 6.0,
        density: 900.0,
        ..BodyDef::new(Kind::Free, ball, Vec3::new(0.8, 1.7, -1.5))
    };
    w.add(hit);
    let (mut lean, mut turned) = (0.0f32, 0.0f32);
    for _ in 0..1200 {
        step(&mut w);
        lean = lean.max(w.joint_lean(j).to_degrees());
        turned = turned.max(w.body(b).rotation().to_scaled_axis().y.abs().to_degrees());
    }
    println!("W9 hinge: leans {lean:.4} degrees, turned {turned:.0} degrees");
    assert!(lean <= 1.0 && turned > 30.0);
}

#[test]
fn w9_pendulum_period() {
    let mut w = World::default();
    let (length, r) = (2.0, 0.1);
    let angle = 5.0f32.to_radians();
    let at = Vec3::new(angle.sin(), -angle.cos(), 0.0) * length;
    let b = w.add(BodyDef::new(Kind::Free, Shape::Sphere { radius: r }, at));
    w.tie(b, None, Vec3::ZERO, None);
    let (mut crossings, mut before) = (Vec::new(), at.x);
    for i in 1..2400 {
        step(&mut w);
        let x = w.body(b).position().x;
        if before > 0.0 && x <= 0.0 {
            crossings.push((i as f32 - x / (x - before)) * DT);
        }
        before = x;
    }
    let period = (crossings[crossings.len() - 1] - crossings[0]) / (crossings.len() - 1) as f32;
    let want = std::f32::consts::TAU * ((length * length + 0.4 * r * r) / (G * length)).sqrt();
    println!("W9 pendulum: {period} s, formula {want}");
    assert!((period / want - 1.0).abs() <= 0.02);
}

/// The wall of the demo, broken into pieces and standing on the floor.
fn wall(w: &mut World, asleep: bool) -> Vec<(usize, Vec3)> {
    let size = Vec3::new(4.0, 2.4, 0.4);
    fracture::pieces(size, 40, 5)
        .into_iter()
        .map(|h| {
            let at = Vec3::Y * 1.2;
            let i =
                w.add(BodyDef { asleep, friction: 0.7, ..BodyDef::new(Kind::Free, Shape::Convex(Arc::new(h)), at) });
            (i, w.body(i).position())
        })
        .collect()
}

#[test]
fn w11_an_untouched_broken_wall_stands() {
    let mut moved = [0.0f32; 2];
    for (k, asleep) in [(0, false), (1, true)] {
        let mut w = still_world(asleep);
        w.add(floor(0.7));
        let pieces = wall(&mut w, asleep);
        run(&mut w, 2.0);
        moved[k] = pieces.iter().map(|(i, at)| w.body(*i).position().distance(*at)).fold(0.0, f32::max);
    }
    println!("W11 wall: pieces moved {:.2} mm awake, {:.2} mm asleep", moved[0] * 1e3, moved[1] * 1e3);
    assert!(moved[0] <= 0.01 && moved[1] == 0.0);
}

#[test]
fn a_ball_wakes_and_breaks_the_wall() {
    let mut w = World::default();
    w.add(floor(0.7));
    let pieces = wall(&mut w, true);
    let ball = Shape::Sphere { radius: 0.7 };
    let hit = BodyDef {
        velocity: Vec3::Z * 12.0,
        density: 2500.0,
        ..BodyDef::new(Kind::Free, ball, Vec3::new(0.2, 1.1, -4.0))
    };
    w.add(hit);
    run(&mut w, 0.2);
    assert!(pieces.iter().all(|(i, _)| w.body(*i).is_asleep()), "not hit yet");
    run(&mut w, 5.0);
    let fell = pieces.iter().filter(|(i, at)| w.body(*i).position().distance(*at) > 0.3).count();
    assert!(fell > 10, "{fell} pieces moved");
    assert!(w.deepest_overlap() <= 0.02, "{}", w.deepest_overlap());
}

/// Edges of long pieces that cross each other were once missed, and the pieces
/// stuck up to 38 cm deep in each other.
#[test]
fn pieces_of_many_walls_do_not_stay_in_each_other() {
    let mut worst = 0.0f32;
    for seed in 0..30 {
        let mut w = World::default();
        w.add(floor(0.7));
        // Every second wall breaks into long thin pieces.
        let (size, count, turn) = if seed % 2 == 1 {
            (Vec3::new(8.0, 0.45, 2.6), 40, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
        } else {
            (Vec3::new(8.0, 2.6, 0.45), 60, Quat::IDENTITY)
        };
        for h in fracture::pieces(size, count, seed) {
            let shape = Shape::Convex(Arc::new(h));
            let piece = BodyDef::new(Kind::Free, shape, Vec3::Y * 1.3);
            w.add(BodyDef { asleep: true, friction: 0.7, density: 900.0, rotation: turn, ..piece });
        }
        for k in 0..3 {
            let at = Vec3::new(k as f32 * 2.1 - 2.1, 0.9, -4.0 - k as f32);
            let ball = BodyDef::new(Kind::Free, Shape::Sphere { radius: 0.85 }, at);
            w.add(BodyDef { velocity: Vec3::Z * 11.0, density: 900.0, bounce: 0.15, ..ball });
        }
        run(&mut w, 6.0);
        worst = worst.max(w.deepest_overlap());
    }
    println!("30 broken walls: overlap {:.2} mm", worst * 1e3);
    assert!(worst <= 0.02);
}

#[test]
fn a_moved_body_pushes_others_and_ends_where_it_was_told() {
    let mut w = World::default();
    w.add(floor(0.5));
    let push = w.add(BodyDef::new(Kind::Moved, Shape::cuboid(Vec3::splat(0.5)), Vec3::new(-2.0, 0.5, 0.0)));
    let b = w.add(BodyDef::new(Kind::Free, Shape::cuboid(Vec3::splat(0.4)), Vec3::new(0.0, 0.4, 0.0)));
    for i in 1..=240 {
        w.move_to(push, Vec3::new(-2.0 + i as f32 / 60.0, 0.5, 0.0), Quat::IDENTITY);
        step(&mut w);
    }
    assert!((w.body(push).position().x - 2.0).abs() < 1e-3);
    assert!(w.body(b).position().x > 2.85, "{}", w.body(b).position());
}

fn heap(count: usize) -> World {
    let mut w = still_world(false);
    w.set_terrain(hilly(), 0.7);
    let mut r = Rng(3);
    for i in 0..count {
        let at = Vec3::new((i % 12) as f32 * 1.1 - 6.0, 4.0 + (i / 144) as f32 * 1.2, (i / 12 % 12) as f32 * 1.1 - 6.0);
        w.add(BodyDef::new(Kind::Free, mixed(i, &mut r), at));
    }
    w
}

#[test]
fn w5_the_same_steps_give_the_same_bits() {
    let state = || {
        let mut w = heap(150);
        run(&mut w, 3.0);
        w.bodies().map(|(_, b)| (b.position().to_array(), b.rotation().to_array())).collect::<Vec<_>>()
    };
    assert_eq!(format!("{:?}", state()), format!("{:?}", state()));
}

/// `cargo test --release -p studio-physics -- --ignored --nocapture`
#[test]
#[ignore = "measures time; run in release"]
fn w12_speed_of_1000_bodies() {
    let mut w = heap(1000);
    run(&mut w, 4.0);
    let mut times: Vec<f64> = (0..600)
        .map(|_| {
            let t = std::time::Instant::now();
            w.step(DT);
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    assert!(w.is_finite());
    times.sort_by(f64::total_cmp);
    let (median, p95) = (times[300], times[570]);
    let careful = if w.is_careful() { "short" } else { "normal" };
    println!(
        "W12 1000 bodies, {} contact points, {careful} steps: median {median:.2} ms, p95 {p95:.2} ms, fastest {:.2} ms",
        w.contact_count(),
        times[0]
    );
    assert!(median <= 8.0 && p95 <= 16.0);
}
