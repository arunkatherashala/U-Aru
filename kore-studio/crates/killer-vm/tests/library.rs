//! Colour names and material presets must stay what they were when they were
//! Rust code. The digests were recorded before the move to `.killer` files.

use killer_core::scene::{Color, Material};

fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// All names, and one that does not exist.
#[rustfmt::skip]
const COLORS: &[&str] = &["green","dark_green","red","skin","white","black","gold","pink","orange","yellow","purple","blue","brown","grape","grape_dark","grape_light","leaf","melon","melon_dark","banana","banana_dark","strawberry","strawberry_dark","cream","ninja","glove","tongue","apple","apple_dark","apple_light","armor_red","armor_gold","solar","solar_core","cape_red","dragon","dragon_dark","dragon_pink","scale","scale_dark","void","void_core","dark_armor","dark_steel","cape_dark","stone","leather","iris_gold","iris_violet","no_such_colour"];
#[rustfmt::skip]
const PRESETS: &[&str] = &["grape_skin", "apple_skin", "dragon_skin", "melon_rind", "leaf", "cloth", "leather", "metal",
    "gold_metal", "eye_white", "iris", "cornea", "sunglass", "no_such_preset"];

/// Exact bits, also of numbers that print alike.
fn bits(m: &Material) -> Vec<u32> {
    let c = |c: Color| [c.r, c.g, c.b];
    let rest = [
        m.shininess, m.clearcoat, m.subsurface, m.roughness, m.metallic, m.specular, m.normal_strength, m.height, m.ao,
        m.variation, m.noise_scale, m.seed,
    ];
    c(m.color).into_iter().chain(c(m.emissive)).chain(rest).map(f32::to_bits).collect()
}

#[test]
fn d4_named_colours_are_unchanged() {
    let text: String = COLORS
        .iter()
        .map(|n| {
            let c = killer_vm::color_named(n);
            format!("{n} {:?}\n", [c.r, c.g, c.b].map(f32::to_bits))
        })
        .collect();
    assert_eq!(fnv1a(&text), 0xc29a222adf68b542, "{:#x}", fnv1a(&text));
}

#[test]
fn d4_material_presets_are_unchanged() {
    let text: String = PRESETS
        .iter()
        .map(|n| format!("{n} {:?}\n", bits(&Material::preset(n, Color::rgb(0.21, 0.47, 0.83)))))
        .collect();
    assert_eq!(fnv1a(&text), 0x5c7a389c05351773, "{:#x}", fnv1a(&text));
}
