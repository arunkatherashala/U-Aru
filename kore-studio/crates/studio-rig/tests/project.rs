//! R5 and R7 to R11 of docs/P5_rig.md: rigs inside projects.

use killer_vm::rigging::cycle;
use killer_vm::{content, run_killer_stage};
use std::collections::BTreeMap;
use std::sync::Arc;
use studio_core::animation::{forget_nodes, frame_at, on_node};
use studio_core::glam::{Mat4, Quat, Vec3};
use studio_core::skeleton::{Bend, Bone, Ik, Influence, Place, Pose, Rig, Skin, Solver, Weights};
use studio_core::testkit::{random_command, random_project, Rng};
use studio_core::timeline::{Clip, Cut, Play, Property, Shot};
use studio_core::{Command, History, MeshSource, NodeId, NodeKind, Project, Transform};
use studio_killer::film;
use studio_rig::{capture, retarget, solve};

/// The biped of the content folder with some more Killer text.
fn biped(more: &str) -> Project {
    let text = content::text("rigs/biped.killer").unwrap() + "\n" + more;
    studio_killer::build(&run_killer_stage(&text).unwrap(), BTreeMap::new()).unwrap()
}

fn rig(p: &Project) -> Arc<Rig> {
    p.rigs()["Walker"].clone()
}

fn play(p: &mut Project, plays: Vec<Play>, seconds: f32) {
    let shot = Shot { plays, ..Shot::new(seconds) };
    Command::Batch(vec![
        Command::PutShot { name: "s".into(), to: Some(Box::new(shot)) },
        Command::SetCuts(vec![Cut { shot: "s".into(), dissolve: 0.0 }]),
    ])
    .apply(p)
    .unwrap();
}

fn world(p: &Project, node: u64) -> Mat4 {
    p.scene().world(NodeId(node))
}

fn turn(p: &Project, node: u64) -> Quat {
    p.scene().get(NodeId(node)).unwrap().transform.rotation
}

fn set_ik(p: &mut Project, change: impl Fn(&mut Ik)) {
    let mut r = (*rig(p)).clone();
    r.iks.iter_mut().for_each(change);
    Command::PutRig { name: "Walker".into(), to: Some(Arc::new(r)) }.apply(p).unwrap();
}

#[test]
fn r5_blend_goes_from_the_keyed_pose_to_the_target() {
    let mut p = biped("");
    let r = rig(&p);
    let k = r.ik("Foot.L").unwrap().clone();
    let (thigh, shin) = (r.bones[r.chain(&k)[0]].node, r.bones[r.chain(&k)[1]].node);
    let t = Transform { rotation: Quat::from_rotation_x(-0.3), ..p.scene().get(NodeId(thigh)).unwrap().transform };
    let goal = Transform::at(Vec3::new(0.1, 0.4, 0.2));
    Command::SetTransform { node: NodeId(thigh), to: t }.apply(&mut p).unwrap();
    Command::SetTransform { node: NodeId(k.target), to: goal }.apply(&mut p).unwrap();
    let shown = |blend: f32| {
        let mut p = p.clone();
        set_ik(&mut p, |k| k.blend = blend);
        solve(&mut p);
        p
    };
    let fk = shown(0.0);
    assert_eq!(turn(&fk, thigh).to_array().map(f32::to_bits), t.rotation.to_array().map(f32::to_bits));
    assert_eq!(turn(&fk, shin), turn(&p, shin));
    let ik = shown(1.0);
    assert!((world(&ik, r.bones[k.bone].node).w_axis.truncate() - goal.translation).length() < 1e-4);
    let mut last = turn(&fk, thigh);
    for i in 1..=100 {
        let now = turn(&shown(i as f32 / 100.0), thigh);
        assert!(last.angle_between(now) < 0.05, "a jump at {i} %");
        last = now;
    }
    assert!(last.angle_between(turn(&ik, thigh)) < 1e-4);
    // A hidden target switches the chain off.
    let mut hidden = p.clone();
    Command::SetVisible { node: NodeId(k.target), to: false }.apply(&mut hidden).unwrap();
    solve(&mut hidden);
    assert_eq!(turn(&hidden, thigh), t.rotation);
}

