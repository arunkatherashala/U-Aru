//! A rigged human glTF file, made here from our own numbers (no model from
//! anywhere else): skin, joints and a Walk clip must come in together, and
//! the film must play the walk looped — legs against each other, arms
//! against the legs, the skinned body following.

use studio_core::glam::{Mat4, Quat, Vec3};
use studio_core::{animation, History, NodeKind, Project};
use studio_import::import_file;

/// Joints in skin order, with where each stands in the rest pose.
/// Hips, Spine, Head, LeftArm, LeftForearm, RightArm, RightForearm,
/// LeftLeg, LeftShin, RightLeg, RightShin.
const STANDS: [[f32; 3]; 11] = [
    [0.0, 0.95, 0.0],
    [0.0, 1.2, 0.0],
    [0.0, 1.65, 0.0],
    [0.22, 1.55, 0.0],
    [0.27, 1.27, 0.0],
    [-0.22, 1.55, 0.0],
    [-0.27, 1.27, 0.0],
    [0.11, 0.9, 0.0],
    [0.11, 0.48, 0.0],
    [-0.11, 0.9, 0.0],
    [-0.11, 0.48, 0.0],
];

fn turn_x(angle: f32) -> [f32; 4] {
    Quat::from_axis_angle(Vec3::X, angle).to_array()
}

