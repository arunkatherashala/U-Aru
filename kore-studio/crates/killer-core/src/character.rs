//! Procedural fruit characters. v0.1: Watermelon Superhero.
//! v0.2 (character creation/rigging) will generalize this into a builder
//! driven from Killer scripts: `studio.character("banana").hat("wizard")...`

use crate::math::{Quat, Vec3};
use crate::scene::{Color, Material, Mesh, Node};

fn part(name: &str, mesh: Mesh, material: Material, pos: Vec3) -> Node {
    Node::new(name).with_mesh(mesh, material).at(pos)
}

/// The ClickNMix hero: round watermelon body with dark stripes, big eyes,
/// smile, arms with fists, legs with shoes, red superhero cape, gold belt,
/// green stem. Parts are named nodes so animation clips can pose them:
/// Body, LeftArm, RightArm, LeftLeg, RightLeg, Cape, Eyes...
pub fn watermelon_superhero() -> Node {
    let green = Material::shiny(Color::rgb(0.12, 0.62, 0.25));
    let dark_green = Material::matte(Color::rgb(0.05, 0.38, 0.16));
    let red = Material::shiny(Color::rgb(0.92, 0.16, 0.22));
    let skin = Material::matte(Color::rgb(0.55, 0.85, 0.45));
    let white = Material::shiny(Color::rgb(1.0, 1.0, 1.0));
    let black = Material::matte(Color::rgb(0.05, 0.05, 0.08));
    let gold = Material::glowing(Color::rgb(1.0, 0.78, 0.15), Color::rgb(0.18, 0.10, 0.0));
    let pink = Material::matte(Color::rgb(1.0, 0.62, 0.68));

    let mut hero = Node::new("WatermelonHero");

    // Cape behind the body (slightly tilted plane made from a thin box).
    let cape = part(
        "Cape",
        Mesh::box_mesh(Vec3::new(1.5, 2.1, 0.08)),
        red,
        Vec3::new(0.0, 1.55, -0.78),
    )
    .rotated(Quat::from_euler(0.22, 0.0, 0.0));
    hero.children.push(cape);

    // Body: big round watermelon.
    let mut body = part("Body", Mesh::sphere(1.05, 36, 26), green, Vec3::new(0.0, 1.75, 0.0))
        .scaled(Vec3::new(1.0, 1.08, 0.95));
    // Stripes: thin dark tori approximated by scaled sphere shells is costly;
    // use flattened dark boxes hugging the surface front/back.
    for i in -2..=2 {
        let x = i as f32 * 0.42;
        let z = (1.05f32.powi(2) - x * x).max(0.05).sqrt() * 0.95;
        body.children.push(
            part(
                &format!("Stripe{}", i + 2),
                Mesh::box_mesh(Vec3::new(0.16, 1.9, 0.06)),
                dark_green,
                Vec3::new(x, 0.0, z - 0.02),
            )
            .rotated(Quat::from_euler(0.0, -x * 0.55, x * 0.18)),
        );
    }
    // Belly badge: gold star disc (flattened sphere) with red center.
    body.children.push(
        part("Badge", Mesh::sphere(0.34, 20, 14), gold, Vec3::new(0.0, -0.28, 0.92))
            .scaled(Vec3::new(1.0, 1.0, 0.35)),
    );
    body.children.push(
        part("BadgeCore", Mesh::sphere(0.19, 16, 12), red, Vec3::new(0.0, -0.28, 1.0))
            .scaled(Vec3::new(1.0, 1.0, 0.35)),
    );
    // Belt
    body.children.push(
        part("Belt", Mesh::sphere(1.07, 32, 10), gold, Vec3::new(0.0, -0.72, 0.0))
            .scaled(Vec3::new(1.0, 0.16, 0.95)),
    );
    // Stem
    body.children.push(
        part("Stem", Mesh::capsule(0.09, 0.28, 10), dark_green, Vec3::new(0.0, 1.22, 0.0))
            .rotated(Quat::from_euler(0.0, 0.0, 0.35)),
    );
    // Eyes (big, cute) + pupils + shine
    for (side, x) in [("Left", -0.36), ("Right", 0.36)] {
        body.children.push(
            part(&format!("{side}Eye"), Mesh::sphere(0.21, 18, 14), white, Vec3::new(x, 0.38, 0.88))
                .scaled(Vec3::new(1.0, 1.25, 0.55)),
        );
        body.children.push(
            part(&format!("{side}Pupil"), Mesh::sphere(0.105, 14, 10), black, Vec3::new(x, 0.40, 1.02))
                .scaled(Vec3::new(1.0, 1.2, 0.5)),
        );
        body.children.push(part(
            &format!("{side}Shine"),
            Mesh::sphere(0.04, 8, 6),
            Material::glowing(white.color, Color::rgb(0.6, 0.6, 0.6)),
            Vec3::new(x + 0.05, 0.50, 1.09),
        ));
        // Cheeks
        body.children.push(
            part(&format!("{side}Cheek"), Mesh::sphere(0.14, 12, 8), pink, Vec3::new(x * 1.75, 0.02, 0.80))
                .scaled(Vec3::new(1.0, 0.7, 0.4)),
        );
        // Determined superhero brows
        body.children.push(
            part(&format!("{side}Brow"), Mesh::box_mesh(Vec3::new(0.34, 0.07, 0.06)), black, Vec3::new(x, 0.72, 0.92))
                .rotated(Quat::from_euler(0.0, 0.0, if x < 0.0 { -0.28 } else { 0.28 })),
        );
    }
    // Smile: flattened dark torus substitute — small curved row of spheres.
    for i in -2..=2 {
        let t = i as f32 / 2.0;
        body.children.push(part(
            &format!("Mouth{}", i + 2),
            Mesh::sphere(0.055, 8, 6),
            black,
            Vec3::new(t * 0.30, -0.02 - (1.0 - t * t) * 0.13, 0.99),
        ));
    }
    hero.children.push(body);

    // Arms: capsule + fist, pivoted at shoulder via child offset.
    for (side, x) in [("Left", -1.08), ("Right", 1.08)] {
        let mut arm = Node::new(&format!("{side}Arm")).at(Vec3::new(x, 2.15, 0.0));
        arm.children.push(
            part("ArmMesh", Mesh::capsule(0.17, 0.55, 12), skin, Vec3::new(x.signum() * 0.22, -0.32, 0.0))
                .rotated(Quat::from_euler(0.0, 0.0, x.signum() * 0.5)),
        );
        arm.children.push(part(
            "Fist",
            Mesh::sphere(0.23, 16, 12),
            red,
            Vec3::new(x.signum() * 0.42, -0.68, 0.0),
        ));
        hero.children.push(arm);
    }
    // Legs: capsule + shoe, pivoted at hip.
    for (side, x) in [("Left", -0.42), ("Right", 0.42)] {
        let mut leg = Node::new(&format!("{side}Leg")).at(Vec3::new(x, 0.78, 0.0));
        leg.children.push(part(
            "LegMesh",
            Mesh::capsule(0.19, 0.4, 12),
            skin,
            Vec3::new(0.0, -0.32, 0.0),
        ));
        leg.children.push(
            part("Shoe", Mesh::sphere(0.27, 16, 12), red, Vec3::new(0.0, -0.66, 0.12))
                .scaled(Vec3::new(0.95, 0.62, 1.35)),
        );
        hero.children.push(leg);
    }
    hero
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_has_named_parts() {
        let hero = watermelon_superhero();
        for name in ["Body", "Cape", "LeftArm", "RightArm", "LeftLeg", "RightLeg", "Badge"] {
            assert!(hero.find(name).is_some(), "missing {name}");
        }
        assert!(hero.count_nodes() > 25);
    }
}
