//! Offscreen tests on the default adapter.

use std::sync::Arc;
use studio_core::glam::{Vec2, Vec3};
use studio_core::testkit::{heavy_project, sample_project};
use studio_core::view::{OrbitCamera, View};
use studio_core::{
    AssetId, Command, Light, LightKind, Material, MeshAsset, Node, NodeId, NodeKind, Primitive, Project, Subtree,
    Transform,
};
use studio_render::{AdapterChoice, Image, Offscreen, Overlay, RenderError};

const SIZE: (u32, u32) = (320, 240);

fn offscreen() -> Offscreen {
    Offscreen::new(AdapterChoice::default()).unwrap()
}

fn luma(p: [u8; 3]) -> f32 {
    p[0] as f32 * 0.3 + p[1] as f32 * 0.6 + p[2] as f32 * 0.1
}

/// Mean brightness of the 5x5 pixels around the place where `at` appears.
fn brightness(i: &Image, v: &View, at: Vec3) -> f32 {
    let uv = v.project(at).unwrap();
    let c = uv * Vec2::new(i.width as f32, i.height as f32);
    let mut sum = 0.0;
    for y in -2..=2 {
        for x in -2..=2 {
            sum += luma(i.pixel((c.x as i32 + x) as u32, (c.y as i32 + y) as u32));
        }
    }
    sum / 25.0
}

/// Camera high above, floor, a cube and a sun from the upper left.
fn shadow_scene() -> (Project, View) {
    let mut p = sample_project("shadow");
    let sun = Transform::looking_at(Vec3::new(-4.0, 6.0, 0.0), Vec3::ZERO);
    Command::Batch(vec![
        Command::SetVisible { node: NodeId(3), to: false },
        Command::SetTransform { node: NodeId(2), to: Transform::at(Vec3::new(0.0, 0.5, 0.0)) },
        Command::SetTransform { node: NodeId(4), to: sun },
    ])
    .apply(&mut p)
    .unwrap();
    let c = OrbitCamera { target: Vec3::ZERO, yaw: 0.0, pitch: 1.4, distance: 7.0, fov_y_degrees: 40.0 };
    (p, c.view(SIZE.0 as f32 / SIZE.1 as f32))
}

#[test]
fn b7_a_shadow_falls_away_from_the_sun() {
    let (mut p, v) = shadow_scene();
    let mut r = offscreen();
    let i = r.render(&p, &v, SIZE, &Overlay::default()).unwrap();
    // The light comes from -X, so the shadow lies on the +X side of the cube.
    let (lit, dark) = (Vec3::new(-0.9, 0.0, 0.0), Vec3::new(0.8, 0.0, 0.0));
    let (a, b) = (brightness(&i, &v, lit), brightness(&i, &v, dark));
    assert!(a > b * 1.25, "lit {a}, shadow {b}");
    // Without the cube both places look the same.
    Command::SetVisible { node: NodeId(2), to: false }.apply(&mut p).unwrap();
    let i = r.render(&p, &v, SIZE, &Overlay::default()).unwrap();
    let (a, b) = (brightness(&i, &v, lit), brightness(&i, &v, dark));
    assert!((a - b).abs() < 6.0, "no caster: {a} and {b}");
}

/// One sphere of the given material in front of the camera, light from behind it.
fn sphere_picture(r: &mut Offscreen, m: Material, light: Light) -> Image {
    let mut p = Project::new("sphere");
    let sphere = Primitive::Sphere { radius: 1.0, segments: 96, rings: 48 };
    let add = |id: u64, n: Node| Command::Insert {
        parent: None,
        index: id as usize - 1,
        tree: Subtree::single(NodeId(id), n),
    };
    let nodes = [
        add(1, Node::new("s", NodeKind::Mesh { mesh: AssetId(1), material: AssetId(2) })),
        add(
            2,
            Node::new("l", NodeKind::Light(light))
                .with_transform(Transform::looking_at(Vec3::new(2.0, 2.0, 5.0), Vec3::ZERO)),
        ),
    ];
    let assets = [
        Command::PutMesh { id: AssetId(1), to: Some(Arc::new(MeshAsset::primitive(sphere))) },
        Command::PutMaterial { id: AssetId(2), to: Some(m) },
    ];
    Command::Batch(assets.into_iter().chain(nodes).collect()).apply(&mut p).unwrap();
    let c = OrbitCamera { target: Vec3::ZERO, yaw: 0.0, pitch: 0.0, distance: 4.0, fov_y_degrees: 40.0 };
    r.render(&p, &c.view(1.0), (200, 200), &Overlay::default()).unwrap()
}

