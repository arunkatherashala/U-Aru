//! Shared character framework (Killer 3.0): one config-driven builder
//! for every fruit character. Geometry/materials/face/rig/animation
//! are shared engines; a character is only its configuration
//! (written in Killer via hero.config(...) + hero.build()).
//! Grape 2.0 keeps its hand-authored cluster geometry as a config
//! "geometry override" so its accepted baseline never regresses;
//! Apple King 2.0 / Dark King 2.0 are fully framework-built.

use std::collections::HashMap;
use crate::animation::{Clip, Key, Track};
use crate::math::{Quat, Vec3};
use crate::rig::{ik_pose, Rig};
use crate::scene::{Color, Material, Mesh, Node};

#[derive(Clone, Debug)]
pub struct CharacterConfig {
    pub name: String,
    pub body: String,          // "apple" | "dragon" | "cluster" (override)
    pub skin: Color,
    pub skin_dark: Color,
    pub skin_light: Color,
    pub skin_preset: String,
    pub armor: Color,
    pub armor_preset: String,
    pub trim: Color,
    pub cape: Color,
    pub iris: Color,
    pub energy: Color,
    pub energy_core: Color,
    pub crown: String,         // "gold" | "horned" | "none"
    pub weapon: String,        // "solar_blade" | "void_staff" | "none"
    pub scale_color: Color,    // dragon scales / apple leaf
    pub brow_tilt: f32,
    pub body_width: f32,
}

impl Default for CharacterConfig {
    fn default() -> Self {
        Self { name: "Hero".into(), body: "apple".into(),
            skin: Color::rgb(0.92,0.10,0.16), skin_dark: Color::rgb(0.68,0.05,0.12),
            skin_light: Color::rgb(1.0,0.32,0.30), skin_preset: "apple_skin".into(),
            armor: Color::rgb(0.78,0.08,0.14), armor_preset: "metal".into(),
            trim: Color::rgb(1.0,0.72,0.18), cape: Color::rgb(0.72,0.05,0.16),
            iris: Color::rgb(0.95,0.55,0.08), energy: Color::rgb(1.0,0.82,0.25),
            energy_core: Color::rgb(1.0,0.96,0.72), crown: "gold".into(),
            weapon: "solar_blade".into(), scale_color: Color::rgb(0.35,0.85,0.20),
            brow_tilt: 0.34, body_width: 1.04 }
    }
}

impl CharacterConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !["apple","dragon","cluster"].contains(&self.body.as_str()) {
            return Err(format!("unknown body '{}' (apple|dragon|cluster)", self.body));
        }
        if !["gold","horned","none"].contains(&self.crown.as_str()) {
            return Err(format!("unknown crown '{}'", self.crown));
        }
        if !["solar_blade","void_staff","none"].contains(&self.weapon.as_str()) {
            return Err(format!("unknown weapon '{}'", self.weapon));
        }
        self.validate_sizes()
    }
    /// Only the sizes: a body, crown or weapon may be a `.killer` file this
    /// crate does not know.
    pub fn validate_sizes(&self) -> Result<(), String> {
        if !(0.6..=1.6).contains(&self.body_width) {
            return Err("body_width out of range 0.6..1.6".into());
        }
        Ok(())
    }
}

/// Segments for a round part of this size.
pub fn seg(size: f32) -> u32 {
    if size >= 1.0 { 48 } else if size >= 0.65 { 40 } else if size >= 0.42 { 34 }
    else if size >= 0.28 { 28 } else if size >= 0.18 { 22 } else if size >= 0.10 { 16 } else { 12 }
}
fn part(parent: &mut Node, name: &str, mesh: Mesh, mat: Material, pos: Vec3) {
    parent.children.push(Node::new(name).with_mesh(mesh, mat).at(pos));
}
fn sphere(parent: &mut Node, name: &str, r: f32, mat: Material, pos: Vec3, scale: Vec3) {
    let s = seg(r * 2.0);
    parent.children.push(Node::new(name)
        .with_mesh(Mesh::sphere(r, s, (s * 3 / 4).max(6)), mat).at(pos).scaled(scale));
}
fn energy_mat(c: Color) -> Material {
    let mut m = Material::preset("metal", c);
    m.emissive = c.scaled(0.55); m.metallic = 0.0; m
}

/// Standard humanoid rig shared by all framework characters
/// (same bone names/offsets as Grape 2.0, so clips retarget).
pub fn standard_rig() -> Rig {
    let mut rig = Rig::default();
    let bones: [(&str, Option<&str>, Vec3); 18] = [
        ("Root", None, Vec3::ZERO),
        ("Pelvis", Some("Root"), Vec3::new(0.0, 1.30, 0.0)),
        ("Spine", Some("Pelvis"), Vec3::new(0.0, 0.34, 0.0)),
        ("Chest", Some("Spine"), Vec3::new(0.0, 0.36, 0.0)),
        ("Neck", Some("Chest"), Vec3::new(0.0, 0.42, 0.0)),
        ("Head", Some("Neck"), Vec3::new(0.0, 0.30, 0.0)),
        ("LeftUpperArm", Some("Chest"), Vec3::new(-1.18, 0.22, 0.0)),
        ("LeftForearm", Some("LeftUpperArm"), Vec3::new(-0.42, -0.38, 0.0)),
        ("LeftHand", Some("LeftForearm"), Vec3::new(-0.16, -0.42, 0.04)),
        ("RightUpperArm", Some("Chest"), Vec3::new(1.18, 0.22, 0.0)),
        ("RightForearm", Some("RightUpperArm"), Vec3::new(0.42, -0.38, 0.0)),
        ("RightHand", Some("RightForearm"), Vec3::new(0.16, -0.42, 0.04)),
        ("LeftThigh", Some("Pelvis"), Vec3::new(-0.44, -0.18, 0.0)),
        ("LeftShin", Some("LeftThigh"), Vec3::new(0.0, -0.46, 0.0)),
        ("LeftFoot", Some("LeftShin"), Vec3::new(0.0, -0.38, 0.10)),
        ("RightThigh", Some("Pelvis"), Vec3::new(0.44, -0.18, 0.0)),
        ("RightShin", Some("RightThigh"), Vec3::new(0.0, -0.46, 0.0)),
        ("RightFoot", Some("RightShin"), Vec3::new(0.0, -0.38, 0.10)),
    ];
    for (n, p, o) in bones { rig.add_bone(n, p, o).expect("standard rig"); }
    rig
}