#[test]
fn r5_an_unreachable_target_is_reported() {
    let mut p = biped("");
    let r = rig(&p);
    let k = r.ik("Foot.L").unwrap();
    assert!(solve(&mut p.clone()).iter().all(|s| s.met));
    Command::SetTransform { node: NodeId(k.target), to: Transform::at(Vec3::new(0.1, -1.0, 0.0)) }
        .apply(&mut p)
        .unwrap();
    let s = solve(&mut p);
    let hip = world(&p, r.bones[r.chain(k)[0]].node).w_axis.truncate();
    let leg: f32 = 0.43f32.hypot(0.005) + 0.435f32.hypot(0.005);
    let want = (hip - Vec3::new(0.1, -1.0, 0.0)).length() - leg;
    assert!(!s[0].met && (s[0].missing - want).abs() < 1e-3, "{s:?} {want}");
    assert!(s[1].met);
}

// ------------------------------------------------------------ random rigs

fn random_place(r: &mut Rng) -> Place {
    let t = studio_core::testkit::random_transform(r);
    Place { at: t.translation.into(), turn: t.rotation.into(), scale: t.scale.into() }
}

/// A rig on nodes the scene has; sometimes one that does not fit.
fn random_rig(p: &Project, r: &mut Rng) -> Option<Rig> {
    let all: Vec<NodeId> = p.scene().walk().iter().map(|v| v.id).collect();
    let root = *all.get(r.below(all.len()))?;
    let mut below = p.scene().descendants(root);
    below.retain(|n| *n != root);
    let mut rig = Rig { root: root.0, ..Rig::default() };
    below.retain(|_| r.below(3) > 0);
    for n in &below {
        let mut parent = p.scene().get(*n)?.parent;
        let found = loop {
            match parent {
                Some(a) if a == root => break None,
                Some(a) => match rig.bones.iter().position(|b| b.node == a.0) {
                    Some(i) => break Some(i),
                    None => parent = p.scene().get(a)?.parent,
                },
                None => break None,
            }
        };
        let i = rig.bones.len();
        rig.bones.push(Bone {
            name: format!("bone \"{i}\"\nపండు"),
            node: n.0,
            parent: found,
            rest: random_place(r),
            tail: r.vec3(1.0).into(),
            radius: [r.unit(), r.unit()],
            limit: (r.below(3) == 0).then(|| [[-r.unit() * 90.0; 3], [r.unit() * 90.0; 3]]),
        });
    }
    if rig.bones.is_empty() {
        return None;
    }
    let bones = rig.bones.len();
    for i in 0..r.below(12) {
        let solver = [Solver::TwoBone, Solver::Fabrik, Solver::Ccd, Solver::LookAt][r.below(4)];
        let k = Ik {
            name: format!("ik {i}"),
            solver,
            bone: r.below(bones),
            chain: if solver == Solver::Fabrik { 1 } else { 2 },
            target: all[r.below(all.len())].0,
            pole: (r.below(2) == 0).then(|| all[r.below(all.len())].0),
            blend: r.unit(),
            turn: r.below(2) == 0,
            aim: [r.unit(), 1.0, 0.0],
        };
        // Keep the ones that are right in themselves.
        rig.iks.push(k);
        if rig.check().is_err() && r.below(10) > 0 {
            rig.iks.pop();
        }
    }
    for (id, n) in p.scene().iter() {
        let NodeKind::Mesh { mesh, .. } = n.kind else { continue };
        if r.below(3) > 0 {
            continue;
        }
        let vertices = p.meshes()[&mesh].data.positions.len();
        let one = |r: &mut Rng| {
            let all: Vec<(u16, f32)> = (0..1 + r.below(5)).map(|_| (r.below(bones) as u16, r.unit())).collect();
            Influence::from_any(all, 0)
        };
        let some: Vec<Influence> = (0..3).map(|_| one(r)).collect();
        let weights = match r.below(2) {
            0 => Weights::Auto { falloff: r.range(0.5, 32.0) },
            _ => Weights::Stored((0..vertices).map(|_| some[r.below(3)]).collect()),
        };
        rig.skins.insert(id.0, Skin { weights, dual: r.below(2) == 0, bind: random_place(r) });
    }
    for i in 0..r.below(3) {
        let bend = |r: &mut Rng| Bend {
            turn: random_place(r).turn,
            shift: if r.below(2) == 0 { [0.0; 3] } else { r.color() },
        };
        let pose: Pose = (0..r.below(4)).map(|_| (rig.bones[r.below(bones)].name.clone(), bend(r))).collect();
        rig.poses.insert(format!("pose {i}"), pose);
    }
    Some(rig)
}