#[test]
fn b7_highlight_and_no_broken_pixels() {
    let mut r = offscreen();
    let peak = |i: &Image| i.rgb.chunks_exact(3).map(|p| luma([p[0], p[1], p[2]])).fold(0.0, f32::max);
    let red = |roughness| Material { roughness, ..Material::colored("m", [0.5, 0.05, 0.05]) };
    for kind in [LightKind::Directional, LightKind::Point] {
        // A lamp has faded to about a third at this distance.
        let intensity = if kind == LightKind::Point { 4.5 } else { 1.5 };
        let light = Light { kind, intensity, ..Light::default() };
        let (glossy, rough) = (sphere_picture(&mut r, red(0.15), light), sphere_picture(&mut r, red(1.0), light));
        assert!(peak(&glossy) > peak(&rough) + 40.0, "{kind:?}: {} and {}", peak(&glossy), peak(&rough));
    }
    // Extreme settings: a NaN would come out black inside the lit half.
    for (metallic, roughness, detail) in [(0.0, 0.0, 0.0), (1.0, 0.0, 1.0), (1.0, 1.0, 1.0), (0.0, 1.0, 1.0)] {
        let m = Material {
            metallic,
            roughness,
            clearcoat: 1.0,
            subsurface: 1.0,
            normal_strength: detail,
            variation: detail,
            ..Material::colored("m", [0.9; 3])
        };
        let i = sphere_picture(&mut r, m, Light::default());
        for y in 60..140 {
            for x in 60..140 {
                assert!(luma(i.pixel(x, y)) > 8.0, "metal {metallic} rough {roughness}: black pixel at {x},{y}");
            }
        }
    }
}

#[test]
fn the_same_project_gives_the_same_picture() {
    let p = sample_project("same");
    let a = offscreen().render_camera(&p, SIZE).unwrap();
    let mut other = offscreen();
    // Another project first: nothing of it may stay behind.
    other.render_camera(&heavy_project(5_000), SIZE).unwrap();
    let b = other.render_camera(&p, SIZE).unwrap();
    assert!(a == b);
}

#[test]
fn outline_and_grid_are_editor_only() {
    let p = sample_project("overlay");
    let mut r = offscreen();
    let v = OrbitCamera::default().view(SIZE.0 as f32 / SIZE.1 as f32);
    let plain = r.render(&p, &v, SIZE, &Overlay::default()).unwrap();
    let selected = r.render(&p, &v, SIZE, &Overlay { selected: vec![NodeId(2)], grid: false }).unwrap();
    let changed: Vec<[u8; 3]> = (0..SIZE.0 * SIZE.1)
        .map(|i| (i % SIZE.0, i / SIZE.0))
        .filter(|(x, y)| plain.pixel(*x, *y) != selected.pixel(*x, *y))
        .map(|(x, y)| selected.pixel(x, y))
        .collect();
    assert!(changed.len() > 100 && changed.len() < 3000, "{}", changed.len());
    assert!(changed.iter().filter(|c| c[0] > 180 && c[2] < 150).count() * 2 > changed.len(), "orange");
    let grid = r.render(&p, &v, SIZE, &Overlay { grid: true, selected: Vec::new() }).unwrap();
    assert!(grid != plain);
}