fn bone_nodes(rig: &Rig, root_name: &str) -> Node {
    let mut root = Node::new(root_name);
    fn attach(parent: &mut Node, rig: &Rig, parent_name: Option<&str>) {
        for b in &rig.bones {
            if b.parent.as_deref() == parent_name {
                let mut node = Node::new(&b.name).at(b.offset);
                attach(&mut node, rig, Some(&b.name));
                parent.children.push(node);
            }
        }
    }
    attach(&mut root, rig, None);
    root
}

/// Build a complete character from config: body, face, crown, armor,
/// cape, limbs, weapon, aura. Returns (node, rig).
pub fn build_character(cfg: &CharacterConfig) -> Result<(Node, Rig), String> {
    cfg.validate()?;
    if cfg.body == "cluster" {
        return Err("cluster body is a geometry override (authored in Killer)".into());
    }
    let rig = standard_rig();
    let mut root = bone_nodes(&rig, &cfg.name);
    let skin = Material::preset(&cfg.skin_preset, cfg.skin);
    let skin_dark = Material::preset(&cfg.skin_preset, cfg.skin_dark);
    // Metallic=1 with no env map renders grey/black on CPU renderer;
    // keep partial metallic so armor/trim keep their authored color.
    let mut armor = Material::preset(&cfg.armor_preset, cfg.armor);
    armor.metallic = 0.22; armor.roughness = 0.36;
    let mut trim = Material::preset("gold_metal", cfg.trim);
    trim.metallic = 0.18; trim.roughness = 0.34; trim.emissive = cfg.trim.scaled(0.16);
    let cape_m = Material::preset("cloth", cfg.cape);
    let energy = energy_mat(cfg.energy);
    let core = energy_mat(cfg.energy_core);
    let white = Material::preset("eye_white", Color::rgb(1.0,1.0,1.0));
    let black = Material::matte(Color::rgb(0.05,0.05,0.08));

    // Cape + aura behind body (root-level, clip-animated).
    {
        let mut cape = Node::new("Cape")
            .with_mesh(Mesh::box_mesh(Vec3::new(1.85, 2.5, 0.08)), cape_m)
            .at(Vec3::new(0.0, 1.62, -0.82))
            .rotated(Quat::from_euler(0.16, 0.0, 0.0));
        part(&mut cape, "CapeTrim", Mesh::box_mesh(Vec3::new(1.85, 0.16, 0.09)), trim,
             Vec3::new(0.0, -1.18, 0.01));
        root.children.push(cape);
        let aura = Node::new("Aura")
            .with_mesh(Mesh::torus(1.78, 0.030, 64, 8), energy)
            .at(Vec3::new(0.0, 2.0, -0.62))
            .rotated(Quat::from_euler(1.42, 0.0, 0.0));
        root.children.push(aura);
        let aura2 = Node::new("AuraInner")
            .with_mesh(Mesh::torus(1.46, 0.024, 56, 8), core)
            .at(Vec3::new(0.0, 2.0, -0.60))
            .rotated(Quat::from_euler(1.42, 0.0, 0.4));
        root.children.push(aura2);
    }

    // Body on Chest (world y ~2.0), organic silhouette.
    {
        let chest = root.find_mut("Chest").unwrap();
        sphere(chest, "Body", 1.02, skin, Vec3::new(0.0, 0.0, 0.0),
               Vec3::new(cfg.body_width, 1.0, 0.94));
        // Belly/chest armor plate + energy gem.
        sphere(chest, "ChestArmor", 0.78, armor, Vec3::new(0.0, -0.80, 0.52),
               Vec3::new(1.08, 0.68, 0.52));
        sphere(chest, "ChestGem", 0.20, energy, Vec3::new(0.0, -0.78, 0.94),
               Vec3::new(1.0, 1.25, 0.55));
        sphere(chest, "ChestGemCore", 0.10, core, Vec3::new(0.0, -0.78, 1.04), Vec3::ONE);
        // Armor trim arcs.
        for i in -2..=2 {
            let x = i as f32 * 0.34;
            sphere(chest, &format!("ArmorTrim{}", i + 2), 0.07, trim,
                   Vec3::new(x, -0.42 - (i as f32).abs() * 0.05, 0.96), Vec3::ONE);
        }
        if cfg.body == "apple" {
            // Stem + leaf, skin highlight, speckles via preset variation.
            let mut stem = Node::new("Stem")
                .with_mesh(Mesh::capsule(0.07, 0.40, 14), Material::preset("leather", Color::rgb(0.45,0.28,0.15)))
                .at(Vec3::new(0.10, 1.14, 0.0)).rotated(Quat::from_euler(0.0, 0.0, -0.28));
            stem.children.push(Node::new("Leaf")
                .with_mesh(Mesh::sphere(0.44, 34, 24), Material::preset("leaf", cfg.scale_color))
                .at(Vec3::new(0.42, 0.08, 0.0)).scaled(Vec3::new(1.15, 0.32, 0.62))
                .rotated(Quat::from_euler(0.0, 0.0, -0.42)));
            chest.children.push(stem);
            sphere(chest, "BodyShine", 0.18, Material::preset("apple_skin", cfg.skin_light),
                   Vec3::new(-0.66, 0.54, 0.76), Vec3::new(0.42, 0.80, 0.22));
        } else {
            // Dragon fruit: green scale fins around the body + top spikes.
            let scale_m = Material::preset("dragon_skin", cfg.scale_color);
            let scale_d = Material::preset("dragon_skin", cfg.scale_color.scaled(0.62));
            for i in 0..14 {
                let a = i as f32 / 14.0 * std::f32::consts::TAU;
                let y = -0.55 + (i % 3) as f32 * 0.55;
                if a.sin() > 0.55 && y > -0.1 { continue; } // keep face clear
                let r = 0.98 * cfg.body_width;
                let mut fin = Node::new(&format!("Scale{i}"))
                    .with_mesh(Mesh::cone(0.20, 0.62, 16), if i % 2 == 0 { scale_m } else { scale_d })
                    .at(Vec3::new(a.cos() * r, y, a.sin() * r * 0.9));
                fin.transform.rotation = Quat::from_euler(a.sin() * 0.9, 0.0, -a.cos() * 0.9);
                fin.transform.scale = Vec3::new(1.0, 1.0, 0.45);
                chest.children.push(fin);
            }
            for i in 0..7 {
                let a = (i as f32 - 3.0) * 0.38;
                let mut spike = Node::new(&format!("TopScale{i}"))
                    .with_mesh(Mesh::cone(0.16, 0.55, 14), scale_m)
                    .at(Vec3::new(a.sin() * 0.62, 1.02, a.cos() * 0.30 - 0.18));
                spike.transform.rotation = Quat::from_euler(0.35, 0.0, -a * 0.55);
                spike.transform.scale = Vec3::new(1.0, 1.0, 0.5);
                chest.children.push(spike);
            }
            sphere(chest, "BodyShine", 0.17, Material::preset("dragon_skin", cfg.skin_light),
                   Vec3::new(-0.62, 0.52, 0.74), Vec3::new(0.42, 0.78, 0.22));
        }
    }

    // Face + crown on Head (world y 2.72; face center ~2.30).
    {
        let head = root.find_mut("Head").unwrap();
        for (side, x) in [("Left", -0.37f32), ("Right", 0.37f32)] {
            sphere(head, &format!("{side}Eye"), 0.22, white, Vec3::new(x, -0.40, 0.88),
                   Vec3::new(1.0, 1.28, 0.58));
            sphere(head, &format!("{side}Iris"), 0.15, Material::preset("iris", cfg.iris),
                   Vec3::new(x, -0.38, 1.02), Vec3::new(1.0, 1.15, 0.42));
            // VQ3.7: iris rays are thin dark radial fibres (were
            // emissive dots reading as confetti on the eye), pupil
            // smaller/deeper with a rim, cornea + catchlights small
            // reflection patches instead of white balls.
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                let mut ray = Node::new(&format!("{side}IrisRay{i}"))
                    .with_mesh(Mesh::box_mesh(Vec3::new(0.014, 0.075, 0.012)),
                        Material::matte(cfg.iris.scaled(0.45)))
                    .at(Vec3::new(x + a.cos() * 0.098, -0.38 + a.sin() * 0.112, 1.055));
                ray.transform.rotation = Quat::from_euler(0.0, 0.0, a + 1.5708);
                head.children.push(ray);
            }
            sphere(head, &format!("{side}Pupil"), 0.064, black, Vec3::new(x, -0.38, 1.10),
                   Vec3::new(1.0, 1.15, 0.40));
            {
                let prim = Node::new(&format!("{side}PupilRim"))
                    .with_mesh(Mesh::torus(0.066, 0.010, 28, 8),
                        Material::matte(cfg.iris.scaled(0.65)))
                    .at(Vec3::new(x, -0.38, 1.115))
                    .rotated(Quat::from_euler(1.57, 0.0, 0.0));
                head.children.push(prim);
                let collarette = Node::new(&format!("{side}Collarette"))
                    .with_mesh(Mesh::torus(0.105, 0.008, 32, 8),
                        Material::matte(cfg.iris.scaled(0.85)))
                    .at(Vec3::new(x, -0.38, 1.075))
                    .rotated(Quat::from_euler(1.57, 0.0, 0.0));
                head.children.push(collarette);
            }
            sphere(head, &format!("{side}Cornea"), 0.16, Material::preset("cornea", Color::rgb(1.0,1.0,1.0)),
                   Vec3::new(x - 0.055, -0.28, 1.12), Vec3::new(0.13, 0.18, 0.05));
            sphere(head, &format!("{side}EyeShine"), 0.017, energy_mat(Color::rgb(1.0,1.0,1.0)),
                   Vec3::new(x - 0.05, -0.30, 1.14), Vec3::ONE);
            sphere(head, &format!("{side}Lid"), 0.23, skin_dark, Vec3::new(x, -0.16, 0.84),
                   Vec3::new(1.02, 0.30, 0.48));
            // Visual Quality 3.0 character detail: eye socket rim,
            // limbal ring, lower lid, second catchlight — identity
            // (proportions/face) unchanged, surface detail up.
            {
                let socket = Node::new(&format!("{side}EyeSocket"))
                    .with_mesh(Mesh::torus(0.232, 0.026, 36, 10), skin_dark)
                    .at(Vec3::new(x, -0.40, 0.94))
                    .rotated(Quat::from_euler(1.57, 0.0, 0.0));
                head.children.push(socket);
                let limbal = Node::new(&format!("{side}LimbalRing"))
                    .with_mesh(Mesh::torus(0.143, 0.013, 36, 8),
                        Material::matte(Color::rgb(0.10, 0.06, 0.16)))
                    .at(Vec3::new(x, -0.38, 1.07))
                    .rotated(Quat::from_euler(1.57, 0.0, 0.0));
                head.children.push(limbal);
            }
            sphere(head, &format!("{side}LowerLid"), 0.20, skin_dark,
                   Vec3::new(x, -0.65, 0.86), Vec3::new(0.98, 0.20, 0.42));
            // Lower waterline: thin pale line where lid meets eye.
            sphere(head, &format!("{side}Waterline"), 0.17,
                   Material::matte(Color::rgb(0.96, 0.72, 0.72)),
                   Vec3::new(x, -0.605, 0.93), Vec3::new(0.90, 0.045, 0.24));
            sphere(head, &format!("{side}EyeShine2"), 0.009,
                   energy_mat(Color::rgb(1.0,1.0,1.0)),
                   Vec3::new(x + 0.055, -0.47, 1.13), Vec3::ONE);
            // VQ3.7 brows: thinner warm-dark brow + tapered tail,
            // sitting closer to the lid (was a floating black bar).
            let brow_m = Material::matte(Color::rgb(0.30, 0.19, 0.15));
            let mut brow = Node::new(&format!("{side}Brow"))
                .with_mesh(Mesh::capsule(0.030, 0.24, 12), brow_m)
                .at(Vec3::new(x, -0.02, 0.95));
            brow.transform.rotation = Quat::from_euler(0.0, 0.0,
                if x < 0.0 { 1.42 - cfg.brow_tilt * 0.8 } else { -1.42 + cfg.brow_tilt * 0.8 });
            brow.transform.scale = Vec3::new(1.0, 1.0, 0.55);
            head.children.push(brow);
            let mut brow_tail = Node::new(&format!("{side}BrowTail"))
                .with_mesh(Mesh::capsule(0.022, 0.14, 10), brow_m)
                .at(Vec3::new(x * 1.52, 0.02, 0.90));
            brow_tail.transform.rotation = Quat::from_euler(0.0, 0.0,
                if x < 0.0 { 1.85 - cfg.brow_tilt * 0.8 } else { -1.85 + cfg.brow_tilt * 0.8 });
            brow_tail.transform.scale = Vec3::new(1.0, 1.0, 0.5);
            head.children.push(brow_tail);
            // VQ3.5 facial: upper eyelid crease + tear duct +
            // nostril hint — identity unchanged, close-up detail up.
            sphere(head, &format!("{side}LidCrease"), 0.20, skin_dark,
                   Vec3::new(x, -0.06, 0.84), Vec3::new(1.0, 0.07, 0.32));
            sphere(head, &format!("{side}TearDuct"), 0.020,
                   Material::matte(Color::rgb(1.0, 0.72, 0.72)),
                   Vec3::new(x * 0.62, -0.52, 1.02), Vec3::ONE);
            // Cheek blush embedded flatter (was a floating disc).
            sphere(head, &format!("{side}Cheek"), 0.12,
                   Material::matte(Color::rgb(1.0, 0.66, 0.66)),
                   Vec3::new(x * 1.70, -0.82, 0.70), Vec3::new(1.0, 0.55, 0.20));
        }
        // VQ3.7 mouth: segmented teeth with gaps, smaller tongue
        // set deeper, thinner lips, mouth-corner dimples, subtle
        // nose bridge + nostrils. Identity/expression preserved.
        sphere(head, "NoseBridge", 0.075, skin,
               Vec3::new(0.0, -0.64, 0.94), Vec3::new(0.50, 1.05, 0.38));
        for (side, x) in [("Left", -0.055f32), ("Right", 0.055f32)] {
            sphere(head, &format!("{side}Nostril"), 0.018, skin_dark,
                   Vec3::new(x, -0.76, 1.00), Vec3::ONE);
        }
        sphere(head, "Mouth", 0.30, Material::matte(Color::rgb(0.16, 0.05, 0.08)),
               Vec3::new(0.0, -0.96, 0.88), Vec3::new(0.88, 0.66, 0.28));
        sphere(head, "UpperLip", 0.24, Material::preset(&cfg.skin_preset, cfg.skin_light),
               Vec3::new(0.0, -0.83, 0.95), Vec3::new(0.68, 0.20, 0.26));
        let tooth_m = Material::matte(Color::rgb(0.93, 0.90, 0.84));
        for i in 0..4 {
            part(head, &format!("Tooth{i}"),
                 Mesh::box_mesh(Vec3::new(0.068, 0.062, 0.030)), tooth_m,
                 Vec3::new(-0.128 + i as f32 * 0.085, -0.895, 0.97));
        }
        part(head, "Teeth", Mesh::box_mesh(Vec3::new(0.28, 0.018, 0.025)), tooth_m,
             Vec3::new(0.0, -0.862, 0.965));
        sphere(head, "Tongue", 0.15, Material::matte(Color::rgb(0.92,0.42,0.46)),
               Vec3::new(0.0, -1.09, 0.94), Vec3::new(0.78, 0.36, 0.24));
        sphere(head, "TongueGroove", 0.10, Material::matte(Color::rgb(0.78,0.32,0.38)),
               Vec3::new(0.0, -1.06, 0.97), Vec3::new(0.16, 0.30, 0.18));
        sphere(head, "LowerLip", 0.22, Material::preset(&cfg.skin_preset, cfg.skin_light),
               Vec3::new(0.0, -1.17, 0.92), Vec3::new(0.62, 0.18, 0.25));
        for (side, x) in [("Left", -0.30f32), ("Right", 0.30f32)] {
            sphere(head, &format!("{side}MouthCorner"), 0.035, skin_dark,
                   Vec3::new(x, -0.92, 0.90), Vec3::new(1.0, 0.7, 0.5));
        }
        sphere(head, "ChinCrease", 0.16, skin_dark,
               Vec3::new(0.0, -1.31, 0.86), Vec3::new(0.72, 0.12, 0.26));

        // Crown: band + spikes/horns + gems.
        if cfg.crown != "none" {
            let crown_mat = if cfg.crown == "horned" { armor } else { trim };
            let mut crown = Node::new("Crown")
                .with_mesh(Mesh::torus(0.62, 0.09, 48, 12), crown_mat)
                .at(Vec3::new(0.0, 0.30, 0.05))
                .rotated(Quat::from_euler(1.35, 0.0, 0.0));
            crown.transform.scale = Vec3::new(1.0, 1.0, 1.15);
            head.children.push(crown);
            let n = if cfg.crown == "horned" { 5 } else { 7 };
            for i in 0..n {
                let a = (i as f32 - (n - 1) as f32 / 2.0) * 0.42;
                let h = if cfg.crown == "horned" { 0.85 } else { 0.52 };
                let mut spike = Node::new(&format!("CrownSpike{i}"))
                    .with_mesh(Mesh::cone(0.13, h, 16), crown_mat)
                    .at(Vec3::new(a.sin() * 0.58, 0.30 + h * 0.42, a.cos() * 0.42));
                spike.transform.rotation = Quat::from_euler(a.cos() * 0.28, 0.0, -a * 0.72);
                head.children.push(spike);
                sphere(head, &format!("CrownGem{i}"), 0.075, energy,
                       Vec3::new(a.sin() * 0.62, 0.32, a.cos() * 0.55 + 0.06), Vec3::ONE);
            }
            if cfg.crown == "horned" {
                for (side, x) in [("Left", -0.72f32), ("Right", 0.72f32)] {
                    let mut horn = Node::new(&format!("{side}Horn"))
                        .with_mesh(Mesh::cone(0.20, 1.05, 18), armor)
                        .at(Vec3::new(x, 0.42, -0.05));
                    horn.transform.rotation = Quat::from_euler(0.15, 0.0, -x.signum() * 0.55);
                    head.children.push(horn);
                }
            }
        }
    }

    // Belt on Pelvis.
    {
        let pelvis = root.find_mut("Pelvis").unwrap();
        let belt = Node::new("Belt")
            .with_mesh(Mesh::torus(0.82, 0.11, 48, 12), trim)
            .at(Vec3::new(0.0, -0.28, 0.0)).rotated(Quat::from_euler(1.57, 0.0, 0.0));
        pelvis.children.push(belt);
        sphere(pelvis, "BeltBuckle", 0.16, energy, Vec3::new(0.0, -0.28, 0.84), Vec3::ONE);
    }

    // Arms: pauldron, bicep, forearm, gauntlet fist (+ weapon right).
    for side in ["Left", "Right"] {
        let sign = if side == "Left" { -1.0 } else { 1.0 };
        {
            let upper = root.find_mut(&format!("{side}UpperArm")).unwrap();
            sphere(upper, &format!("{side}Pauldron"), 0.44, armor,
                   Vec3::new(sign * 0.10, 0.08, 0.0), Vec3::new(1.05, 0.85, 1.05));
            sphere(upper, &format!("{side}Bicep"), 0.37, skin,
                   Vec3::new(sign * 0.16, -0.28, 0.0), Vec3::new(1.0, 1.3, 1.0));
            sphere(upper, &format!("{side}PauldronGem"), 0.09, energy,
                   Vec3::new(sign * 0.42, 0.18, 0.30), Vec3::ONE);
            let rim = Node::new(&format!("{side}PauldronRim"))
                .with_mesh(Mesh::torus(0.40, 0.045, 36, 8), trim)
                .at(Vec3::new(sign * 0.10, -0.10, 0.0))
                .rotated(Quat::from_euler(1.57, 0.0, 0.0));
            upper.children.push(rim);
        }
        {
            let fore = root.find_mut(&format!("{side}Forearm")).unwrap();
            // VQ3.7 elbow joint sphere so the arm bends without a gap.
            sphere(fore, &format!("{side}Elbow"), 0.20, skin,
                   Vec3::new(0.0, 0.02, 0.0), Vec3::ONE);
            let mut mesh = Node::new(&format!("{side}ArmMesh"))
                .with_mesh(Mesh::capsule(0.16, 0.52, 22), skin_dark)
                .at(Vec3::new(sign * 0.04, -0.20, 0.0));
            mesh.transform.rotation = Quat::from_euler(0.0, 0.0, sign * 0.18);
            fore.children.push(mesh);
            let guard = Node::new(&format!("{side}ArmGuard"))
                .with_mesh(Mesh::torus(0.21, 0.055, 32, 10), trim)
                .at(Vec3::new(sign * 0.10, -0.38, 0.02))
                .rotated(Quat::from_euler(1.35, 0.0, sign * 0.18));
            fore.children.push(guard);
        }
        {
            let hand = root.find_mut(&format!("{side}Hand")).unwrap();
            sphere(hand, &format!("{side}Gauntlet"), 0.30, armor,
                   Vec3::new(0.0, -0.12, 0.02), Vec3::ONE);
            // VQ3.7 hand: wrist cuff, knuckle row, 4 fingers + thumb.
            let cuff = Node::new(&format!("{side}WristCuff"))
                .with_mesh(Mesh::torus(0.20, 0.05, 28, 10), trim)
                .at(Vec3::new(0.0, 0.10, 0.02))
                .rotated(Quat::from_euler(1.57, 0.0, 0.0));
            hand.children.push(cuff);
            for f in 0..4 {
                let fx = (f as f32 - 1.5) * 0.13;
                sphere(hand, &format!("{side}Knuckle{f}"), 0.075, armor,
                       Vec3::new(fx, -0.34, 0.14), Vec3::ONE);
                let mut finger = Node::new(&format!("{side}Finger{f}"))
                    .with_mesh(Mesh::capsule(0.048, 0.18, 10), armor)
                    .at(Vec3::new(fx, -0.47, 0.16));
                finger.transform.rotation = Quat::from_euler(0.35, 0.0, (f as f32 - 1.5) * 0.06);
                hand.children.push(finger);
            }
            let mut thumb = Node::new(&format!("{side}Thumb"))
                .with_mesh(Mesh::capsule(0.055, 0.16, 10), armor)
                .at(Vec3::new(-sign * 0.28, -0.26, 0.14));
            thumb.transform.rotation = Quat::from_euler(0.2, 0.0, sign * 0.7);
            hand.children.push(thumb);
        }
    }

    // Weapon in right hand (stays attached through FK).
    if cfg.weapon != "none" {
        let hand = root.find_mut("RightHand").unwrap();
        let mut weapon = Node::new("Weapon").at(Vec3::new(0.0, -0.12, 0.10));
        weapon.transform.rotation = Quat::from_euler(0.0, 0.0, -0.35);
        if cfg.weapon == "solar_blade" {
            part(&mut weapon, "BladeGrip", Mesh::cylinder(0.07, 0.55, 16),
                 Material::preset("leather", Color::rgb(0.42,0.24,0.12)), Vec3::new(0.0,-0.18,0.0));
            sphere(&mut weapon, "BladePommel", 0.11, energy, Vec3::new(0.0,-0.48,0.0), Vec3::ONE);
            part(&mut weapon, "BladeGuard", Mesh::box_mesh(Vec3::new(0.62,0.12,0.21)), trim,
                 Vec3::new(0.0,0.12,0.0));
            let mut glow = Node::new("BladeGlow")
                .with_mesh(Mesh::cone(0.14, 1.70, 20), energy).at(Vec3::new(0.0,1.0,0.0));
            glow.transform.scale = Vec3::new(1.0, 1.0, 0.38);
            weapon.children.push(glow);
            let mut core_blade = Node::new("BladeCore")
                .with_mesh(Mesh::cone(0.08, 1.62, 16), core).at(Vec3::new(0.0,0.97,0.02));
            core_blade.transform.scale = Vec3::new(1.0, 1.0, 0.30);
            weapon.children.push(core_blade);
        } else {
            part(&mut weapon, "StaffShaft", Mesh::cylinder(0.06, 2.3, 16), armor,
                 Vec3::new(0.0, 0.45, 0.0));
            for i in 0..4 {
                let a = i as f32 / 4.0 * std::f32::consts::TAU;
                let mut claw = Node::new(&format!("StaffClaw{i}"))
                    .with_mesh(Mesh::cone(0.09, 0.55, 12), armor)
                    .at(Vec3::new(a.cos() * 0.24, 1.72, a.sin() * 0.24));
                claw.transform.rotation = Quat::from_euler(a.sin() * 0.45, 0.0, -a.cos() * 0.45);
                weapon.children.push(claw);
            }
            sphere(&mut weapon, "VoidOrb", 0.27, energy, Vec3::new(0.0, 1.78, 0.0), Vec3::ONE);
            sphere(&mut weapon, "VoidOrbCore", 0.15, core, Vec3::new(0.0, 1.78, 0.10), Vec3::ONE);
            let ring = Node::new("VoidRing")
                .with_mesh(Mesh::torus(0.42, 0.035, 48, 8), energy)
                .at(Vec3::new(0.0, 1.78, 0.0)).rotated(Quat::from_euler(1.1, 0.4, 0.0));
            weapon.children.push(ring);
        }
        hand.children.push(weapon);
    }

    // Legs: armored thigh, shin, boot.
    for side in ["Left", "Right"] {
        {
            let thigh = root.find_mut(&format!("{side}Thigh")).unwrap();
            sphere(thigh, &format!("{side}ThighMesh"), 0.38, armor,
                   Vec3::new(0.0, -0.24, 0.0), Vec3::new(0.98, 1.3, 0.98));
        }
        {
            let shin = root.find_mut(&format!("{side}Shin")).unwrap();
            let mesh = Node::new(&format!("{side}LegMesh"))
                .with_mesh(Mesh::capsule(0.15, 0.42, 22), skin_dark)
                .at(Vec3::new(0.0, -0.18, 0.0));
            shin.children.push(mesh);
            sphere(shin, &format!("{side}KneeGuard"), 0.17, trim,
                   Vec3::new(0.0, -0.02, 0.16), Vec3::new(1.0, 1.0, 0.6));
            // VQ3.7 knee joint + calf so leg bends without a gap.
            sphere(shin, &format!("{side}Knee"), 0.19, skin_dark,
                   Vec3::new(0.0, 0.0, 0.0), Vec3::ONE);
            sphere(shin, &format!("{side}Calf"), 0.20, skin_dark,
                   Vec3::new(0.0, -0.16, -0.08), Vec3::new(0.9, 1.25, 0.9));
        }
        {
            let foot = root.find_mut(&format!("{side}Foot")).unwrap();
            sphere(foot, &format!("{side}Boot"), 0.31, armor,
                   Vec3::new(0.0, -0.12, 0.06), Vec3::new(0.98, 0.64, 1.42));
            part(foot, &format!("{side}Sole"), Mesh::box_mesh(Vec3::new(0.57, 0.10, 0.66)), trim,
                 Vec3::new(0.0, -0.28, 0.08));
            // VQ3.7 foot: ankle joint, toe cap + toe grooves, heel.
            sphere(foot, &format!("{side}Ankle"), 0.17, skin_dark,
                   Vec3::new(0.0, 0.02, 0.0), Vec3::ONE);
            sphere(foot, &format!("{side}ToeCap"), 0.22, armor,
                   Vec3::new(0.0, -0.15, 0.40), Vec3::new(1.0, 0.58, 0.70));
            for t in 0..3 {
                part(foot, &format!("{side}ToeGroove{t}"),
                     Mesh::box_mesh(Vec3::new(0.022, 0.09, 0.14)), trim,
                     Vec3::new((t as f32 - 1.0) * 0.16, -0.16, 0.52));
            }
            part(foot, &format!("{side}Heel"), Mesh::box_mesh(Vec3::new(0.48, 0.16, 0.20)), armor,
                 Vec3::new(0.0, -0.24, -0.24));
        }
    }

    // Skin bindings (framework standard weights).
    let mut rig = rig;
    for (part_name, bone, w) in [("Body","Chest",0.8),("Body","Spine",0.2),
        ("ChestArmor","Chest",1.0),("LeftEye","Head",1.0),("RightEye","Head",1.0),
        ("Crown","Head",1.0),("Weapon","RightHand",1.0),
        ("LeftBoot","LeftFoot",1.0),("RightBoot","RightFoot",1.0)] {
        let _ = rig.bind(part_name, bone, w);
    }
    Ok((root, rig))
}

