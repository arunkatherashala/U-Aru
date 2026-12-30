//! K Studios Mansion + Character animation validation scene.
//!
//! Sai's pipeline, implemented end to end in-engine:
//! 1. Storyboard/layout: 4s shot — fruit hero walks up the path,
//!    climbs the steps, opens the mansion door, steps into the
//!    warm foyer (blocking fixed by `mansion_pose` keyframes).
//! 2. Modular mansion: wall panel / pillar / step / window /
//!    banister modules instanced (repeated nodes) into facade +
//!    foyer + staircase, never one hardcoded blob.
//! 3. Rigging: framework character on the standard humanoid rig
//!    (18 bones, IK-planted walk clip retargeted unchanged).
//! 4. Texturing: PBR stone / marble checker / wood / roof tile
//!    with procedural surface detail + imperfections.
//! 5. Animation: keyframed root path with ease-in/out, walk
//!    cycle, door hinge, arm reach, secondary motion (cape lag,
//!    chandelier sway, candle flicker — deterministic).
//! 6. Lighting: cool moonlight outside vs warm chandelier /
//!    fireplace / lantern point lights inside.
//!
//! Honest limits: CPU renderer, procedural character (not
//! sculpted), instancing is repeated scene nodes (no GPU
//! instanced draw yet), no sound.

use crate::animation::capture_rest;
use crate::framework::{build_character, standard_clips, CharacterConfig};
use crate::math::{Quat, Vec3};
use crate::scene::{Color, Light, Material, Mesh, Node, QualityProfile, Scene};
use crate::validate::validate_scene;

pub const MANSION_DURATION: f32 = 4.0;

/// Ease-in/out cubic (graph-editor style smooth keys).
pub fn ease_in_out(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    if u < 0.5 { 4.0 * u * u * u } else { 1.0 - (-2.0 * u + 2.0).powi(3) / 2.0 }
}
fn seg(t: f32, a: f32, b: f32) -> f32 { ease_in_out((t - a) / (b - a)) }
fn lerp(a: f32, b: f32, u: f32) -> f32 { a + (b - a) * u }

/// One sampled animation pose (the shot's keyframe layout).
#[derive(Clone, Copy, Debug)]
pub struct MansionPose {
    pub char_pos: Vec3,
    pub char_yaw: f32,
    pub door_angle: f32,     // radians, 0 = closed
    pub arm_reach: f32,      // 0..1 right-arm reach to handle
    pub cape_lag: f32,       // secondary-motion cape swing
    pub chandelier_sway: f32,
    pub candle_flicker: f32, // 0.9..1.1 deterministic
    pub walking: bool,
}