fn random_edit(p: &Project, r: &mut Rng) -> Command {
    let name = ["Hero", "rig \"2\""][r.below(2)].to_string();
    match r.below(8) {
        0 | 1 => match random_rig(p, r) {
            Some(rig) => Command::PutRig { name, to: Some(Arc::new(rig)) },
            None => Command::PutRig { name, to: None },
        },
        2 => {
            // Delete a node the way the editor does.
            let ids: Vec<NodeId> = p.scene().iter().map(|(id, _)| id).collect();
            let Some(node) = ids.get(r.below(ids.len())).copied() else { return Command::Batch(Vec::new()) };
            let mut all = forget_nodes(p, &p.scene().descendants(node));
            all.push(Command::Remove { node });
            Command::Batch(all)
        }
        _ => random_command(p, r),
    }
}

/// A random project with at least one rig.
fn rigged(seed: u64) -> Project {
    let mut r = Rng::new(seed ^ 0x5151);
    let mut p = random_project(seed);
    for _ in 0..10 {
        let _ = random_edit(&p, &mut r).apply(&mut p);
    }
    for _ in 0..2000 {
        if !p.rigs().is_empty() {
            break;
        }
        if let Some(rig) = random_rig(&p, &mut r) {
            let _ = Command::PutRig { name: "Hero".into(), to: Some(Arc::new(rig)) }.apply(&mut p);
        }
        let _ = random_command(&p, &mut r).apply(&mut p);
    }
    p
}

#[test]
fn r7_rigs_survive_text_and_files_unchanged() {
    // Every one of the 200 has a rig.
    let (mut rigs, mut skins, mut iks) = (0, 0, 0);
    for seed in 0..200 {
        let p = rigged(seed);
        let text = studio_killer::to_killer(&p);
        let stage = run_killer_stage(&text).unwrap_or_else(|e| panic!("seed {seed}: {}", e.0));
        assert_eq!(stage.to_killer(), text, "seed {seed}");
        let stored = p.meshes().iter().filter(|(_, m)| m.source == MeshSource::Imported);
        let back = studio_killer::build(&stage, stored.map(|(id, m)| (id.0, m.data.clone())).collect()).unwrap();
        assert_eq!(back, p, "seed {seed}");
        let bytes = studio_project::encode(&p);
        let loaded = studio_project::decode(&bytes).unwrap();
        assert_eq!(loaded, p);
        assert_eq!(studio_project::encode(&loaded), bytes);
        assert!(!p.rigs().is_empty(), "seed {seed}");
        rigs += p.rigs().len();
        skins += p.rigs().values().map(|r| r.skins.len()).sum::<usize>();
        iks += p.rigs().values().map(|r| r.iks.len()).sum::<usize>();
        // Whatever the numbers are: a picture can be made, without NaN.
        let shown = film::frame_at(&p, 0.3).first;
        let good = |m: &studio_core::MeshAsset| m.data.positions.iter().flatten().all(|v| v.is_finite());
        assert!(shown.meshes().values().all(|m| good(m)), "seed {seed}");
        assert!(shown.scene().iter().all(|(_, n)| n.transform.is_finite()), "seed {seed}");
    }
    println!("{rigs} rigs, {skins} skins, {iks} chains");
    assert!(rigs >= 200 && skins > 50 && iks > 50, "{rigs} {skins} {iks}");
}

