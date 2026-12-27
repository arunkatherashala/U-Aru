//! R6 of docs/P5_rig.md: skins of glTF files against the formula of the format.

use studio_core::glam::{DMat4, DVec3, Mat4, Quat, Vec3};
use studio_core::testkit::Rng;
use studio_core::{Command, NodeId, Project, Transform};
use studio_import::import_file;

const VERTICES: usize = 60;

struct File {
    gltf: String,
    bin: Vec<u8>,
    positions: Vec<Vec3>,
    joints: Vec<[u8; 4]>,
    weights: Vec<[f32; 4]>,
    binds: Vec<Mat4>,
}

fn place(r: &mut Rng) -> (Vec3, Quat) {
    (r.vec3(1.0), Quat::from_axis_angle(r.vec3(1.0).normalize(), r.range(-1.5, 1.5)))
}

fn node(name: &str, (at, turn): (Vec3, Quat), more: &str) -> String {
    let (t, q) = (at.to_array(), turn.to_array());
    format!("{{\"name\":\"{name}\",\"translation\":{t:?},\"rotation\":{q:?}{more}}}")
}

/// Nodes: 0 Top > (1 Body with the mesh, 2 Hip > 3 Between > 4 Knee > 5 Foot).
/// The skin lists the joints as Foot, Hip, Knee; "Between" is not a joint.
fn file(seed: u64) -> File {
    let mut r = Rng::new(seed);
    let places: Vec<_> = (0..6).map(|_| place(&mut r)).collect();
    let nodes = [
        node("Top", places[0], ",\"children\":[1,2]"),
        node("Body", places[1], ",\"mesh\":0,\"skin\":0"),
        node("Hip", places[2], ",\"children\":[3]"),
        node("Between", places[3], ",\"children\":[4]"),
        node("Knee", places[4], ",\"children\":[5]"),
        node("Foot", places[5], ""),
    ];
    // Bound in another pose than the one in the file.
    let binds: Vec<Mat4> = (0..3)
        .map(|_| {
            let (at, turn) = place(&mut r);
            Mat4::from_rotation_translation(turn, at)
        })
        .collect();
    let positions: Vec<Vec3> = (0..VERTICES).map(|_| r.vec3(1.0)).collect();
    let mut joints = Vec::new();
    let mut weights = Vec::new();
    for _ in 0..VERTICES {
        joints.push([0u8, 1, 2, 0]);
        let w = [r.unit(), r.unit(), r.unit()];
        let sum: f32 = w.iter().sum();
        weights.push([w[0] / sum, w[1] / sum, w[2] / sum, 0.0]);
    }
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut put = |bytes: Vec<u8>| {
        views.push(format!("{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{}}}", bin.len(), bytes.len()));
        bin.extend(bytes);
    };
    let bytes = |v: &mut dyn Iterator<Item = f32>| v.flat_map(f32::to_le_bytes).collect::<Vec<u8>>();
    put(bytes(&mut positions.iter().flat_map(|p| p.to_array())));
    put(joints.iter().flatten().copied().collect());
    put(bytes(&mut weights.iter().flatten().copied()));
    put(bytes(&mut binds.iter().flat_map(|m| m.to_cols_array())));
    let accessor = |view: usize, kind: u32, count: usize, ty: &str, more: &str| {
        format!("{{\"bufferView\":{view},\"componentType\":{kind},\"count\":{count},\"type\":\"{ty}\"{more}}}")
    };
    let gltf = format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{}],\
        \"meshes\":[{{\"primitives\":[{{\"attributes\":{{\"POSITION\":0,\"JOINTS_0\":1,\"WEIGHTS_0\":2}}}}]}}],\
        \"skins\":[{{\"name\":\"Leg\",\"joints\":[5,2,4],\"inverseBindMatrices\":3}}],\
        \"buffers\":[{{\"uri\":\"skin.bin\",\"byteLength\":{}}}],\"bufferViews\":[{}],\"accessors\":[{}]}}",
        nodes.join(","),
        bin.len(),
        views.join(","),
        [
            accessor(0, 5126, VERTICES, "VEC3", ",\"min\":[-1,-1,-1],\"max\":[1,1,1]"),
            accessor(1, 5121, VERTICES, "VEC4", ""),
            accessor(2, 5126, VERTICES, "VEC4", ""),
            accessor(3, 5126, 3, "MAT4", ""),
        ]
        .join(",")
    );
    File { gltf, bin, positions, joints, weights, binds }
}

#[test]
fn r6_gltf_skins_follow_the_formula_of_the_format() {
    let dir = std::env::temp_dir().join(format!("kore-studio-skins-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for seed in 0..20 {
        let f = file(seed);
        std::fs::write(dir.join("leg.gltf"), &f.gltf).unwrap();
        std::fs::write(dir.join("skin.bin"), &f.bin).unwrap();
        let mut p = Project::new("skin");
        let i = import_file(&p, &dir.join("leg.gltf")).unwrap();
        assert!(i.report.skipped.is_empty(), "{:?}", i.report.skipped);
        i.command.apply(&mut p).unwrap();
        let r = p.rigs()["Leg"].clone();
        let names: Vec<_> = r.bones.iter().map(|b| (b.name.as_str(), b.parent)).collect();
        assert_eq!(names, [("Hip", None), ("Knee", Some(0)), ("Foot", Some(1))]);
        let find = |p: &Project, name: &str| p.scene().find_by_name(name).unwrap();
        let mut rng = Rng::new(seed + 100);
        for posed in [false, true] {
            if posed {
                for name in ["Hip", "Between", "Knee", "Foot", "Body"] {
                    let (translation, rotation) = place(&mut rng);
                    let to = Transform { translation, rotation, scale: Vec3::splat(rng.range(0.5, 1.5)) };
                    Command::SetTransform { node: find(&p, name), to }.apply(&mut p).unwrap();
                }
            }
            // World matrices in double precision, straight from the scene.
            let world = |mut n: NodeId| {
                let mut m = DMat4::IDENTITY;
                loop {
                    let node = p.scene().get(n).unwrap();
                    let t = node.transform;
                    let (s, q, at) = (t.scale.as_dvec3(), t.rotation.as_dquat().normalize(), t.translation.as_dvec3());
                    m = DMat4::from_scale_rotation_translation(s, q, at) * m;
                    match node.parent {
                        Some(up) => n = up,
                        None => return m,
                    }
                }
            };
            let joints: Vec<DMat4> = ["Foot", "Hip", "Knee"]
                .iter()
                .zip(&f.binds)
                .map(|(n, bind)| world(find(&p, n)) * bind.as_dmat4())
                .collect();
            let shown = studio_killer::film::frame_at(&p, 0.0).first;
            let body = find(&shown, "Body");
            let studio_core::NodeKind::Mesh { mesh, .. } = shown.scene().get(body).unwrap().kind else { panic!() };
            let own = world(find(&p, "Body"));
            for (i, got) in shown.meshes()[&mesh].data.positions.iter().enumerate() {
                let want: DVec3 = (0..4)
                    .map(|k| {
                        let m = &joints[f.joints[i][k] as usize];
                        m.transform_point3(f.positions[i].as_dvec3()) * f.weights[i][k] as f64
                    })
                    .sum();
                let got = own.transform_point3(Vec3::from_array(*got).as_dvec3());
                assert!((got - want).length() <= 1e-5, "seed {seed}, posed {posed}: {}", (got - want).length());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