/// Keyframe layout (seconds):
/// 0.0-1.7 walk path -> steps, 1.7-2.0 reach handle,
/// 2.0-2.7 door swings open (ease), 2.6-3.6 step inside,
/// 3.6-4.0 settle in foyer, warm light spills out.
pub fn mansion_pose(t: f32) -> MansionPose {
    let t = t.clamp(0.0, MANSION_DURATION);
    // Root path keys: start, path end, threshold, inside.
    let keys: [(f32, Vec3); 4] = [
        (0.0, Vec3::new(-3.4, 0.0, 3.2)),
        (1.7, Vec3::new(-0.4, 0.0, -1.7)),
        (2.6, Vec3::new(0.0, 0.42, -3.55)),
        (3.6, Vec3::new(0.25, 0.42, -4.85)),
    ];
    let mut pos = keys[3].1;
    for w in keys.windows(2) {
        if t <= w[1].0 {
            // Walk segments ease only at the very start/stop of
            // the whole shot; mid keys stay near-constant speed.
            let u = (t - w[0].0) / (w[1].0 - w[0].0);
            let e = if w[0].0 == 0.0 { seg(t, 0.0, 1.7) }
                    else if w[1].0 >= 3.6 { ease_in_out(u) }
                    else { u };
            pos = w[0].1.lerp(w[1].1, e.clamp(0.0, 1.0));
            break;
        }
    }
    if t > 3.6 { pos = keys[3].1; }
    // Face travel direction, then turn to face the foyer/camera
    // three-quarter for the settle (acting beat).
    let yaw_walk = (keys[1].1.x - keys[0].1.x).atan2(keys[1].1.z - keys[0].1.z);
    let yaw = lerp(yaw_walk, 0.35, seg(t, 3.3, 4.0)); // settle: turn to camera in doorway
    let door_angle = -1.85 * seg(t, 2.0, 2.7);
    let arm_reach = seg(t, 1.7, 2.05) * (1.0 - seg(t, 2.7, 3.1));
    // Secondary motion: cape lags the root acceleration, settles
    // with a damped swing after the stop.
    let cape_lag = 0.30 * seg(t, 0.0, 0.8) * (1.0 - seg(t, 3.4, 4.0))
        + 0.10 * ((t - 3.6).max(0.0) * 6.0).sin() * (-(t - 3.6).max(0.0) * 2.2).exp()
        + 0.05 * (t * 5.2).sin() * seg(t, 0.2, 1.0) * (1.0 - seg(t, 3.2, 3.8));
    MansionPose {
        char_pos: pos,
        char_yaw: yaw,
        door_angle,
        arm_reach,
        cape_lag,
        chandelier_sway: 0.045 * (t * 1.9).sin() + 0.05 * seg(t, 2.0, 2.7) * (t * 3.1).sin(),
        candle_flicker: 1.0 + 0.07 * (t * 11.0).sin() + 0.04 * (t * 23.7).sin(),
        walking: t < 3.55,
    }
}

// ---- modular mansion parts (instanced by repetition) ----

fn bx(parent: &mut Node, name: &str, size: Vec3, mat: Material, pos: Vec3) {
    parent.children.push(Node::new(name)
        .with_mesh(Mesh::box_mesh(size), mat).at(pos));
}
fn cyl(parent: &mut Node, name: &str, r: f32, h: f32, mat: Material, pos: Vec3) {
    parent.children.push(Node::new(name)
        .with_mesh(Mesh::cylinder(r, h, 20), mat).at(pos));
}

/// Window module: glowing pane + mullion cross + stone arch trim.
fn window_module(parent: &mut Node, name: &str, pos: Vec3, warm: f32) {
    let mut w = Node::new(name).at(pos);
    let pane = Material::glowing(Color::rgb(1.0, 0.72, 0.32),
                                 Color::rgb(0.55 * warm, 0.30 * warm, 0.06));
    let wood = Material::preset("leather", Color::rgb(0.30, 0.18, 0.10));
    bx(&mut w, "Pane", Vec3::new(0.92, 1.5, 0.08), pane, Vec3::ZERO);
    bx(&mut w, "MullionV", Vec3::new(0.07, 1.5, 0.10), wood, Vec3::new(0.0, 0.0, 0.02));
    bx(&mut w, "MullionH", Vec3::new(0.92, 0.07, 0.10), wood, Vec3::new(0.0, 0.0, 0.02));
    bx(&mut w, "Sill", Vec3::new(1.16, 0.12, 0.22),
       Material::preset("stone", Color::rgb(0.55, 0.53, 0.50)), Vec3::new(0.0, -0.82, 0.05));
    bx(&mut w, "Arch", Vec3::new(1.16, 0.16, 0.20),
       Material::preset("stone", Color::rgb(0.58, 0.56, 0.53)), Vec3::new(0.0, 0.84, 0.04));
    parent.children.push(w);
}