#[test]
fn r8_undo_and_redo_with_rigs() {
    let (mut rig_edits, mut refused) = (0, 0);
    for seed in 0..200 {
        let mut r = Rng::new(seed ^ 0xABCD);
        let start = rigged(seed);
        let (mut p, mut h) = (start.clone(), History::default());
        for _ in 0..60 {
            let c = random_edit(&p, &mut r);
            let before = p.clone();
            let is_rig = matches!(c, Command::PutRig { .. });
            match h.run(&mut p, "edit", c) {
                Ok(()) => rig_edits += usize::from(is_rig && p.rigs() != before.rigs()),
                Err(_) => {
                    refused += 1;
                    assert_eq!(p, before, "seed {seed}: a refused edit changed something");
                }
            }
            // Every link is good at every step.
            p.clone().with_rigs(p.rigs().clone()).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        }
        let end = p.clone();
        while h.undo(&mut p).is_some() {}
        assert_eq!(p, start, "seed {seed}");
        while h.redo(&mut p).is_some() {}
        assert_eq!(p, end, "seed {seed}");
    }
    assert!(rig_edits > 500 && refused > 200, "{rig_edits} {refused}");
}

#[test]
fn r8_deleting_a_bone_cleans_the_rig_up() {
    let mut p = biped("");
    let r = rig(&p);
    let shin = NodeId(r.bones[r.bone("Shin.L").unwrap()].node);
    assert!(Command::Remove { node: shin }.apply(&mut p).is_err(), "the rig still needs it");
    let mut all = forget_nodes(&p, &p.scene().descendants(shin));
    all.push(Command::Remove { node: shin });
    let whole = p.clone();
    let undo = Command::Batch(all).apply(&mut p).unwrap();
    let r = rig(&p);
    assert!(r.bone("Shin.L").is_none() && r.bone("Foot.L").is_none() && r.ik("Foot.L").is_none());
    assert!(r.ik("Foot.R").is_some() && r.skins.len() == 1);
    film::frame_at(&p, 0.0);
    undo.apply(&mut p).unwrap();
    assert_eq!(p, whole);
}

// ------------------------------------------------------------ poses, clips, cycles

#[test]
fn r9_poses_become_keys_and_blend() {
    let text = "clip \"A\" { pose 0, \"Walker\", \"Rest\"  pose 1, \"Walker\", \"Guard\" }\nclip \"B\" { duration 1  pose 0, \"Walker\", \"Kick\" }";
    let mut p = biped(text);
    play(&mut p, vec![Play::new("A"), Play { weight: 0.25, ..Play::new("B") }], 2.0);
    let r = rig(&p);
    let arm = r.bone("Forearm.L").unwrap();
    let node = r.bones[arm].node;
    let angle = |t: f32| turn(&frame_at(&p, t).first, node).angle_between(Quat::IDENTITY).to_degrees();
    // Both poses turn the forearm around X: -105 degrees and -60 degrees.
    assert!((angle(1.0) - (105.0 * 0.75 + 60.0 * 0.25)).abs() < 1e-2, "{}", angle(1.0));
    assert!((angle(0.5) - (52.5 * 0.75 + 60.0 * 0.25)).abs() < 1e-2, "{}", angle(0.5));
    play(&mut p, vec![Play::new("A")], 2.0);
    let shown = frame_at(&p, 1.0).first;
    let guard = &r.poses["Guard"];
    for (name, got) in capture(&shown, &r) {
        let want = guard[&name];
        let off = Quat::from_array(got.turn).dot(Quat::from_array(want.turn)).abs();
        assert!(2.0 * (1.0 - off).max(0.0).sqrt() < 1e-3 && (0..4).all(|i| (got.turn[i] - want.turn[i]).abs() < 1e-5));
    }
    assert_eq!(capture(&shown, &r).len(), guard.len());
}

/// The same person in another size, with longer legs when `legs` is not 1.
fn resized(size: f32, legs: f32) -> Rig {
    let mut r = (*rig(&biped(""))).clone();
    for b in &mut r.bones {
        let more = if b.name.starts_with("Shin") || b.name.starts_with("Foot") { size * legs } else { size };
        b.rest.at = b.rest.at.map(|v| v * more);
    }
    r
}