/// The human as a `.gltf` text and its buffer: a skinned body, a one-second
/// Walk (linear keys) and an Idle whose head turn is a cubic spline.
fn human() -> (String, Vec<u8>) {
    // Body triangles in rest space: left shin, torso, head.
    let positions: [[f32; 3]; 9] = [
        [0.08, 0.08, 0.0],
        [0.14, 0.08, 0.0],
        [0.11, 0.45, 0.0],
        [-0.16, 1.05, 0.0],
        [0.16, 1.05, 0.0],
        [0.0, 1.45, 0.0],
        [-0.09, 1.58, 0.0],
        [0.09, 1.58, 0.0],
        [0.0, 1.78, 0.0],
    ];
    // Skin joints: LeftShin is 8, Spine 1, Head 2.
    let joints: [[u8; 4]; 9] = [
        [8, 0, 0, 0],
        [8, 0, 0, 0],
        [8, 0, 0, 0],
        [1, 0, 0, 0],
        [1, 0, 0, 0],
        [1, 0, 0, 0],
        [2, 0, 0, 0],
        [2, 0, 0, 0],
        [2, 0, 0, 0],
    ];
    let weights: [[f32; 4]; 9] = [[1.0, 0.0, 0.0, 0.0]; 9];
    let indices: [u16; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];
    let binds: Vec<Mat4> = STANDS.iter().map(|at| Mat4::from_translation(-Vec3::from_array(*at))).collect();

    let times: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
    let swing = |size: f32| [0.0, size, 0.0, -size, 0.0].map(turn_x);
    let hips: [[f32; 3]; 5] =
        [[0.0, 0.95, 0.0], [0.0, 0.98, 0.0], [0.0, 0.95, 0.0], [0.0, 0.98, 0.0], [0.0, 0.95, 0.0]];
    // Idle: two cubic keys, in tangent, value, out tangent for each.
    let idle_times: [f32; 2] = [0.0, 1.0];
    let idle: [[f32; 4]; 6] = [
        [0.0; 4],
        turn_x(0.0),
        [0.15, 0.0, 0.0, 0.0],
        [0.15, 0.0, 0.0, 0.0],
        turn_x(0.3),
        [0.0; 4],
    ];

    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<String> = Vec::new();
    let mut put = |bytes: Vec<u8>| {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        views.push(format!("{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{}}}", bin.len(), bytes.len()));
        bin.extend(bytes);
    };
    let floats = |v: &mut dyn Iterator<Item = f32>| v.flat_map(f32::to_le_bytes).collect::<Vec<u8>>();
    put(floats(&mut positions.iter().flatten().copied())); // 0
    put(joints.iter().flatten().copied().collect()); // 1
    put(floats(&mut weights.iter().flatten().copied())); // 2
    put(indices.iter().flat_map(|i| i.to_le_bytes()).collect()); // 3
    put(floats(&mut binds.iter().flat_map(|m| m.to_cols_array()))); // 4
    put(floats(&mut times.iter().copied())); // 5
    put(floats(&mut swing(0.6).iter().flatten().copied())); // 6 LeftLeg
    put(floats(&mut swing(-0.6).iter().flatten().copied())); // 7 RightLeg
    put(floats(&mut swing(-0.45).iter().flatten().copied())); // 8 LeftArm
    put(floats(&mut swing(0.45).iter().flatten().copied())); // 9 RightArm
    put(floats(&mut hips.iter().flatten().copied())); // 10 Hips
    put(floats(&mut idle_times.iter().copied())); // 11
    put(floats(&mut idle.iter().flatten().copied())); // 12

    let accessor = |view: usize, kind: u32, count: usize, ty: &str, more: &str| {
        format!("{{\"bufferView\":{view},\"componentType\":{kind},\"count\":{count},\"type\":\"{ty}\"{more}}}")
    };
    let accessors = [
        accessor(0, 5126, 9, "VEC3", ",\"min\":[-0.16,0.08,0],\"max\":[0.16,1.78,0]"),
        accessor(1, 5121, 9, "VEC4", ""),
        accessor(2, 5126, 9, "VEC4", ""),
        accessor(3, 5123, 9, "SCALAR", ""),
        accessor(4, 5126, 11, "MAT4", ""),
        accessor(5, 5126, 5, "SCALAR", ",\"min\":[0],\"max\":[1]"),
        accessor(6, 5126, 5, "VEC4", ""),
        accessor(7, 5126, 5, "VEC4", ""),
        accessor(8, 5126, 5, "VEC4", ""),
        accessor(9, 5126, 5, "VEC4", ""),
        accessor(10, 5126, 5, "VEC3", ""),
        accessor(11, 5126, 2, "SCALAR", ",\"min\":[0],\"max\":[1]"),
        accessor(12, 5126, 6, "VEC4", ""),
    ];
    // Node places are local: each joint hangs below the one above it.
    let node = |name: &str, at: [f32; 3], more: &str| format!("{{\"name\":\"{name}\",\"translation\":{at:?}{more}}}");
    let nodes = [
        node("Hips", STANDS[0], ",\"children\":[1,7,9]"),
        node("Spine", [0.0, 0.25, 0.0], ",\"children\":[2,3,5]"),
        node("Head", [0.0, 0.45, 0.0], ""),
        node("LeftArm", [0.22, 0.35, 0.0], ",\"children\":[4]"),
        node("LeftForearm", [0.05, -0.28, 0.0], ""),
        node("RightArm", [-0.22, 0.35, 0.0], ",\"children\":[6]"),
        node("RightForearm", [-0.05, -0.28, 0.0], ""),
        node("LeftLeg", [0.11, -0.05, 0.0], ",\"children\":[8]"),
        node("LeftShin", [0.0, -0.42, 0.0], ""),
        node("RightLeg", [-0.11, -0.05, 0.0], ",\"children\":[10]"),
        node("RightShin", [0.0, -0.42, 0.0], ""),
        "{\"name\":\"Body\",\"mesh\":0,\"skin\":0}".to_string(),
    ];
    let channel = |sampler: usize, node: usize, path: &str| {
        format!("{{\"sampler\":{sampler},\"target\":{{\"node\":{node},\"path\":\"{path}\"}}}}")
    };
    let gltf = format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0,11]}}],\"nodes\":[{}],\
        \"meshes\":[{\"primitives\":[{\"attributes\":{\"POSITION\":0,\"JOINTS_0\":1,\"WEIGHTS_0\":2},\
        \"indices\":3,\"material\":0}]}],\
        \"materials\":[{{\"name\":\"Skin\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[0.85,0.62,0.48,1]}}}}],\
        \"skins\":[{{\"name\":\"Human\",\"joints\":[0,1,2,3,4,5,6,7,8,9,10],\"inverseBindMatrices\":4}}],\
        \"animations\":[\
        {{\"name\":\"Idle\",\"samplers\":[{{\"input\":11,\"output\":12,\"interpolation\":\"CUBICSPLINE\"}}],\
        \"channels\":[{}]}},\
        {{\"name\":\"Walk\",\"samplers\":[{{\"input\":5,\"output\":6}},{{\"input\":5,\"output\":7}},\
        {{\"input\":5,\"output\":8}},{{\"input\":5,\"output\":9}},{{\"input\":5,\"output\":10}}],\
        \"channels\":[{},{},{},{},{}]}}],\
        \"buffers\":[{{\"uri\":\"human.bin\",\"byteLength\":{}}}],\"bufferViews\":[{}],\"accessors\":[{}]}}",
        nodes.join(","),
        channel(0, 2, "rotation"),
        channel(0, 7, "rotation"),
        channel(1, 9, "rotation"),
        channel(2, 3, "rotation"),
        channel(3, 5, "rotation"),
        channel(4, 0, "translation"),
        bin.len(),
        views.join(","),
        accessors.join(","),
    );
    (gltf, bin)
}