/// Pillar module: base + shaft + capital.
fn pillar_module(parent: &mut Node, name: &str, pos: Vec3, height: f32) {
    let stone = Material::preset("stone", Color::rgb(0.52, 0.50, 0.48));
    let mut p = Node::new(name).at(pos);
    bx(&mut p, "Base", Vec3::new(0.62, 0.30, 0.62), stone, Vec3::new(0.0, 0.15, 0.0));
    cyl(&mut p, "Shaft", 0.24, height - 0.6, stone, Vec3::new(0.0, height / 2.0, 0.0));
    bx(&mut p, "Capital", Vec3::new(0.66, 0.26, 0.66), stone,
       Vec3::new(0.0, height - 0.13, 0.0));
    parent.children.push(p);
}

fn build_mansion(pose: &MansionPose) -> Node {
    let mut m = Node::new("Mansion");
    let mut wall = Material::preset("stone", Color::rgb(0.50, 0.47, 0.45));
    wall.detail = 0.42; wall.variation = 0.16; wall.normal_strength = 0.45;
    let mut wall_dark = Material::preset("stone", Color::rgb(0.36, 0.34, 0.36));
    wall_dark.detail = 0.42; wall_dark.variation = 0.16;
    let mut roof = Material::preset("roof_tile", Color::rgb(0.17, 0.21, 0.34));
    roof.detail = 0.45; roof.variation = 0.14;
    let wood = Material::preset("leather", Color::rgb(0.34, 0.20, 0.11));
    let gold = Material::preset("gold_metal", Color::rgb(0.95, 0.72, 0.25));

    // Ground + path (stone slabs instanced along the walk line)
    let mut ground_mat = Material::preset("ground_rock", Color::rgb(0.16, 0.20, 0.18));
    ground_mat.normal_strength = 0.08; ground_mat.detail = 0.10;
    ground_mat.variation = 0.14; ground_mat.height = 0.08;
    m.children.push(Node::new("Ground")
        .with_mesh(Mesh::disc(26.0, 56), ground_mat));
    for i in 0..7 {
        let u = i as f32 / 6.0;
        bx(&mut m, &format!("Module_PathSlab{i}"), Vec3::new(1.15, 0.07, 0.85),
           Material::preset("stone", Color::rgb(0.44, 0.44, 0.46)),
           Vec3::new(lerp(-3.4, -0.2, u), 0.035, lerp(3.4, -1.9, u)));
    }
    // Steps module x3 up to the threshold (y 0.42)
    for i in 0..3 {
        bx(&mut m, &format!("Module_Step{i}"),
           Vec3::new(2.6 - i as f32 * 0.3, 0.14, 0.55),
           Material::preset("stone", Color::rgb(0.50, 0.49, 0.48)),
           Vec3::new(0.0, 0.07 + i as f32 * 0.14, -2.55 - i as f32 * 0.42));
    }

    // Facade wall panels (modular): left/right of door + upper band.
    // Front wall plane z=-4. Door opening x -0.85..0.85, h 3.1.
    bx(&mut m, "Module_WallL", Vec3::new(5.15, 5.6, 0.45), wall,
       Vec3::new(-3.42, 2.8 + 0.42, -4.0));
    bx(&mut m, "Module_WallR", Vec3::new(5.15, 5.6, 0.45), wall,
       Vec3::new(3.42, 2.8 + 0.42, -4.0));
    bx(&mut m, "Module_WallTop", Vec3::new(1.7, 2.5, 0.45), wall,
       Vec3::new(0.0, 0.42 + 3.1 + 1.25, -4.0));
    // Side + back walls (foyer shell)
    bx(&mut m, "Module_WallSideL", Vec3::new(0.45, 5.6, 5.4), wall_dark,
       Vec3::new(-6.0, 3.22, -6.7));
    bx(&mut m, "Module_WallSideR", Vec3::new(0.45, 5.6, 5.4), wall_dark,
       Vec3::new(6.0, 3.22, -6.7));
    bx(&mut m, "Module_WallBack", Vec3::new(12.4, 5.6, 0.45), wall_dark,
       Vec3::new(0.0, 3.22, -9.4));
    // Cornice + pyramid roof + finial
    bx(&mut m, "Cornice", Vec3::new(12.6, 0.32, 6.2), wall_dark,
       Vec3::new(0.0, 6.18, -6.7));
    for (i, sign) in [-1.0f32, 1.0].iter().enumerate() {
        m.children.push(Node::new(&format!("RoofSlab{i}"))
            .with_mesh(Mesh::box_mesh(Vec3::new(13.0, 0.22, 4.1)), roof)
            .at(Vec3::new(0.0, 7.25, -6.7 + sign * 1.62))
            .rotated(Quat::from_euler(sign * 0.62, 0.0, 0.0)));
    }
    bx(&mut m, "RoofRidge", Vec3::new(13.1, 0.30, 0.42), wall_dark,
       Vec3::new(0.0, 8.42, -6.7));
    m.children.push(Node::new("Finial")
        .with_mesh(Mesh::sphere(0.20, 16, 12), gold)
        .at(Vec3::new(0.0, 8.85, -6.7)));

    // Pillars + windows instanced across the facade
    for (i, x) in [-5.4, -2.3, 2.3, 5.4].iter().enumerate() {
        pillar_module(&mut m, &format!("Module_Pillar{i}"),
                      Vec3::new(*x, 0.42, -3.55), 5.6);
    }
    for (i, (x, y)) in [(-4.0, 2.4), (4.0, 2.4), (-4.0, 4.9), (4.0, 4.9),
                        (-1.9, 4.9), (1.9, 4.9)].iter().enumerate() {
        window_module(&mut m, &format!("Module_Window{i}"),
                      Vec3::new(*x, *y, -3.74), 1.0);
    }
    // Round attic window above the door
    m.children.push(Node::new("AtticWindow")
        .with_mesh(Mesh::sphere(0.52, 28, 18),
                   Material::glowing(Color::rgb(1.0, 0.75, 0.35),
                                     Color::rgb(0.55, 0.32, 0.06)))
        .at(Vec3::new(0.0, 5.15, -3.80))
        .scaled(Vec3::new(1.0, 1.0, 0.22)));

    // Door: hinge node at left jamb, panel + planks + handle.
    let mut hinge = Node::new("DoorHinge").at(Vec3::new(-0.85, 0.42, -4.0));
    hinge.transform.rotation = Quat::from_euler(0.0, pose.door_angle, 0.0);
    bx(&mut hinge, "DoorPanel", Vec3::new(1.7, 3.1, 0.14), wood,
       Vec3::new(0.85, 1.55, 0.0));
    for i in 0..4 {
        bx(&mut hinge, &format!("DoorPlank{i}"), Vec3::new(0.06, 2.9, 0.05),
           Material::preset("leather", Color::rgb(0.24, 0.14, 0.08)),
           Vec3::new(0.30 + i as f32 * 0.38, 1.55, 0.09));
    }
    bx(&mut hinge, "DoorBraceTop", Vec3::new(1.55, 0.18, 0.06), gold,
       Vec3::new(0.85, 2.75, 0.10));
    bx(&mut hinge, "DoorBraceBot", Vec3::new(1.55, 0.18, 0.06), gold,
       Vec3::new(0.85, 0.38, 0.10));
    hinge.children.push(Node::new("DoorHandle")
        .with_mesh(Mesh::torus(0.16, 0.035, 20, 10), gold)
        .at(Vec3::new(1.48, 1.45, 0.16)));
    m.children.push(hinge);
    // Door frame trim
    bx(&mut m, "DoorFrameL", Vec3::new(0.24, 3.3, 0.55), wall_dark,
       Vec3::new(-0.97, 0.42 + 1.65, -4.0));
    bx(&mut m, "DoorFrameR", Vec3::new(0.24, 3.3, 0.55), wall_dark,
       Vec3::new(0.97, 0.42 + 1.65, -4.0));
    bx(&mut m, "DoorFrameTop", Vec3::new(2.2, 0.26, 0.55), wall_dark,
       Vec3::new(0.0, 0.42 + 3.23, -4.0));

    // Lanterns flanking the door (warm practicals)
    for (i, x) in [-1.55, 1.55].iter().enumerate() {
        let mut l = Node::new(&format!("Lantern{i}")).at(Vec3::new(*x, 2.9, -3.6));
        bx(&mut l, "Cage", Vec3::new(0.30, 0.42, 0.30),
           Material::preset("metal", Color::rgb(0.16, 0.16, 0.20)), Vec3::ZERO);
        l.children.push(Node::new("Flame")
            .with_mesh(Mesh::sphere(0.11, 14, 10),
                       Material::glowing(Color::rgb(1.0, 0.72, 0.30),
                                         Color::rgb(0.85 * pose.candle_flicker,
                                                     0.45 * pose.candle_flicker, 0.10)))
            .at(Vec3::new(0.0, 0.0, 0.10)));
        m.children.push(l);
    }

    // Foyer: marble checker floor tiles (instanced module)
    for ix in 0..10 {
        for iz in 0..5 {
            let dark = (ix + iz) % 2 == 0;
            let c = if dark { Color::rgb(0.14, 0.14, 0.18) }
                    else { Color::rgb(0.82, 0.80, 0.76) };
            let mut mat = Material::pbr(c, 0.22, 0.0, 0.55, 0.0, 0.35);
            mat.variation = 0.10; mat.normal_strength = 0.12;
            bx(&mut m, &format!("Module_MarbleTile{ix}_{iz}"),
               Vec3::new(1.18, 0.08, 1.08), mat,
               Vec3::new(-5.4 + ix as f32 * 1.2, 0.40, -4.6 - iz as f32 * 1.1));
        }
    }
    // Red carpet runner from door into foyer
    bx(&mut m, "Carpet", Vec3::new(1.7, 0.05, 4.6),
       Material::preset("cloth", Color::rgb(0.55, 0.08, 0.14)),
       Vec3::new(0.15, 0.46, -6.4));
    // Staircase module: steps + banister posts instanced, right side
    for i in 0..8 {
        bx(&mut m, &format!("Module_Stair{i}"), Vec3::new(1.7, 0.16, 0.52),
           wood, Vec3::new(4.7, 0.55 + i as f32 * 0.34, -5.0 - i as f32 * 0.50));
        cyl(&mut m, &format!("Module_Banister{i}"), 0.045, 0.85, gold,
            Vec3::new(3.92, 1.05 + i as f32 * 0.34, -5.0 - i as f32 * 0.50));
    }
    // Fireplace on back wall (warm glow)
    bx(&mut m, "Fireplace", Vec3::new(2.0, 1.9, 0.5), wall_dark,
       Vec3::new(-3.4, 1.35, -9.05));
    m.children.push(Node::new("FireGlow")
        .with_mesh(Mesh::sphere(0.55, 18, 12),
                   Material::glowing(Color::rgb(1.0, 0.52, 0.16),
                                     Color::rgb(0.95 * pose.candle_flicker,
                                                 0.38 * pose.candle_flicker, 0.05)))
        .at(Vec3::new(-3.4, 1.0, -8.75))
        .scaled(Vec3::new(1.25, 0.85, 0.5)));
    // Chandelier: ring + candles, sways (secondary motion)
    let mut ch = Node::new("Chandelier").at(Vec3::new(0.2, 5.9, -6.6));
    ch.transform.rotation = Quat::from_euler(pose.chandelier_sway, 0.0,
                                             pose.chandelier_sway * 0.7);
    cyl(&mut ch, "Chain", 0.03, 1.1, gold, Vec3::new(0.0, -0.4, 0.0));
    ch.children.push(Node::new("Ring")
        .with_mesh(Mesh::torus(0.85, 0.06, 28, 10), gold)
        .at(Vec3::new(0.0, -1.0, 0.0))
        .rotated(Quat::from_euler(std::f32::consts::FRAC_PI_2, 0.0, 0.0)));
    for i in 0..8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU;
        let p = Vec3::new(a.cos() * 0.85, -0.82, a.sin() * 0.85);
        cyl(&mut ch, &format!("Candle{i}"), 0.045, 0.30,
            Material::matte(Color::rgb(0.95, 0.92, 0.85)), p);
        ch.children.push(Node::new(&format!("CandleFlame{i}"))
            .with_mesh(Mesh::sphere(0.055, 10, 8),
                       Material::glowing(Color::rgb(1.0, 0.75, 0.35),
                                         Color::rgb(0.9 * pose.candle_flicker,
                                                     0.5 * pose.candle_flicker, 0.12)))
            .at(p + Vec3::new(0.0, 0.22, 0.0)));
    }
    m.children.push(ch);
    // Moon + stars backdrop
    m.children.push(Node::new("Moon")
        .with_mesh(Mesh::sphere(1.15, 24, 16),
                   Material::glowing(Color::rgb(0.92, 0.95, 1.0),
                                     Color::rgb(0.55, 0.60, 0.75)))
        .at(Vec3::new(-11.0, 9.5, -20.0)));
    m
}