#[test]
fn r9_a_clip_moves_to_another_skeleton() {
    let p = biped("");
    let from = rig(&p);
    let walk = cycle(&from, "walk", &[]).unwrap();
    let same = retarget(&walk, &from, &from);
    assert!(same.skipped.is_empty(), "{:?}", same.skipped);
    for (id, keys) in &walk.tracks {
        for (a, b) in keys.iter().zip(&same.clip.tracks[id]) {
            assert!((0..4).all(|i| (a.value[i] - b.value[i]).abs() < 1e-5), "{id:?}");
        }
    }
    let to = resized(1.3, 1.2);
    let moved = retarget(&walk, &from, &to).clip;
    assert_eq!(moved.tracks.len(), walk.tracks.len());
    let hips = &from.bones[0];
    for b in &from.bones {
        let other = &to.bones[to.bone(&b.name).unwrap()];
        let (Some(a), Some(c)) = (
            walk.tracks.get(&on_node(NodeId(b.node), Property::Rotation)),
            moved.tracks.get(&on_node(NodeId(other.node), Property::Rotation)),
        ) else {
            continue;
        };
        for (a, c) in a.iter().zip(c) {
            let (a, c) = (b.bend_of(b.rest.at, a.value).turn, other.bend_of(other.rest.at, c.value).turn);
            assert!((0..4).all(|i| (a[i] - c[i]).abs() < 1e-4), "{}", b.name);
        }
    }
    let place = on_node(NodeId(hips.node), Property::Position);
    for (a, c) in walk.tracks[&place].iter().zip(&moved.tracks[&place]) {
        // Shin and foot are 1.3 * 1.2 times as long.
        let (a, c) = (a.value[1] - hips.rest.at[1], c.value[1] - to.bones[0].rest.at[1]);
        assert!((c - a * 1.56).abs() < 1e-3, "{a} {c}");
    }
    // A clip for a rig without left arm: that is told.
    let mut one_arm = (*from).clone();
    one_arm.bones.iter_mut().filter(|b| b.name == "Hand.L").for_each(|b| b.name = "Hook".into());
    let mut greedy = walk.clone();
    let hand = from.bones[from.bone("Hand.L").unwrap()].node;
    greedy.tracks.insert(
        on_node(NodeId(hand), Property::Rotation),
        walk.tracks[&on_node(NodeId(hips.node), Property::Rotation)].clone(),
    );
    assert_eq!(retarget(&greedy, &from, &one_arm).skipped.len(), 1);
}

/// Lowest point of both feet, and the places of both ankles.
fn feet(p: &Project, r: &Rig) -> [(f32, Vec3); 2] {
    ["Foot.L", "Foot.R"].map(|name| {
        let b = &r.bones[r.bone(name).unwrap()];
        let m = world(p, b.node);
        let low = [(Vec3::ZERO, b.radius[0]), (Vec3::from_array(b.tail), b.radius[1])]
            .map(|(at, thick)| m.transform_point3(at).y - thick);
        (low[0].min(low[1]), m.w_axis.truncate())
    })
}

fn settings(list: &[(&str, f32)]) -> Vec<(String, f32)> {
    list.iter().map(|(n, v)| (n.to_string(), *v)).collect()
}

/// The posed biped at `n` moments of one round of a clip.
fn round(clip: &Clip, n: usize) -> Vec<Project> {
    let mut p = biped("");
    Command::PutClip { name: "c".into(), to: Some(Box::new(clip.clone())) }.apply(&mut p).unwrap();
    play(&mut p, vec![Play::new("c")], clip.seconds);
    (0..=n)
        .map(|i| {
            let mut p = frame_at(&p, clip.seconds * i as f32 / n as f32).first;
            for s in solve(&mut p) {
                assert!(s.met, "{} at {i} of {n}: {} m away", s.ik, s.missing);
            }
            p
        })
        .collect()
}

fn same_pose(a: &Project, b: &Project, r: &Rig) {
    for bone in &r.bones {
        let (a, b) = (world(a, bone.node), world(b, bone.node));
        assert!(a.abs_diff_eq(b, 1e-4), "{}", bone.name);
    }
}