#[test]
fn a_rigged_human_walks_when_the_file_is_imported() {
    let dir = std::env::temp_dir().join(format!("kore-studio-human-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (gltf, bin) = human();
    std::fs::write(dir.join("human.gltf"), gltf).unwrap();
    std::fs::write(dir.join("human.bin"), bin).unwrap();

    let start = Project::new("human");
    let import = import_file(&start, &dir.join("human.gltf")).unwrap();
    assert!(import.report.skipped.is_empty(), "{:?}", import.report.skipped);
    // Walk and Idle; the cubic head turn is baked to more keys than it had.
    assert_eq!((import.report.clips, import.report.tracks, import.report.shots), (2, 6, 1));
    assert!(import.report.keys > 27, "{} keys", import.report.keys);

    let (mut p, mut h) = (start.clone(), History::default());
    h.run(&mut p, "Import", import.command).unwrap();
    assert!(p.rigs().contains_key("Human"), "the skin came in as a rig");
    let walk = &p.timeline().clips["Walk"];
    assert!((walk.seconds - 1.0).abs() < 1e-6);
    let shot = p.timeline().shots.values().next().unwrap();
    assert_eq!(shot.plays.len(), 1);
    assert_eq!(shot.plays[0].clip, "Walk", "the walk plays, not the idle");
    assert!(shot.plays[0].looped);

    // A quarter into the step the legs are against each other and the arms
    // against the legs; at the start and after one loop they are at rest.
    let turn = |p: &Project, name: &str| {
        let id = p.scene().find_by_name(name).unwrap();
        p.scene().get(id).unwrap().transform.rotation.x
    };
    let at = |t: f32| animation::frame_at(&p, t).first;
    let (rest, step) = (at(0.0), at(0.25));
    assert!(turn(&rest, "LeftLeg").abs() < 1e-6);
    assert!(turn(&step, "LeftLeg") > 0.25, "left leg forward: {}", turn(&step, "LeftLeg"));
    assert!(turn(&step, "RightLeg") < -0.25, "right leg back: {}", turn(&step, "RightLeg"));
    assert!(turn(&step, "LeftArm") < -0.15, "left arm against the left leg");
    assert!(turn(&step, "RightArm") > 0.15, "right arm against the right leg");
    let hips = |p: &Project| p.scene().world(p.scene().find_by_name("Hips").unwrap()).w_axis.y;
    assert!(hips(&step) > hips(&rest) + 0.02, "the hips bob as he walks");

    // The skinned shin follows the leg: its lowest point swings forward.
    let shin = |t: f32| {
        let shown = studio_killer::film::frame_at(&p, t).first;
        let body = shown.scene().find_by_name("Body").unwrap();
        let NodeKind::Mesh { mesh, .. } = shown.scene().get(body).unwrap().kind else { panic!("Body is a mesh") };
        shown.meshes()[&mesh].data.positions[0][2]
    };
    assert!(shin(0.25).abs() > 0.05, "the body skin follows the walk: {}", shin(0.25));
    assert!(shin(0.0).abs() < 1e-4, "at rest the skin is where it was bound");

    h.undo(&mut p);
    assert_eq!(p, start, "undo removes the human, his rig and his walk");
    let _ = std::fs::remove_dir_all(&dir);
}
