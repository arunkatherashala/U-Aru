use killer_core::scene::Node as KNode;
use std::path::PathBuf;
use studio_core::glam::Vec3;
use studio_core::testkit::sample_project;
use studio_core::{History, NodeKind, Project};
use studio_import::killer::KillerScene;
use studio_import::{import_file, Import, ImportError};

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