#[test]
fn r10_walk_and_run_keep_their_feet_on_the_ground() {
    let r = rig(&biped(""));
    let walks = [&[][..], &[("stride", 0.7), ("speed", 0.8)], &[("stride", 1.3), ("speed", 1.6), ("bounce", 0.03)]];
    let runs = [&[][..], &[("stride", 1.6), ("speed", 2.4)], &[("stride", 2.4), ("speed", 4.0), ("bounce", 0.05)]];
    for (kind, list) in [("walk", walks), ("run", runs)] {
        for s in list {
            let clip = cycle(&r, kind, &settings(s)).unwrap();
            let start = if kind == "walk" { (1.1, 1.2) } else { (2.1, 3.0) };
            let speed = s.iter().find(|(n, _)| *n == "speed").map_or(start.1, |(_, v)| *v);
            let n = 240;
            let frames = round(&clip, n);
            same_pose(&frames[0], &frames[n], &r);
            // The character moves forward: that is where the feet are on the ground.
            let step = clip.seconds / n as f32 * speed;
            let all: Vec<_> = frames.iter().map(|p| feet(p, &r)).collect();
            let (stand, mut in_air, mut slide) = (0.075 + 1e-3, 0, 0.0f32);
            for foot in 0..2 {
                let mut first: Option<f32> = None;
                for (i, f) in all.iter().enumerate() {
                    let (low, at) = f[foot];
                    assert!(low >= -0.01, "{kind} {s:?}: a foot is {low} m deep at {i}");
                    let ground = at.z + step * i as f32;
                    if at.y <= stand {
                        slide = slide.max((ground - *first.get_or_insert(ground)).abs());
                    } else {
                        first = None;
                    }
                }
            }
            for f in &all {
                in_air += usize::from(f.iter().all(|(_, at)| at.y > stand));
            }
            println!("{kind} {s:?}: slides {slide} m, {in_air} of {n} in the air");
            assert!(slide <= 0.01, "{kind} {s:?}: slides {slide} m");
            assert_eq!(in_air == 0, kind == "walk", "{kind} {s:?}: {in_air} moments in the air");
        }
    }
}

#[test]
fn r10_a_jump_reaches_its_height() {
    let r = rig(&biped(""));
    let ankle = 0.075;
    for height in [0.2, 0.35, 0.6] {
        let clip = cycle(&r, "jump", &settings(&[("height", height)])).unwrap();
        let n = 400;
        let frames = round(&clip, n);
        same_pose(&frames[0], &frames[n], &r);
        let hips = |p: &Project| world(p, r.bones[0].node).w_axis.y;
        let top = frames.iter().map(hips).fold(0.0, f32::max) - hips(&frames[0]);
        assert!((top - height).abs() <= 0.05 * height, "{top} instead of {height}");
        let mut slide = 0.0f32;
        for p in &frames {
            for (i, (low, at)) in feet(p, &r).into_iter().enumerate() {
                assert!(low >= -0.01);
                if at.y <= ankle + 1e-3 {
                    slide = slide.max(at.xz_length([0.1, -0.1][i]));
                }
            }
        }
        assert!(slide <= 0.01, "{slide}");
    }
}

trait Flat {
    fn xz_length(self, x: f32) -> f32;
}
impl Flat for Vec3 {
    /// Distance on the ground from the place where the foot rests.
    fn xz_length(self, x: f32) -> f32 {
        (self.x - x).hypot(self.z)
    }
}

#[test]
fn r11_the_same_moment_is_always_the_same() {
    let mut p = biped("cycle \"W\" { rig \"Walker\"  kind \"walk\" }");
    play(&mut p, vec![Play { looped: true, ..Play::new("W") }], 5.0);
    let bits = |t: f32| -> Vec<u32> {
        let f = film::frame_at(&p, t).first;
        let mesh = f.meshes().values().next_back().unwrap();
        mesh.data.positions.iter().chain(&mesh.data.normals).flatten().map(|v| v.to_bits()).collect()
    };
    let first: Vec<_> = (0..40).map(|i| bits(i as f32 / 8.0)).collect();
    let mut r = Rng::new(8);
    for _ in 0..80 {
        let i = r.below(40);
        assert!(bits(i as f32 / 8.0) == first[i], "moment {i}");
    }
    assert!(first[1] != first[2]);
}