fn track(node: &str, keys: Vec<Key>) -> Track { Track { node: node.into(), keys } }
fn rot_keys(node: &str, keys: &[(f32, f32, f32, f32)]) -> Track {
    track(node, keys.iter().map(|(t,x,y,z)| Key::rot(*t,*x,*y,*z)).collect())
}

/// Measures of a walk cycle.
#[derive(Clone, Copy, Debug)]
pub struct Gait {
    pub seconds: f32,
    pub travel: f32,
    /// 0: the left foot stands first.
    pub phase: f32,
    /// Height of hip and foot at rest.
    pub hip: f32,
    pub foot: f32,
    pub foot_forward: f32,
    pub thigh: f32,
    pub shin: f32,
    pub lift: f32,
    /// Longest distance from hip to foot.
    pub reach: f32,
    /// Seconds between keys.
    pub step: f32,
}

/// IK foot-plant keys: planted foot stays world-fixed while the
/// pelvis travels at constant speed. Dense keys (every 0.025s) keep
/// interpolation slide near zero. `phase` 0 = left stance first.
pub fn ik_leg_keys(upper: &str, lower: &str, gait: &Gait) -> (Track, Track) {
    let Gait { seconds: duration, travel, phase, hip: hip_y, foot: foot_y, foot_forward, thigh, shin, lift: height, reach: longest, step } = *gait;
    let (mut up, mut low) = (Vec::new(), Vec::new());
    let steps = (duration / step).round() as i32;
    for i in 0..=steps {
        let t = duration * i as f32 / steps as f32;
        let u = (t / duration + phase) % 1.0;      // gait cycle position
        let hip_z = travel * t / duration;
        // Stance u in [0,0.5): plant fixed at cycle start + travel/2.
        // Swing u in [0.5,1): foot arcs to next plant.
        let cycle = (t / duration + phase).floor();
        let plant0 = (cycle - phase) * travel + travel * 0.25;
        let (foot_z, lift) = if u < 0.5 {
            (plant0, 0.0)
        } else {
            let s = (u - 0.5) * 2.0;
            // Smootherstep: zero velocity/acceleration at plant and
            // liftoff; fast-rising lift leaves ground contact quickly.
            let e = s * s * s * (10.0 - 15.0 * s + 6.0 * s * s);
            (plant0 + travel * e,
             (s * std::f32::consts::PI).sin().powf(0.55) * height)
        };
        let dz = foot_z - hip_z;
        let dy = hip_y - (foot_y + lift);
        // Compensate the foot bone's +z offset (rotated by shin):
        // iterate IK twice so the foot bone itself lands on plant.
        let (mut urx, mut lrx) = (0.0f32, 0.0f32);
        for _ in 0..2 {
            let total = urx + lrx;
            let dz2 = dz - foot_forward * total.cos();
            let dy2 = dy - foot_forward * total.sin();
            let reach = (dy2 * dy2 + dz2 * dz2).sqrt().min(longest);
            let dir = dz2.atan2(dy2);
            let pose = ik_pose(thigh, shin, reach, dir);
            urx = pose.0; lrx = pose.1;
        }
        up.push(Key::rot(t, urx, 0.0, 0.0));
        low.push(Key::rot(t, lrx, 0.0, 0.0));
    }
    (Track { node: upper.into(), keys: up }, Track { node: lower.into(), keys: low })
}

