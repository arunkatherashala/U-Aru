use killer_core::scene::Node as KNode;
use std::path::PathBuf;
use studio_core::glam::Vec3;
use studio_core::testkit::sample_project;
use studio_core::timeline::Property;
use studio_core::{animation, NodeId};
use studio_core::{History, NodeKind, Project};
use studio_import::killer::KillerScene;
use studio_import::{import_file, Import, ImportError};
use studio_killer::film;

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn battle() -> KillerScene {
    KillerScene::open(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/fruit_wars_battle10s.killer"))
        .unwrap()
}

/// Imports into a fresh project and checks that undo removes every trace.
fn apply(i: Import) -> Project {
    let start = sample_project("t");
    let (mut p, mut h) = (start.clone(), History::default());
    h.run(&mut p, "Import", i.command).unwrap();
    let after = p.clone();
    h.undo(&mut p);
    assert_eq!(p, start);
    after
}

fn world_of(p: &Project, name: &str) -> Vec3 {
    p.scene().world(p.scene().find_by_name(name).unwrap()).w_axis.truncate()
}

#[test]
fn b4_obj_counts_materials_and_bounds() {
    let i = import_file(&sample_project("t"), &data("house.obj")).unwrap();
    assert_eq!((i.report.mesh_nodes, i.report.triangles, i.report.materials), (2, 3, 2));
    assert!(i.report.skipped.is_empty(), "{:?}", i.report.skipped);
    let root = i.root;
    let p = apply(i);
    assert_eq!(p.scene().get(root).unwrap().name, "house");
    let b = p.bounds(&[root]);
    assert!((b.min - Vec3::ZERO).length() < 1e-4 && (b.max - Vec3::new(2.0, 3.0, 0.0)).length() < 1e-4);
    let wall = p.materials().values().find(|m| m.name == "wall").unwrap();
    assert_eq!(wall.color, [0.8, 0.6, 0.4]);
}

#[test]
fn b4_gltf_and_glb_hierarchy() {
    for file in ["robot.gltf", "robot.glb"] {
        let i = import_file(&sample_project("t"), &data(file)).unwrap();
        let r = &i.report;
        assert_eq!((r.nodes, r.mesh_nodes, r.triangles, r.lights, r.cameras), (5, 2, 3, 1, 1), "{file}");
        let p = apply(i);
        // Body: at (1,2,3), turned 90 degrees around Y, scaled by 2.
        assert!((world_of(&p, "Body") - Vec3::new(1.0, 2.0, 3.0)).length() < 1e-4);
        assert!((world_of(&p, "Arm") - Vec3::new(1.0, 2.0, 1.0)).length() < 1e-4);
        assert!((world_of(&p, "Empty") - Vec3::new(1.0, 4.0, 3.0)).length() < 1e-4);
        let red = p.materials().values().find(|m| m.name == "Red").unwrap();
        assert_eq!((red.metallic, red.roughness), (0.25, 0.5));
        assert!((red.color[0] - 1.0).abs() < 1e-5 && red.color[1] == 0.0);
    }
}

#[test]
fn bad_files_give_errors() {
    let p = sample_project("t");
    assert!(matches!(import_file(&p, &data("house.mtl")), Err(ImportError::UnknownType(_))));
    assert!(import_file(&p, &data("missing.obj")).is_err());
    assert!(import_file(&p, &data("missing.killer")).is_err());
    let good = std::fs::read(data("robot.glb")).unwrap();
    let tmp = std::env::temp_dir().join(format!("kore-studio-cut-{}.glb", std::process::id()));
    for cut in [4, 30, good.len() / 2, good.len() - 20] {
        std::fs::write(&tmp, &good[..cut]).unwrap();
        assert!(import_file(&p, &tmp).is_err(), "cut at {cut}");
    }
    std::fs::remove_file(&tmp).unwrap();
}

/// (visible nodes, visible mesh nodes, visible triangles)
fn count(n: &KNode, c: &mut (usize, usize, usize)) {
    if n.visible {
        c.0 += 1;
        if let (Some(m), Some(_)) = (&n.mesh, &n.material) {
            c.1 += 1;
            c.2 += m.indices.len();
        }
        n.children.iter().for_each(|n| count(n, c));
    }
}

#[test]
fn b3_battle_scene_counts_match_killer() {
    let k = battle();
    assert!((k.duration() - 10.0).abs() < 1e-3);
    for t in [0.0, 3.3, 6.5, 9.9] {
        let source = k.scene_at(t);
        let mut want = (0, 0, 0);
        source.root.children.iter().for_each(|n| count(n, &mut want));
        let mut p = Project::new("empty");
        let i = k.import(&p, t).unwrap();
        let skipped = i.report.skipped.len();
        i.command.apply(&mut p).unwrap();
        let (mut nodes, mut meshes, mut lights) = (0, 0, 0);
        for v in p.scene().walk().iter().filter(|v| v.visible) {
            match p.scene().get(v.id).unwrap().kind {
                NodeKind::Group => nodes += 1,
                NodeKind::Mesh { .. } => (nodes, meshes) = (nodes + 1, meshes + 1),
                NodeKind::Light(_) => lights += 1,
                NodeKind::Camera(_) => {}
            }
        }
        nodes -= 1; // the import group itself
        assert_eq!((nodes, meshes, p.visible_triangles()), want, "t = {t}");
        assert_eq!(lights, source.lights.len());
        assert!(skipped >= 6);
        for hero in ["CapeCloth_", "Castle"] {
            assert!(p.scene().iter().any(|(_, n)| n.name.starts_with(hero)), "{hero}");
        }
        println!("t={t}: {want:?} meshes stored {}", p.meshes().len());
    }
}

#[test]
fn killer_positions_match_the_source_scene() {
    let k = battle();
    let source = k.scene_at(3.3);
    let mut p = Project::new("empty");
    k.import(&p, 3.3).unwrap().command.apply(&mut p).unwrap();
    let mut checked = 0;
    for hero in &k.plan.characters {
        let root = source.root.find(&hero.name).unwrap();
        let id = p.scene().find_by_name(&hero.name).unwrap();
        for part in p.scene().descendants(id) {
            let name = &p.scene().get(part).unwrap().name;
            let Some(want) = killer_core::animation::world_position(root, name) else { continue };
            // Names can repeat inside a character; compare the first of each.
            let first = p.scene().descendants(id).into_iter().find(|d| p.scene().get(*d).unwrap().name == *name);
            if first == Some(part) {
                let got = p.scene().world(part).w_axis.truncate();
                assert!((got - Vec3::new(want.x, want.y, want.z)).length() < 1e-3, "{name}");
                checked += 1;
            }
        }
    }
    assert!(checked > 50, "{checked}");
}

#[test]
fn stage_content_comes_in_and_an_exported_script_goes_back() {
    let dir = std::env::temp_dir().join(format!("kore-studio-stage-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("set.killer");
    std::fs::write(
        &file,
        "let studio = Studio()\nstudio.title(\"Set\")\nlet row = studio.group(\"Row\", at = [0, 1, 0])\n\
         for i in range(4) { studio.object(\"Post \" + i, parent = row, shape = \"cube\", at = [i, 0, 0]) }\n\
         let cam = studio.stage_camera(\"Eye\", at = [0, 1, 9])\nstudio.render_camera(cam)",
    )
    .unwrap();
    let i = import_file(&sample_project("t"), &file).unwrap();
    assert_eq!((i.report.nodes, i.report.mesh_nodes, i.report.triangles), (6, 4, 48));
    assert!(i.report.skipped.is_empty());
    let p = apply(i);
    assert!((world_of(&p, "Post 3") - Vec3::new(3.0, 1.0, 0.0)).length() < 1e-6);
    let (camera, _) = p.render_camera().unwrap();
    assert_eq!(p.scene().get(camera).unwrap().name, "Eye");

    // Export a project with an imported model, then import that script again.
    let mut p = Project::new("model");
    import_file(&p, &data("robot.glb")).unwrap().command.apply(&mut p).unwrap();
    std::fs::write(&file, studio_killer::to_killer(&p)).unwrap();
    let triangles = p.visible_triangles();
    let i = import_file(&p, &file).unwrap();
    assert_eq!(i.report.triangles, triangles);
    i.command.apply(&mut p).unwrap();
    assert_eq!(p.visible_triangles(), triangles * 2);
    // Another project does not have those triangles.
    let e = import_file(&Project::new("other"), &file).err().unwrap().to_string();
    assert!(e.contains("its triangles are not here"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}

fn example(name: &str) -> KillerScene {
    KillerScene::open(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name)).unwrap()
}

/// World places of a character's parts, in tree order.
fn killer_places(n: &KNode, above: studio_core::glam::Mat4, out: &mut Vec<(String, Vec3, Vec3)>) {
    let world = above * studio_killer::film::placed(&n.transform).matrix();
    // The end of the X axis shows turns and sizes as well.
    out.push((n.name.clone(), world.w_axis.truncate(), world.transform_point3(Vec3::X)));
    n.children.iter().for_each(|c| killer_places(c, world, out));
}

/// Largest distance of any character part, and camera errors (place, direction, degrees).
fn compare(k: &KillerScene, p: &Project, t: f32) -> (f32, [f32; 3], usize) {
    let want = k.posed_at(t);
    let got = animation::frame_at(p, t).first;
    let mut far = 0.0f32;
    let mut parts = 0;
    for hero in want.root.children.iter().filter(|n| k.plan.character(&n.name).is_some()) {
        let mut places = Vec::new();
        killer_places(hero, Default::default(), &mut places);
        let top = got.scene().find_by_name(&hero.name).unwrap();
        let ids: Vec<NodeId> = got.scene().descendants(top);
        assert_eq!(ids.len(), places.len());
        for (id, (name, place, end)) in ids.iter().zip(&places) {
            let world = got.scene().world(*id);
            if !place.is_finite() {
                assert!(!got.scene().get(*id).unwrap().visible, "{name}");
                continue;
            }
            assert_eq!(got.scene().get(*id).unwrap().name, *name);
            far = far.max((world.w_axis.truncate() - *place).length());
            far = far.max((world.transform_point3(Vec3::X) - *end).length());
            parts += 1;
        }
    }
    let (id, c) = got.render_camera().unwrap();
    let w = got.scene().world(id);
    let v = |v: killer_core::math::Vec3| Vec3::new(v.x, v.y, v.z);
    let (eye, target) = (v(want.camera.position), v(want.camera.target));
    let direction = (-w.z_axis.truncate().normalize() - (target - eye).normalize()).length();
    (far, [(w.w_axis.truncate() - eye).length(), direction, (c.fov_y_degrees - want.camera.fov_degrees).abs()], parts)
}

#[test]
fn c7_the_battle_movie_moves_like_the_original_at_every_frame() {
    let k = battle();
    let i = k.import_movie(&Project::new("t")).unwrap();
    println!("{}", i.report);
    assert_eq!((i.report.shots, i.report.cameras), (9, 4), "with three posters");
    assert!(i.report.tracks > 60 && i.report.keys > 300);
    assert!(!i.report.skipped.iter().any(|s| s.contains("movement") || s.contains("camera path")));
    let mut p = Project::new("battle");
    i.command.apply(&mut p).unwrap();
    let effects = k.plan.cloths.len() + k.plan.debris.len() + k.plan.vfx.len();
    assert_eq!((animation::film_frames(&p), p.timeline().cuts.len(), p.timeline().effects.len()), (300, 6, effects));
    let mut worst = (0.0f32, [0.0f32; 3]);
    let mut moved = 0;
    let mut last = None;
    for f in 0..300 {
        let (far, camera, parts) = compare(&k, &p, f as f32 / 30.0);
        assert!(parts > 200, "{parts}");
        worst.0 = worst.0.max(far);
        (0..3).for_each(|i| worst.1[i] = worst.1[i].max(camera[i]));
        let hand = p.scene().find_by_name("RightHand").unwrap();
        let at = animation::frame_at(&p, f as f32 / 30.0).first.scene().world(hand).w_axis;
        moved += usize::from(last.replace(at) != Some(at));
    }
    println!("worst part {:e}, camera {:?}; the hand moved in {moved} frames", worst.0, worst.1);
    assert!(worst.0 <= 1e-3 && worst.1[0] <= 1e-3 && worst.1[1] <= 1e-3 && worst.1[2] <= 0.01, "{worst:?}");
    assert!(moved > 100, "{moved}");
}

#[test]
fn c7_other_examples_move_like_the_original_too() {
    for name in ["fruit_heroes", "fruit_wars2", "fruit_wars_ep01", "grape2_benchmark", "watermelon_hero"] {
        let k = example(&format!("{name}.killer"));
        let mut p = Project::new(name);
        k.import_movie(&p).unwrap().command.apply(&mut p).unwrap();
        let frames = animation::film_frames(&p);
        for f in (0..frames).step_by(7) {
            let (far, camera, _) = compare(&k, &p, f as f32 / 30.0);
            assert!(
                far <= 1e-3 && camera[0] <= 1e-3 && camera[1] <= 1e-3 && camera[2] <= 0.01,
                "{name} {f}: {far} {camera:?}"
            );
        }
        // Text, model and text again.
        let text = studio_killer::to_killer(&p);
        assert_eq!(killer_vm::run_killer_stage(&text).unwrap().to_killer(), text, "{name}");
    }
}

#[test]
fn c2_battle_movie_text_is_byte_stable() {
    let mut p = Project::new("battle");
    battle().import_movie(&p).unwrap().command.apply(&mut p).unwrap();
    let text = studio_killer::to_killer(&p);
    let stage = killer_vm::run_killer_stage(&text).unwrap();
    assert_eq!(stage, studio_killer::describe(&p));
    assert!(stage.to_killer() == text);
    assert!(text.contains("shot \"Solar Blade!\" {\n  duration 1.6\n  camera "), "readable");
}

#[test]
fn a_second_movie_goes_after_the_first() {
    let k = example("fruit_wars2.killer");
    let mut p = Project::new("two");
    k.import_movie(&p).unwrap().command.apply(&mut p).unwrap();
    let one = animation::film_seconds(&p);
    let i = k.import_movie(&p).unwrap();
    let (mut h, before) = (History::default(), p.clone());
    h.run(&mut p, "Import", i.command).unwrap();
    assert!((animation::film_seconds(&p) - 2.0 * one).abs() < 1e-3);
    let look = |t: f32| {
        let f = animation::frame_at(&p, t).first;
        let camera = f.render_camera().unwrap().0;
        (f.scene().world(camera).w_axis, *f.settings())
    };
    let (a, b) = (look(0.4), look(one + 0.4));
    assert!((a.0 - b.0).length() < 1e-3 && a.1.background == b.1.background);
    assert!(p.timeline().clips.values().any(|c| c.tracks.keys().any(|t| t.property == Property::Lens)));
    h.undo(&mut p);
    assert_eq!(p, before);
}

#[test]
fn effects_of_the_battle_match_the_original_scene() {
    let k = battle();
    let mut p = Project::new("battle");
    k.import_movie(&p).unwrap().command.apply(&mut p).unwrap();
    for t in [1.0, 3.3, 6.5, 8.6] {
        let want = k.scene_at(t);
        let frame = studio_killer::film::frame_at(&p, t).first;
        let mut c = (0, 0, 0);
        want.root.children.iter().for_each(|n| count(n, &mut c));
        assert_eq!(frame.visible_triangles(), c.2, "t = {t}");
    }
}

#[test]
fn d1_sound_of_a_movie_script_follows_its_shots() {
    let dir = std::env::temp_dir().join(format!("kore-studio-import-sound-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("film.killer");
    let script = r#"let studio = Studio()
studio.play("watermelon", "idle", 1, "One")
audio "Fx" {
  play "click", at = 0.5
  play "click", shot = "One", at = 0.25
}
mix { master -3 }
"#;
    std::fs::write(&file, script).unwrap();
    let k = KillerScene::open(&file).unwrap();
    let mut p = Project::new("sound");
    for _ in 0..2 {
        k.import_movie(&p).unwrap().command.apply(&mut p).unwrap();
    }
    let t = p.timeline();
    let first = t.shots.keys().next().unwrap();
    let clips: Vec<_> = t.audio.clips().map(|c| (c.source.as_str(), c.shot.clone(), c.at)).collect();
    let seconds = t.starts()[1];
    assert_eq!(clips[0], ("click", None, 0.5));
    assert_eq!(clips[1], ("click", Some(first.clone()), 0.25));
    assert_eq!(clips[2], ("click", None, 0.5 + seconds));
    assert_eq!(clips[3].1.as_ref(), t.shots.keys().nth(1), "the second film plays in its own shot");
    assert_eq!((t.audio.sounds.len(), t.audio.mix.master), (1, -3.0));

    std::fs::write(&file, script.replace("shot = \"One\"", "shot = \"Ome\"")).unwrap();
    let p = Project::new("sound");
    let e = KillerScene::open(&file).unwrap().import_movie(&p).unwrap().command.apply(&mut p.clone()).unwrap_err();
    assert!(e.to_string().contains("shot \"Ome\" does not exist"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stage_script_brings_its_film() {
    let file = std::env::temp_dir().join(format!("kore-stage-film-{}.killer", std::process::id()));
    let text = "let studio = Studio()
let box = studio.object(\"Box\", shape = \"cube\")
let paint = studio.material(\"Paint\")
let eye = studio.stage_camera(\"Eye\", at = [0, 1, 5])
clip \"Go\" { track position of box { key 0, [0, 0, 0]  key 2, [4, 0, 0] }  track roughness of material paint { key 0, 1 } }
shot \"One\" { duration 2  camera eye  play \"Go\"  caption \"Hello\"
  effect \"Dust\", debris = 4, of = box, start = 0.5 }
movie { card \"title\", \"FILM\"  shot \"One\" }";
    std::fs::write(&file, text).unwrap();
    let mut p = studio_core::testkit::sample_project("into");
    // Twice: the second film goes after the first, under other names.
    for round in 1..=2 {
        let i = studio_import::import_file(&p, &file).unwrap();
        assert_eq!((i.report.shots, i.report.clips, i.report.keys), (2, 1, 3), "{}", i.report);
        i.command.apply(&mut p).unwrap();
        assert_eq!(p.timeline().cuts.len(), 2 * round);
        assert_eq!(p.settings().frames, 180 * round as u32);
    }
    let _ = std::fs::remove_file(&file);
    let names: Vec<&str> = p.timeline().cuts.iter().map(|c| c.shot.as_str()).collect();
    assert_eq!(names, ["Title card", "One", "Title card 2", "One 2"]);
    let f = studio_killer::film::frame_at(&p, 6.0 + 4.0 + 1.0);
    let boxes: Vec<f32> =
        f.first.scene().iter().filter(|(_, n)| n.name == "Box").map(|(_, n)| n.transform.translation.x).collect();
    assert_eq!(boxes, [0.0, 2.0], "only the second one moves in the second film");
    assert!(f.first.scene().find_by_name("Dust").is_some());
    assert_eq!(f.captions[0].caption.text, "Hello");
    let text = studio_killer::to_killer(&p);
    assert_eq!(killer_vm::run_killer_stage(&text).unwrap().to_killer(), text);
}

fn clicknmix_example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../clicknmix-studio/examples").join(format!("{name}.killer"))
}

/// Films in the ClickNMix language: the imported film stands where the language put it.
#[test]
fn clicknmix_films_move_like_their_script() {
    for name in ["easing_demo", "rig_demo", "body_shape_demo", "face_demo"] {
        let k = KillerScene::open(&clicknmix_example(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let i = k.import_movie(&Project::new("t")).unwrap();
        let mut p = Project::new(name);
        i.command.apply(&mut p).unwrap();
        let frames = animation::film_frames(&p);
        assert!(frames > 1, "{name}");
        for f in (0..frames).step_by((frames as usize / 12).max(1)) {
            let (far, camera, parts) = compare(&k, &p, f as f32 / 30.0);
            assert!(
                parts > 0 && far <= 1e-3 && camera[0] <= 1e-3 && camera[1] <= 1e-3 && camera[2] <= 0.01,
                "{name} {f}: {parts} parts, {far} {camera:?}"
            );
        }
        // Text, model and text again.
        let text = studio_killer::to_killer(&p);
        assert_eq!(killer_vm::run_killer_stage(&text).unwrap().to_killer(), text, "{name}");
    }
}

#[test]
fn clicknmix_glass_stays_see_through() {
    let k = KillerScene::open(&clicknmix_example("crystal_demo")).unwrap();
    let mut p = Project::new("t");
    k.import_movie(&Project::new("t")).unwrap().command.apply(&mut p).unwrap();
    let clear = p.materials().values().filter(|m| m.opacity < 0.9).count();
    assert!(clear >= 3, "{clear} see-through materials");
}

#[test]
fn a_film_no_language_knows_names_the_problem() {
    let path = std::env::temp_dir().join(format!("kore_bad_{}.killer", std::process::id()));
    std::fs::write(&path, "studio.no_such_command(1)\n").unwrap();
    let error = KillerScene::open(&path).err().map(|e| e.to_string());
    std::fs::remove_file(&path).unwrap();
    assert!(error.as_deref().is_some_and(|e| e.contains("no_such_command")), "{error:?}");
}

#[test]
fn clicknmix_mouths_are_holes_and_skins_have_patterns() {
    let k = KillerScene::open(&clicknmix_example("costume_demo")).unwrap();
    let i = k.import_movie(&Project::new("t")).unwrap();
    for gone in ["carved", "pattern", "worn", "folds"] {
        assert!(!i.report.skipped.iter().any(|s| s.contains(gone)), "{gone}: {:?}", i.report.skipped);
    }
    let mut p = Project::new("t");
    i.command.apply(&mut p).unwrap();
    let holes = p.scene().walk().iter().filter(|v| p.scene().get(v.id).unwrap().name.contains(" cavity ")).count();
    assert!(holes >= 4, "{holes} holes for four mouths");
    let striped = p.materials().values().filter(|m| m.pattern == 10 && m.detail > 0.5).count();
    assert!(striped > 0, "no melon stripes");
}

/// Breathing, blinking, faces and changes between clips: frame by frame what the
/// shared engine says, as keys that can be edited.
#[test]
fn clicknmix_characters_are_alive() {
    for name in ["costume_demo", "vfx_demo", "face_demo", "form_demo"] {
        let k = KillerScene::open(&clicknmix_example(name)).unwrap();
        let i = k.import_movie(&Project::new("t")).unwrap();
        for gone in ["breathing", "blinking", "soft change", "expressions", "laid over"] {
            assert!(!i.report.skipped.iter().any(|s| s.contains(gone)), "{name}, {gone}: {:?}", i.report.skipped);
        }
        let mut p = Project::new(name);
        i.command.apply(&mut p).unwrap();
        let frames = animation::film_frames(&p);
        for f in (0..frames).step_by((frames as usize / 25).max(1)) {
            let (far, camera, parts) = compare(&k, &p, f as f32 / 30.0);
            assert!(parts > 5 && far <= 2e-3, "{name} {f}: {parts} parts, {far}");
            assert!(camera[0] <= 1e-3 && camera[1] <= 1e-3 && camera[2] <= 0.01, "{name} {f}: {camera:?}");
        }
        let text = studio_killer::to_killer(&p);
        assert_eq!(killer_vm::run_killer_stage(&text).unwrap().to_killer(), text, "{name}");
    }
}

/// Glow, colours, blur and floor of a ClickNMix film come along, and a film in
/// the language of this studio keeps its plain look.
#[test]
fn clicknmix_films_bring_their_picture_settings() {
    let import = |k: &KillerScene, name: &str| {
        let i = k.import_movie(&Project::new("t")).unwrap();
        let mut p = Project::new(name);
        i.command.apply(&mut p).unwrap();
        (p, i.report.skipped)
    };
    let (p, skipped) = import(&KillerScene::open(&clicknmix_example("fruit_heroes")).unwrap(), "fruit_heroes");
    let look = p.settings().look;
    assert!(look.fine_light && look.bloom > 0.05 && look.corners > 0.5, "{look:?}");
    assert_eq!((look.saturation, look.temperature, look.grain), (1.62, 0.08, 0.08));
    let (_, camera) = p.render_camera().unwrap();
    assert!(camera.lens.f_stop > 0.0 && camera.lens.focus > 1.0, "{:?}", camera.lens);
    for gone in ["depth of field", "bloom", "fog"] {
        assert!(!skipped.iter().any(|s| s.contains(gone)), "{skipped:?}");
    }
    // The air of an open set; a studio wall has none.
    assert!(look.glare == 0.14 && look.fog > 0.005 && look.fog_start == 6.0, "{look:?}");
    let (wall, _) = import(&KillerScene::open(&clicknmix_example("titanx")).unwrap(), "titanx");
    assert_eq!(wall.settings().look.fog, 0.0);

    // What is said stands in the picture.
    let said = |p: &Project| p.timeline().shots.values().map(|s| s.captions.len()).sum::<usize>();
    assert!(said(&p) > 0 && !skipped.iter().any(|s| s.contains("captions")), "{} {skipped:?}", said(&p));
    for c in p.timeline().shots.values().flat_map(|s| &s.captions) {
        assert!(!c.text.trim().is_empty() && c.plate > 0.0 && c.size <= 0.05, "{c:?}");
    }

    let (p, _) = import(&KillerScene::open(&clicknmix_example("mech_demo")).unwrap(), "mech_demo");
    let floor = studio_core::asset::PATTERN_NAMES.iter().position(|n| *n == "studio_floor").unwrap() as u8;
    assert!(p.materials().values().any(|m| m.pattern == floor));
    let text = studio_killer::to_killer(&p);
    assert_eq!(killer_vm::run_killer_stage(&text).unwrap().to_killer(), text);
}

#[test]
fn a_blink_closes_the_eye_and_a_fade_has_no_jump() {
    let script = r#"
let studio = ClickNMixStudio()
let hero = studio.character("Hero")
hero.part("Hero", "Body", "sphere", 1.0, "green", 0, 1.5, 0)
hero.part("Body", "LeftEye", "sphere", 0.2, "white", 0.3, 0.3, 0.9)
hero.clip("low", 1.0)
hero.key("low", "Body", 0.0, 0, 0, 0, 0, 0, 0)
hero.clip("high", 1.0)
hero.key("high", "Body", 0.0, 0, 1, 0, 0, 0, 0)
hero.blink(3.0, 0.2)
studio.play(hero, "low", 1.0)
studio.play(hero, "high", 1.5, "", 0.5)
"#;
    let path = std::env::temp_dir().join(format!("kore_alive_{}.killer", std::process::id()));
    std::fs::write(&path, script).unwrap();
    let k = KillerScene::open(&path);
    std::fs::remove_file(&path).unwrap();
    let mut p = Project::new("t");
    k.unwrap().import_movie(&Project::new("t")).unwrap().command.apply(&mut p).unwrap();
    let node = |name: &str, t: f32| {
        let got = animation::frame_at(&p, t).first;
        let id = got.scene().find_by_name(name).unwrap();
        got.scene().get(id).unwrap().transform
    };
    let (shut, open) = (node("LeftEye", 0.1).scale.y, node("LeftEye", 0.6).scale.y);
    assert!(shut < open * 0.3, "{shut} {open}");
    let height = |f: usize| node("Body", f as f32 / 30.0).translation.y;
    assert!(height(60) - height(29) > 0.9);
    for f in 29..50 {
        let step = height(f + 1) - height(f);
        assert!((-1e-4..0.12).contains(&step), "frame {f} jumps by {step}");
    }
}

/// Arms, legs and trunk of `hero.human` bend as in ClickNMix. Where one bone has
/// all the weight it is the same place; in the joint itself ClickNMix pushes the
/// skin outwards and dual quaternions keep it round, so a little is allowed.
#[test]
fn clicknmix_skin_bends_at_the_joints() {
    let text = r##"let studio = ClickNMixStudio()
        let h = studio.character("Hero")
        h.human(1.75, 0.8, "#B07A52", "#142B55", "#D6A52A", "#14100C", "hero", "calm", "beard")
        h.clip("bend", 2.0)
        h.key("bend", "RightForearm", 0, 0, 0, 0, 0, 0, 0)
        h.key("bend", "LeftArm", 0, 0, 0, 0, 0, 0, 0)
        h.key("bend", "RightShin", 0, 0, 0, 0, 0, 0, 0)
        h.key("bend", "Chest", 0, 0, 0, 0, 0, 0, 0)
        h.key("bend", "RightForearm", 1, 0, 0, 0, -1.6, 0, 0.4)
        h.key("bend", "LeftArm", 1, 0, 0, 0, 0, 0, -0.9)
        h.key("bend", "RightShin", 1, 0, 0, 0, 1.4, 0, 0)
        h.key("bend", "Chest", 1, 0, 0, 0, 0.2, 0.3, 0)
        studio.play(h, "bend", 2.0)"##;
    let path = std::env::temp_dir().join(format!("kore_bend_{}.killer", std::process::id()));
    std::fs::write(&path, text).unwrap();
    let k = KillerScene::open(&path);
    std::fs::remove_file(&path).unwrap();
    let k = k.unwrap();
    let i = k.import_movie(&Project::new("t")).unwrap();
    assert!(!i.report.skipped.iter().any(|s| s.contains("skin")), "{:?}", i.report.skipped);
    let mut p = Project::new("t");
    i.command.apply(&mut p).unwrap();
    assert_eq!((p.rigs().len(), p.rigs().values().next().unwrap().skins.len()), (1, 5), "trunk, arms and legs");

    let v = |v: &killer_core::math::Vec3| Vec3::new(v.x, v.y, v.z);
    for t in [0.0, 0.5, 1.0] {
        let want = k.posed_at(t);
        let hero = want.root.children.iter().find(|n| n.name == "Hero").unwrap();
        let worlds = killer_core::rig::joint_world_matrices(&want.root);
        let mut got = animation::frame_at(&p, t).first;
        studio_rig::bend_meshes(&mut got);
        let mut bent = 0.0f32;
        for name in ["Torso", "LeftArmMesh", "RightArmMesh", "LeftLegMesh", "RightLegMesh"] {
            let node = hero.find(name).unwrap();
            let (mesh, skin) = (node.mesh.as_ref().unwrap(), node.skin.as_ref().unwrap());
            let (points, _) = killer_core::rig::skin_deform(skin, mesh, worlds[name], &worlds);
            let id = got.scene().find_by_name(name).unwrap();
            let NodeKind::Mesh { mesh: asset, .. } = got.scene().get(id).unwrap().kind else { panic!("{name}") };
            let have = &got.meshes()[&asset].data.positions;
            assert_eq!(have.len(), points.len(), "{name}");
            for (((a, b), rest), w) in have.iter().zip(&points).zip(&mesh.positions).zip(&skin.weights) {
                let far = (Vec3::from_array(*a) - v(b)).length();
                let most = if w.iter().any(|w| *w > 0.9999) { 1e-3 } else { 0.08 };
                assert!(far <= most, "{name} at {t}: {far} with weights {w:?}");
                bent = bent.max((v(b) - v(rest)).length());
            }
        }
        assert!(if t == 0.0 { bent < 0.02 } else { bent > 0.1 }, "at {t} the skin moved {bent}");
    }
    // The bones are part of the text of the project.
    let text = studio_killer::to_killer(&p);
    assert_eq!(killer_vm::run_killer_stage(&text).unwrap().to_killer(), text);
}

/// Posters are shots beside the film: own camera, one pose, only who belongs in
/// the picture; the film stays as it is without them.
#[test]
fn posters_become_shots_that_the_film_does_not_use() {
    let film = r#"
let studio = ClickNMixStudio()
studio.environment("team")
let red = studio.character("Red")
red.place(-2, 0, 0)
red.part("Red", "Body", "sphere", 1.0, "red", 0, 1.5, 0)
red.part("Body", "Hat", "sphere", 0.3, "white", 0, 1.2, 0)
red.clip("up", 1.0)
red.key("up", "Body", 0.0, 0, 0, 0, 0, 0, 0)
red.key("up", "Body", 0.62, 0, 1, 0, 0, 0, 0)
red.key("up", "Body", 1.0, 0, 1, 0, 0, 0, 0)
let blue = studio.character("Blue")
blue.place(2, 0, 0)
blue.part("Blue", "Ball", "sphere", 1.0, "blue", 0, 1.5, 0)
studio.play(red, "idle", 2.0)
"#;
    let posters = r#"
studio.poster_size(900, 600)
studio.poster_camera(0, 0, 8, 30)
studio.poster_target(0, 1.5, 0)
studio.hero_poster("out/red one.png", red, "up", "dark_castle")
studio.team_poster("all.png", "team")
"#;
    let dir = std::env::temp_dir().join(format!("kore-posters-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let import = |text: &str| {
        let file = dir.join("film.killer");
        std::fs::write(&file, text).unwrap();
        let i = KillerScene::open(&file).unwrap().import_movie(&Project::new("t")).unwrap();
        let mut p = Project::new("t");
        i.command.apply(&mut p).unwrap();
        (p, i.report.skipped)
    };
    let (plain, _) = import(film);
    let (p, skipped) = import(&format!("{film}{posters}"));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!skipped.iter().any(|s| s.contains("poster")), "{skipped:?}");

    let t = p.timeline();
    assert_eq!(t.cuts, plain.timeline().cuts);
    assert_eq!(film::stills(&p).into_iter().map(|s| s.1).collect::<Vec<_>>(), ["all.png", "red one.png"]);
    let seen = |p: &Project, name: &str| {
        let mut at = p.scene().find_by_name(name);
        while let Some(n) = at.and_then(|id| p.scene().get(id)) {
            if !n.visible {
                return false;
            }
            at = n.parent;
        }
        true
    };
    // In the film nothing of the poster's set is seen.
    let moment = film::frame_at(&p, 1.0).first;
    assert!(seen(&moment, "Set team") && !seen(&moment, "Set dark_castle"));

    let (one, size) = film::still(&p, "red one").unwrap();
    assert_eq!(size, (900, 600));
    assert!(seen(&one[0].first, "Body") && !seen(&one[0].first, "Ball"));
    assert!(!seen(&one[0].first, "Set team") && seen(&one[0].first, "Set dark_castle"));
    // In the middle, a little larger, in the pose of the clip.
    assert!((world_of(&one[0].first, "Body") - Vec3::new(0.0, 2.5 * 1.06, 0.0)).length() < 1e-3);
    let (id, camera) = one[0].first.render_camera().unwrap();
    let eye = one[0].first.scene().world(id).w_axis.truncate();
    assert!((eye - Vec3::new(0.0, 1.5, 8.0)).length() < 1e-3 && camera.fov_y_degrees == 30.0, "{eye}");

    let (all, size) = film::still(&p, "all").unwrap();
    assert!(size == (1440, 1080) && seen(&all[0].first, "Body") && seen(&all[0].first, "Ball"), "{size:?}");
    assert!((world_of(&all[0].first, "Blue").x - 1.68).abs() < 1e-3);
    let text = studio_killer::to_killer(&p);
    assert_eq!(killer_vm::run_killer_stage(&text).unwrap().to_killer(), text);
}

/// Camera moves, fades, bars, grade and motion blur of a ClickNMix film come along.
#[test]
fn clicknmix_camera_moves_and_fades_come_along() {
    let k = KillerScene::open(&clicknmix_example("cinematic_demo")).unwrap();
    let i = k.import_movie(&Project::new("t")).unwrap();
    for gone in ["camera moves", "transitions", "letterbox"] {
        assert!(!i.report.skipped.iter().any(|s| s.contains(gone)), "{:?}", i.report.skipped);
    }
    let mut p = Project::new("t");
    i.command.apply(&mut p).unwrap();
    let look = p.settings().look;
    assert_eq!((look.letterbox, look.blur_steps), (2.39, 4));
    assert!(look.contrast > 1.05 && look.saturation > 1.1, "{look:?}");
    let (starts, t) = (p.timeline().starts(), p.timeline());
    let shot = |i: usize| &t.shots[&t.cuts[i].shot];
    // fade 0.6; dip 0.4 before the second; cut; dip 0.5 before the last.
    assert_eq!((shot(0).fade_in, shot(0).fade_out, shot(1).fade_in), (0.6, 0.4, 0.4));
    assert_eq!((shot(2).fade_out, shot(3).fade_in, shot(3).fade_out), (0.0, 0.0, 0.5));
    let eye = |i: usize, part: f32| {
        let f = film::frame_at(&p, starts[i] + shot(i).seconds * part).first;
        let (id, c) = f.render_camera().unwrap();
        let at = f.scene().world(id).w_axis.truncate();
        (Vec3::new(at.x, 0.0, at.z).length(), at.y, c.fov_y_degrees, c.lens.f_stop)
    };
    let (far, near) = (eye(0, 0.0), eye(0, 0.99));
    assert!(near.0 < far.0 * 0.75, "the dolly moves in: {far:?} {near:?}");
    assert!(eye(2, 0.99).1 < eye(2, 0.0).1 - 1.0, "the low angle sinks");
    let (start, close) = (eye(3, 0.0), eye(3, 0.99));
    assert!(close.0 < start.0 * 0.6 && close.2 < start.2 - 5.0 && close.3 < start.3, "{start:?} {close:?}");
    assert!(eye(4, 0.99).1 > eye(4, 0.0).1 + 2.0, "the crane rises");
}
