//! The digests were recorded when a scene had fewer fields. This gives the text
//! of then: each field the engine has gained since is left out, but only while
//! it holds the value that does nothing. Any other value stays in the text and
//! changes the digest.

/// Fields of a material since the surface engine, with their neutral values.
/// `None`: a strength or tint that only works together with a field that is off.
const MATERIAL: &[(&str, Option<&str>)] = &[
    ("pattern", Some("0")),
    ("detail", None),
    ("pore", None),
    ("sss_color", None),
    ("alpha", Some("1.0")),
    ("transmission", Some("0.0")),
    ("ior", Some("1.5")),
    ("iridescence", Some("0.0")),
    ("flat_shading", Some("false")),
    ("wear", Some("0.0")),
    ("trim", Some("0")),
    ("trim_color", None),
    ("trim_repeats", Some("8.0")),
    ("sheen", Some("0.0")),
    ("fold_shade", Some("0.0")),
    ("fold_freq", Some("6.0")),
    ("curl_shade", Some("0.0")),
    ("internal", Some("0.0")),
    ("layer", Some("0.0")),
];

/// Length of the new material fields at the start of `text`, if all are neutral.
fn neutral_material(text: &str) -> Option<usize> {
    let mut at = 0;
    for (name, want) in MATERIAL {
        at += text[at..].strip_prefix(&format!(", {name}: ")).map(|rest| text[at..].len() - rest.len())?;
        let rest = &text[at..];
        let end = match want {
            Some(v) => rest.starts_with(v).then_some(v.len())?,
            None if rest.starts_with("Color {") => rest.find('}')? + 1,
            None => rest.find([',', ' '])?,
        };
        at += end;
    }
    text[at..].starts_with(" }").then_some(at)
}

pub fn text(now: &str) -> String {
    let mut out = String::with_capacity(now.len());
    let mut rest = now;
    while let Some(i) = rest.find(", pattern: ") {
        out.push_str(&rest[..i]);
        let skip = neutral_material(&rest[i..]).unwrap_or(0);
        if skip == 0 {
            out.push_str(", pattern: ");
            rest = &rest[i + ", pattern: ".len()..];
        } else {
            rest = &rest[i + skip..];
        }
    }
    out.push_str(rest);
    let scene = format!("{:?}", killer_core::scene::Scene::new());
    let tail = &scene[scene.find(", profile: ").unwrap()..scene.len() - " }".len()];
    for new in [", skin: None, carves: [], texture: None", ", ease: Smooth", ", backdrop_display_exact: false", tail] {
        out = out.replace(new, "");
    }
    out
}

#[test]
fn a_changed_field_stays_in_the_text() {
    use killer_core::scene::{Color, Material};
    let plain = Material::matte(Color::rgb(0.1, 0.2, 0.3));
    assert!(!text(&format!("{plain:?}")).contains("pattern"));
    for m in [Material { pattern: 3, ..plain }, Material { alpha: 0.5, ..plain }, Material { layer: 1.0, ..plain }] {
        let full = format!("{m:?}");
        assert_eq!(text(&full), full);
    }
}