/// The walk of the standard rig: `ik_leg_keys` with its measures.
fn standard_leg_keys(upper: &str, lower: &str, duration: f32, travel: f32, phase: f32)
    -> (Track, Track)
{
    ik_leg_keys(upper, lower, &Gait {
        seconds: duration, travel, phase,
        hip: 1.00,            // pelvis 1.30 + key -0.12 + thigh -0.18
        foot: 0.28,           // foot bone rest height
        foot_forward: 0.10, thigh: 0.46, shin: 0.38, lift: 0.38, reach: 0.835, step: 0.025,
    })
}

/// Shared standard clips for every framework character (retargeted
/// by identical rig): idle/poster/walk/run/jump/attack/defend.
pub fn standard_clips() -> HashMap<String, Clip> {
    let mut clips = HashMap::new();
    let mut add = |name: &str, duration: f32, tracks: Vec<Track>| {
        clips.insert(name.to_string(), Clip { name: name.into(), duration, tracks });
    };
    add("idle", 2.0, vec![
        track("Chest", vec![Key::pos(0.0,0.0,0.0,0.0), Key::pos(1.0,0.0,0.05,0.0), Key::pos(2.0,0.0,0.0,0.0)]),
        rot_keys("LeftUpperArm", &[(0.0,0.0,0.0,0.10),(1.0,0.0,0.0,-0.06),(2.0,0.0,0.0,0.10)]),
        rot_keys("RightUpperArm", &[(0.0,0.0,0.0,-0.28),(1.0,0.0,0.0,-0.16),(2.0,0.0,0.0,-0.28)]),
        rot_keys("Cape", &[(0.0,0.0,0.0,0.0),(1.0,0.14,0.0,0.0),(2.0,0.0,0.0,0.0)]),
        track("Aura", vec![Key::scale_key(0.0,0.62,0.62,0.62), Key::scale_key(1.0,0.74,0.74,0.74), Key::scale_key(2.0,0.62,0.62,0.62)]),
        track("AuraInner", vec![Key::scale_key(0.0,0.62,0.62,0.62), Key::scale_key(2.0,0.62,0.62,0.62)]),
    ]);
    add("poster", 1.8, vec![
        track("Chest", vec![Key::new(0.0, Vec3::new(0.0,0.10,0.0), Vec3::new(-0.04,-0.14,0.0)),
                            Key::new(1.8, Vec3::new(0.0,0.10,0.0), Vec3::new(-0.04,-0.14,0.0))]),
        rot_keys("RightUpperArm", &[(0.0,-0.35,0.0,2.15),(1.8,-0.35,0.0,2.15)]),
        rot_keys("LeftUpperArm", &[(0.0,0.25,0.0,-0.55),(1.8,0.25,0.0,-0.55)]),
        rot_keys("LeftThigh", &[(0.0,0.0,0.0,0.30),(1.8,0.0,0.0,0.30)]),
        rot_keys("RightThigh", &[(0.0,0.0,0.0,-0.30),(1.8,0.0,0.0,-0.30)]),
        rot_keys("Cape", &[(0.0,0.42,0.0,-0.18),(1.8,0.42,0.0,-0.18)]),
        track("Aura", vec![Key::scale_key(0.0,1.02,1.02,1.02), Key::scale_key(1.8,1.02,1.02,1.02)]),
        track("AuraInner", vec![Key::scale_key(0.0,1.02,1.02,1.02), Key::scale_key(1.8,1.02,1.02,1.02)]),
        rot_keys("Weapon", &[(0.0,0.0,0.0,-1.50),(1.8,0.0,0.0,-1.50)]),
    ]);
    // Walk: constant-speed pelvis (dense linear keys defeat smoothstep
    // speed wobble) + IK foot plants.
    let walk_tracks = |duration: f32, travel: f32, lean: f32| {
        let mut pelvis = Vec::new();
        for i in 0..=12 {
            let t = duration * i as f32 / 12.0;
            pelvis.push(Key::new(t, Vec3::new(0.0, -0.12, travel * t / duration),
                                 Vec3::new(lean, 0.0, 0.0)));
        }
        let (lu, ll) = standard_leg_keys("LeftThigh", "LeftShin", duration, travel, 0.0);
        let (ru, rl) = standard_leg_keys("RightThigh", "RightShin", duration, travel, 0.5);
        vec![track("Pelvis", pelvis), lu, ll, ru, rl,
            rot_keys("LeftUpperArm", &[(0.0,-0.55,0.0,0.12),(duration/2.0,0.55,0.0,0.12),(duration,-0.55,0.0,0.12)]),
            rot_keys("RightUpperArm", &[(0.0,0.55,0.0,-0.12),(duration/2.0,-0.55,0.0,-0.12),(duration,0.55,0.0,-0.12)]),
            rot_keys("Chest", &[(0.0,0.0,0.14,0.0),(duration/2.0,0.0,-0.14,0.0),(duration,0.0,0.14,0.0)]),
            rot_keys("Cape", &[(0.0,0.25,0.0,0.0),(duration,0.35,0.0,0.0)]),
        ]
    };
    add("walk", 1.2, walk_tracks(1.2, 1.0, 0.0));
    add("run", 0.8, walk_tracks(0.8, 1.6, 0.22));
    add("jump", 1.2, vec![
        track("Pelvis", vec![
            Key::pos(0.0,0.0,0.0,0.0), Key::new(0.22, Vec3::new(0.0,-0.26,0.0), Vec3::new(0.18,0.0,0.0)),
            Key::new(0.62, Vec3::new(0.0,1.35,0.0), Vec3::new(-0.10,0.0,0.0)),
            Key::new(0.98, Vec3::new(0.0,0.0,0.0), Vec3::new(0.14,0.0,0.0)),
            Key::pos(1.2,0.0,-0.10,0.0)]),
        rot_keys("LeftUpperArm", &[(0.0,0.0,0.0,0.15),(0.62,0.0,0.0,2.75),(1.2,0.0,0.0,0.15)]),
        rot_keys("RightUpperArm", &[(0.0,0.0,0.0,-0.15),(0.62,0.0,0.0,-2.75),(1.2,0.0,0.0,-0.15)]),
        rot_keys("LeftThigh", &[(0.0,0.20,0.0,0.0),(0.22,-0.85,0.0,0.0),(0.62,0.75,0.0,0.0),(1.2,0.0,0.0,0.0)]),
        rot_keys("RightThigh", &[(0.0,-0.20,0.0,0.0),(0.22,-0.85,0.0,0.0),(0.62,-0.55,0.0,0.0),(1.2,0.0,0.0,0.0)]),
        rot_keys("LeftShin", &[(0.22,1.15,0.0,0.0),(0.62,0.55,0.0,0.0),(1.2,0.10,0.0,0.0)]),
        rot_keys("Cape", &[(0.0,0.1,0.0,0.0),(0.62,0.9,0.0,0.0),(1.2,0.2,0.0,0.0)]),
    ]);
    add("attack", 1.4, vec![
        track("Chest", vec![
            Key::new(0.0, Vec3::ZERO, Vec3::new(0.0,0.45,0.0)),
            Key::new(0.45, Vec3::new(0.0,0.12,0.25), Vec3::new(-0.15,-0.55,0.0)),
            Key::new(0.9, Vec3::new(0.0,0.05,0.45), Vec3::new(0.35,-0.75,0.0)),
            Key::new(1.4, Vec3::ZERO, Vec3::new(0.0,-0.14,0.0))]),
        rot_keys("RightUpperArm", &[(0.0,-0.3,0.0,2.6),(0.45,-0.4,0.0,2.95),(0.9,1.25,0.0,0.45),(1.4,0.4,0.0,0.6)]),
        rot_keys("LeftUpperArm", &[(0.0,0.4,0.0,-0.9),(0.9,-0.6,0.0,-1.6),(1.4,0.25,0.0,-0.55)]),
        rot_keys("LeftThigh", &[(0.0,-0.5,0.0,0.25),(0.9,-0.85,0.0,0.3),(1.4,-0.3,0.0,0.3)]),
        rot_keys("RightThigh", &[(0.0,0.55,0.0,-0.25),(0.9,0.75,0.0,-0.3),(1.4,0.3,0.0,-0.3)]),
        rot_keys("Cape", &[(0.0,0.2,0.0,0.0),(0.9,0.95,0.0,-0.25),(1.4,0.42,0.0,-0.18)]),
        track("Aura", vec![Key::scale_key(0.0,0.7,0.7,0.7), Key::scale_key(0.9,1.45,1.45,1.45), Key::scale_key(1.4,1.02,1.02,1.02)]),
        track("AuraInner", vec![Key::scale_key(0.0,0.7,0.7,0.7), Key::scale_key(1.4,1.02,1.02,1.02)]),
        rot_keys("Weapon", &[(0.0,0.0,0.0,-2.2),(0.9,0.0,0.0,-0.4),(1.4,0.0,0.0,-1.5)]),
    ]);
    add("defend", 1.4, vec![
        track("Chest", vec![
            Key::new(0.0, Vec3::ZERO, Vec3::new(0.0,0.0,0.0)),
            Key::new(0.4, Vec3::new(0.0,-0.14,-0.12), Vec3::new(0.28,0.35,0.0)),
            Key::new(1.4, Vec3::new(0.0,-0.10,-0.08), Vec3::new(0.22,0.30,0.0))]),
        rot_keys("LeftUpperArm", &[(0.0,0.0,0.0,-0.3),(0.4,-1.35,0.0,-0.45),(1.4,-1.35,0.0,-0.45)]),
        rot_keys("RightUpperArm", &[(0.0,0.0,0.0,-0.3),(0.4,-1.15,0.0,0.75),(1.4,-1.15,0.0,0.75)]),
        rot_keys("LeftThigh", &[(0.0,0.0,0.0,0.3),(1.4,-0.45,0.0,0.35)]),
        rot_keys("RightThigh", &[(0.0,0.0,0.0,-0.3),(1.4,0.5,0.0,-0.35)]),
        rot_keys("Cape", &[(0.0,0.15,0.0,0.0),(1.4,0.55,0.0,0.15)]),
        track("Aura", vec![Key::scale_key(0.0,0.62,0.62,0.62), Key::scale_key(0.4,1.25,1.25,1.25), Key::scale_key(1.4,1.15,1.15,1.15)]),
        track("AuraInner", vec![Key::scale_key(0.0,0.62,0.62,0.62), Key::scale_key(1.4,1.15,1.15,1.15)]),
    ]);
    clips
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{capture_rest, foot_slide_metric};
    use crate::validate::validate_scene;

    #[test]
    fn framework_builds_kings_from_config_only() {
        for (body, crown, weapon) in [("apple","gold","solar_blade"), ("dragon","horned","void_staff")] {
            let cfg = CharacterConfig { body: body.into(), crown: crown.into(),
                weapon: weapon.into(), ..Default::default() };
            let (node, rig) = build_character(&cfg).unwrap();
            assert!(rig.is_humanoid());
            for part in ["Body","LeftEye","RightIris","Mouth","Crown","ChestArmor",
                         "LeftPauldron","Weapon","Cape","Aura","LeftBoot"] {
                assert!(node.find(part).is_some(), "{body} missing {part}");
            }
            let report = validate_scene(&node);
            assert_eq!(report.degenerate_faces, 0, "{body}");
            assert_eq!(report.non_manifold_edges, 0, "{body}");
            assert_eq!(report.uv_errors, 0, "{body}");
            assert!(report.faces > 10_000 && report.faces < 120_000, "{body} faces {}", report.faces);
        }
        // VQ3.7 character detail parts exist on both kings.
        for (body, crown, weapon) in [("apple","gold","solar_blade"), ("dragon","horned","void_staff")] {
            let cfg = CharacterConfig { body: body.into(), crown: crown.into(),
                weapon: weapon.into(), ..Default::default() };
            let (node, _) = build_character(&cfg).unwrap();
            for part in ["LeftPupilRim","RightCollarette","LeftWaterline",
                         "LeftBrowTail","RightBrowTail","NoseBridge","Tooth0","Tooth3",
                         "TongueGroove","LeftMouthCorner","LeftElbow","RightThumb",
                         "LeftKnuckle3","RightKnee","LeftCalf","RightAnkle",
                         "LeftToeCap","RightToeGroove2","LeftWristCuff"] {
                assert!(node.find(part).is_some(), "{body} missing VQ3.7 {part}");
            }
        }
        let bad = CharacterConfig { body: "banana".into(), ..Default::default() };
        assert!(build_character(&bad).is_err());
        let cluster = CharacterConfig { body: "cluster".into(), ..Default::default() };
        assert!(build_character(&cluster).is_err());
    }

    #[test]
    fn vq37_character_detail_preserves_identity() {
        // Same proportions/identity anchors, richer detail parts.
        let (node, _) = build_character(&CharacterConfig::default()).unwrap();
        let body = node.find("Body").unwrap();
        assert!((body.transform.scale.x - 1.04).abs() < 0.001);
        for part in ["LeftEye","RightIris","Mouth","Crown","LeftPupilRim",
                     "Tooth2","LeftThumb","RightToeCap"] {
            assert!(node.find(part).is_some(), "missing {part}");
        }
        let report = validate_scene(&node);
        assert_eq!(report.degenerate_faces, 0);
        assert_eq!(report.uv_errors, 0);
    }

    #[test]
    fn standard_clips_walk_slide_low() {
        let cfg = CharacterConfig::default();
        let (node, _) = build_character(&cfg).unwrap();
        let rest = capture_rest(&node);
        let clips = standard_clips();
        for name in ["idle","poster","walk","run","jump","attack","defend"] {
            assert!(clips.contains_key(name), "{name}");
        }
        let walk = &clips["walk"];
        let l = foot_slide_metric(walk, &node, &rest, "LeftFoot");
        let r = foot_slide_metric(walk, &node, &rest, "RightFoot");
        assert!(l < 0.35 && r < 0.35, "walk slide l={l} r={r}");
    }
}