#[test]
fn odd_projects_do_not_fail() {
    let mut r = offscreen();
    let v = OrbitCamera::default().view(1.0);
    r.render(&Project::new("empty"), &v, (33, 7), &Overlay { grid: true, selected: vec![NodeId(9)] }).unwrap();
    assert!(matches!(r.render_camera(&Project::new("x"), SIZE), Err(RenderError::NoCamera)));
    assert!(matches!(r.render_camera(&sample_project("x"), (0, 5)), Err(RenderError::Size(0, 5))));
    // Mirrored, flattened and more lights than the shader holds.
    let mut p = sample_project("odd");
    let flat = Transform { scale: Vec3::new(-1.0, 0.0, 1.0), ..Default::default() };
    Command::SetTransform { node: NodeId(2), to: flat }.apply(&mut p).unwrap();
    for i in 0..12 {
        let light = Light { kind: LightKind::Point, ..Light::default() };
        let id = p.scene().next_id();
        Command::Insert {
            parent: None,
            index: 0,
            tree: Subtree::single(id, Node::new(format!("L{i}"), NodeKind::Light(light))),
        }
        .apply(&mut p)
        .unwrap();
    }
    let stats = r.draw(&p, &v, SIZE, &Overlay::default()).unwrap();
    assert_eq!(stats.lights_dropped, 5);
}

#[test]
fn a_mirrored_node_is_lit_like_the_original() {
    let mut r = offscreen();
    let mut p = sample_project("mirror");
    let v = OrbitCamera { target: Vec3::new(0.7, 0.5, 0.3), ..OrbitCamera::default() };
    let view = v.view(SIZE.0 as f32 / SIZE.1 as f32);
    let a = r.render(&p, &view, SIZE, &Overlay::default()).unwrap();
    let to = Transform { scale: Vec3::new(-1.0, 1.0, 1.0), ..p.scene().get(NodeId(3)).unwrap().transform };
    Command::SetTransform { node: NodeId(3), to }.apply(&mut p).unwrap();
    let b = r.render(&p, &view, SIZE, &Overlay::default()).unwrap();
    // A sphere is its own mirror image, up to its tessellation.
    let at = Vec3::new(0.7, 0.9, 0.5);
    assert!((brightness(&a, &view, at) - brightness(&b, &view, at)).abs() < 4.0);
}

/// A red, a blue and a pane sphere in line with the camera; `order` is their order in the scene.
fn pane_picture(r: &mut Offscreen, opacity: f32, pane_shown: bool, order: [usize; 3]) -> Image {
    let mut p = Project::new("pane");
    let sphere = Primitive::Sphere { radius: 1.0, segments: 48, rings: 24 };
    let mut c = vec![Command::PutMesh { id: AssetId(1), to: Some(Arc::new(MeshAsset::primitive(sphere))) }];
    let pane = |color, opacity| Material { opacity, ..Material::colored("m", color) };
    let surfaces = [pane([0.8, 0.0, 0.0], 1.0), pane([0.0, 0.0, 0.8], opacity), pane([0.0, 0.8, 0.0], opacity)];
    for (k, m) in surfaces.into_iter().enumerate() {
        c.push(Command::PutMaterial { id: AssetId(2 + k as u64), to: Some(m) });
    }
    let sun = Transform::looking_at(Vec3::new(1.0, 2.0, 5.0), Vec3::ZERO);
    let add = |index, n| Command::Insert { parent: None, index, tree: Subtree::single(NodeId(index as u64 + 1), n) };
    c.push(add(0, Node::new("sun", NodeKind::Light(Light::default())).with_transform(sun)));
    for (at, k) in order.into_iter().enumerate() {
        let mut n = Node::new(format!("s{k}"), NodeKind::Mesh { mesh: AssetId(1), material: AssetId(2 + k as u64) })
            .with_transform(Transform::at(Vec3::new(0.0, 0.0, -3.0 + 3.0 * k as f32)));
        n.visible = k == 0 || pane_shown;
        c.push(add(at + 1, n));
    }
    Command::Batch(c).apply(&mut p).unwrap();
    let c = OrbitCamera { target: Vec3::ZERO, yaw: 0.0, pitch: 0.0, distance: 9.0, fov_y_degrees: 40.0 };
    r.render(&p, &c.view(1.0), (120, 120), &Overlay::default()).unwrap()
}