/// Build the full animated scene at time `t` (seconds, 0..4).
pub fn build_mansion_scene(t: f32) -> Result<Scene, String> {
    let pose = mansion_pose(t);
    let mut scene = Scene::new();
    scene.sky_top = Color::rgb(0.03, 0.05, 0.14);
    scene.sky_bottom = Color::rgb(0.16, 0.20, 0.34);
    scene.env_top = Color::rgb(0.16, 0.22, 0.42);
    scene.env_horizon = Color::rgb(0.30, 0.36, 0.52);
    scene.env_bottom = Color::rgb(0.06, 0.08, 0.12);
    scene.env_intensity = 0.55;
    scene.ambient = 0.30;
    scene.apply_profile(QualityProfile::Cinematic);
    scene.volumetric_color = Color::rgb(0.30, 0.36, 0.55);
    scene.volumetric_density = 0.34;
    // Cool moonlight key + warm interior/lantern points.
    scene.lights = vec![
        Light { direction: Vec3::new(0.55, -0.85, -0.35).normalize(),
                color: Color::rgb(0.62, 0.74, 1.0), intensity: 0.95,
                area_radius: 0.10, position: None },
        Light { direction: Vec3::new(0.0, -1.0, 0.0),
                color: Color::rgb(1.0, 0.72, 0.38),
                intensity: 1.35 * pose.candle_flicker,
                area_radius: 0.30, position: Some(Vec3::new(0.2, 4.7, -6.6)) },
        Light { direction: Vec3::new(0.0, -0.4, 1.0).normalize(),
                color: Color::rgb(1.0, 0.66, 0.30),
                intensity: 0.85 * pose.candle_flicker,
                area_radius: 0.18, position: Some(Vec3::new(-1.55, 2.9, -3.3)) },
        Light { direction: Vec3::new(0.0, -0.4, 1.0).normalize(),
                color: Color::rgb(1.0, 0.66, 0.30),
                intensity: 0.85 * pose.candle_flicker,
                area_radius: 0.18, position: Some(Vec3::new(1.55, 2.9, -3.3)) },
        // Warm spill through the opening door (grows with swing).
        Light { direction: Vec3::new(0.0, -0.25, 1.0).normalize(),
                color: Color::rgb(1.0, 0.70, 0.36),
                intensity: 1.15 * (pose.door_angle.abs() / 1.85)
                    * pose.candle_flicker,
                area_radius: 0.35, position: Some(Vec3::new(0.0, 2.0, -4.7)) },
        Light { direction: Vec3::new(0.3, -0.3, 1.0).normalize(),
                color: Color::rgb(1.0, 0.55, 0.22),
                intensity: 0.9 * pose.candle_flicker,
                area_radius: 0.25, position: Some(Vec3::new(-3.4, 1.2, -8.4)) },
    ];
    scene.root.children.push(build_mansion(&pose));

    // Rigged fruit hero (framework character, standard rig).
    let cfg = CharacterConfig {
        name: "MansionHero".into(), crown: "none".into(),
        weapon: "none".into(), cape: Color::rgb(0.08, 0.42, 0.55),
        ..Default::default()
    };
    let (mut hero, rig) = build_character(&cfg)?;
    debug_assert!(rig.is_humanoid());
    let rest = capture_rest(&hero);
    let clips = standard_clips();
    if pose.walking {
        if let Some(walk) = clips.get("walk") {
            walk.apply(&mut hero, &rest, t % walk.duration);
            // Root path owns travel; cancel clip pelvis z drift so
            // the loop never jumps backward.
            if let Some(pelvis) = hero.find_mut("Pelvis") {
                pelvis.transform.position.z = 0.0;
            }
        }
    } else if let Some(idle) = clips.get("idle") {
        idle.apply(&mut hero, &rest, (t - 3.55).max(0.0));
    }
    // Arm reach to the door handle (acting keyframe).
    if pose.arm_reach > 0.01 {
        if let Some(arm) = hero.find_mut("RightUpperArm") {
            let rest_rot = rest.iter().find(|(n, _, _, _)| n == "RightUpperArm")
                .map(|(_, _, r, _)| *r).unwrap_or(Quat::IDENTITY);
            let reach = Quat::from_euler(-1.25, 0.0, -0.25);
            arm.transform.rotation = rest_rot.slerp(reach, pose.arm_reach);
        }
    }
    // Secondary motion: cape lag swing.
    if let Some(cape) = hero.find_mut("Cape") {
        cape.transform.rotation =
            Quat::from_euler(0.18 + pose.cape_lag, 0.0, pose.cape_lag * 0.35);
    }
    for aura in ["Aura", "AuraInner"] {
        if let Some(n) = hero.find_mut(aura) { n.visible = false; }
    }
    hero.transform.position = pose.char_pos;
    hero.transform.rotation = Quat::from_euler(0.0, pose.char_yaw, 0.0);
    hero.transform.scale = Vec3::new(0.85, 0.85, 0.85);
    scene.root.children.push(hero);

    // Camera: slow dolly-in, three-quarter on facade + path.
    let u = seg(t, 0.0, MANSION_DURATION);
    scene.camera.position = Vec3::new(lerp(7.0, 5.0, u), lerp(4.3, 3.3, u),
                                      lerp(11.2, 8.8, u));
    scene.camera.target = Vec3::new(lerp(-0.8, 0.1, u), 2.5, -3.4);
    scene.camera.set_lens(32.0);
    scene.camera.aperture = 0.35;
    Ok(scene)
}