#[test]
fn see_through_surfaces_show_what_is_behind_them() {
    let mut r = offscreen();
    let mid = |i: &Image| i.pixel(60, 60).map(i32::from);
    let solid = mid(&pane_picture(&mut r, 1.0, true, [0, 1, 2]));
    let glass = mid(&pane_picture(&mut r, 0.4, true, [0, 1, 2]));
    let gone = pane_picture(&mut r, 0.0, true, [0, 1, 2]);
    let without = pane_picture(&mut r, 0.4, false, [0, 1, 2]);
    println!("solid {solid:?}, glass {glass:?}, without {:?}", mid(&without));
    assert!(solid[1] > solid[0] + 60, "the front sphere hides the others: {solid:?}");
    assert!(glass[0] > solid[0] + 30 && glass[1] > mid(&without)[1] + 30, "both show: {glass:?}");
    // Nothing is left of a fully clear surface, not even its shadow.
    let most = gone.rgb.iter().zip(&without.rgb).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(most <= 1, "a clear surface changes the picture by {most}");
}

#[test]
fn see_through_surfaces_do_not_depend_on_their_order_in_the_scene() {
    let mut r = offscreen();
    let first = pane_picture(&mut r, 0.4, true, [0, 1, 2]);
    for order in [[2, 1, 0], [1, 2, 0], [2, 0, 1]] {
        assert!(pane_picture(&mut r, 0.4, true, order).rgb == first.rgb, "{order:?}");
    }
}

#[test]
fn every_surface_finish_shows_and_none_breaks() {
    let mut r = offscreen();
    let light = Light { intensity: 1.5, ..Light::default() };
    let plain = || Material { normal_strength: 0.4, ..Material::colored("m", [0.5, 0.45, 0.4]) };
    let none = sphere_picture(&mut r, plain(), light);
    let names = studio_core::asset::PATTERN_NAMES;
    // The studio floor is not painted on a surface: see `fine.rs`.
    let mut all: Vec<(String, Material)> = (1..names.len())
        .filter(|i| names[*i] != "studio_floor")
        .map(|i| (names[i].into(), Material { pattern: i as u8, detail: 0.9, pore: 0.5, ..plain() }))
        .collect();
    all.push(("wear".into(), Material { wear: 0.8, ..plain() }));
    all.push(("sheen".into(), Material { sheen: 0.8, ..plain() }));
    all.push(("folds".into(), Material { fold_shade: 0.9, ..plain() }));
    all.push(("curls".into(), Material { curl_shade: 0.9, ..plain() }));
    let extreme =
        Material { pattern: 255, detail: 9.0, pore: 9.0, wear: 9.0, fold_shade: 1.0, fold_freq: 0.0, ..plain() };
    all.push(("unknown pattern, settings out of range".into(), extreme));
    let mut seen: Vec<(String, Vec<u8>)> = vec![("none".into(), none.rgb.clone())];
    for (name, m) in all {
        let i = sphere_picture(&mut r, m, light);
        // The part facing the light is never black, as a broken number would be.
        for (x, y) in (90..130).step_by(4).flat_map(|x| (70..110).step_by(4).map(move |y| (x, y))) {
            assert!(luma(i.pixel(x, y)) > 8.0, "{name}: black at {x} {y}");
        }
        for (other, rgb) in &seen {
            let apart = rgb.iter().zip(&i.rgb).filter(|(a, b)| a.abs_diff(**b) > 3).count();
            assert!(apart > 300, "{name} looks like {other}: {apart} values differ");
        }
        seen.push((name, i.rgb));
    }
}