#[derive(Clone, Debug)]
pub struct MansionReport {
    pub module_instances: usize,
    pub scene_nodes: usize,
    pub total_faces: usize,
    pub degenerate: usize,
    pub uv_errors: usize,
    pub door_open_deg: f32,
    pub path_length: f32,
}
impl MansionReport {
    pub fn passed(&self) -> bool {
        self.module_instances >= 80 && self.degenerate == 0
            && self.uv_errors == 0 && self.door_open_deg > 90.0
            && self.path_length > 6.0
    }
    pub fn to_markdown(&self, frames: usize, render_ms: f32) -> String {
        format!(
            "# K Studios — Mansion + Character Animation Validation\n\n\
             Pipeline: storyboard keys -> modular mansion (instanced \
             wall/pillar/step/window/banister/marble modules) -> \
             rigged fruit hero (standard 18-bone rig, IK walk) -> \
             PBR stone/marble/wood -> keyframe ease + secondary \
             motion (cape lag, chandelier sway, candle flicker) -> \
             cool moonlight vs warm interior.\n\n\
             | Check | Result |\n|---|---|\n\
             | Module instances | {} |\n| Scene nodes | {} |\n\
             | Total faces | {} |\n\
             | Degenerate / UV errors | {} / {} |\n\
             | Door swing | {:.0} deg |\n| Hero path | {:.1} units |\n\
             | Motion frames rendered | {} |\n\
             | Render time | {:.0} ms CPU |\n\
             | **Gate** | **{}** |\n\n\
             Honest limits: CPU renderer (no GPU in VM), procedural \
             character (not sculpted), module instancing is repeated \
             scene nodes (no GPU instanced draw yet), no sound.\n",
            self.module_instances, self.scene_nodes, self.total_faces,
            self.degenerate, self.uv_errors, self.door_open_deg,
            self.path_length, frames, render_ms,
            if self.passed() { "PASS" } else { "FAIL" })
    }
}

pub fn mansion_report() -> Result<MansionReport, String> {
    let scene = build_mansion_scene(3.9)?;
    fn count_modules(n: &Node) -> usize {
        (n.name.starts_with("Module_") as usize)
            + n.children.iter().map(count_modules).sum::<usize>()
    }
    let quality = validate_scene(&scene.root);
    let mut path = 0.0;
    let mut prev = mansion_pose(0.0).char_pos;
    for i in 1..=40 {
        let p = mansion_pose(MANSION_DURATION * i as f32 / 40.0).char_pos;
        path += (p - prev).length();
        prev = p;
    }
    Ok(MansionReport {
        module_instances: count_modules(&scene.root),
        scene_nodes: scene.root.count_nodes(),
        total_faces: crate::editor::count_faces(&scene.root),
        degenerate: quality.degenerate_faces,
        uv_errors: quality.uv_errors,
        door_open_deg: mansion_pose(3.9).door_angle.abs().to_degrees(),
        path_length: path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mansion_ease_and_keyframes() {
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-6);
        let mut prev = -1.0;
        for i in 0..=20 {
            let v = ease_in_out(i as f32 / 20.0);
            assert!(v >= prev, "ease not monotonic");
            prev = v;
        }
        // Door closed -> open, hero outside -> inside foyer.
        assert_eq!(mansion_pose(0.0).door_angle, 0.0);
        assert!(mansion_pose(3.9).door_angle.abs() > 1.7);
        assert!(mansion_pose(0.0).char_pos.z > 0.0);
        assert!(mansion_pose(3.9).char_pos.z < -4.5);
        assert!(mansion_pose(1.9).arm_reach > 0.5);
        assert_eq!(mansion_pose(0.5).arm_reach, 0.0);
        // Secondary motion is alive but bounded.
        for i in 0..=40 {
            let p = mansion_pose(MANSION_DURATION * i as f32 / 40.0);
            assert!(p.cape_lag.abs() < 0.6 && p.chandelier_sway.abs() < 0.15);
            assert!((0.85..=1.15).contains(&p.candle_flicker));
        }
    }

    #[test]
    fn mansion_scene_builds_modular_and_clean() {
        let report = mansion_report().unwrap();
        assert!(report.module_instances >= 80, "modules {}", report.module_instances);
        assert_eq!(report.degenerate, 0);
        assert_eq!(report.uv_errors, 0);
        assert!(report.passed(), "{}", report.to_markdown(12, 0.0));
        for t in [0.0, 1.2, 2.4, 3.9] {
            let scene = build_mansion_scene(t).unwrap();
            for part in ["Mansion", "MansionHero", "DoorHinge", "Chandelier",
                         "Module_Pillar0", "Module_Window0", "Module_Stair7",
                         "Module_MarbleTile9_4", "Cape", "RightUpperArm"] {
                assert!(scene.root.find(part).is_some(), "t={t} missing {part}");
            }
            // Moonlight cool + warm interior both present.
            assert!(scene.lights.len() >= 5);
            assert!(scene.lights[0].color.b > scene.lights[0].color.r);
            assert!(scene.lights[1].color.r > scene.lights[1].color.b);
        }
    }
}
