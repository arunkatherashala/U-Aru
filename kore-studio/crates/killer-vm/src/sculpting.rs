//! Sculptures: meshes of round forms that melt into one skin.
//!
//! ```text
//! studio.mesh("Arm", shape = "sculpture", detail = 120, forms = [
//!   ["limb", [0, 0, 0], [0.6, -0.3, 0], [0.16, 0.12]],
//!   ["ball", [0.3, -0.06, 0.05], [0.2, 0.13, 0.13], [0, 0, -27], 0.08],
//!   ["cut ball", [0.95, 0.17, 0.1], 0.05]])
//! ```
//!
//! `tube`: points of a smooth curve, a thickness for each or one for all, blend.
//! `outline`: [x, y] points of a closed smooth curve, how far it reaches in Z,
//! how much wider it is, blend; a point given twice is a sharp corner.
//! `paint = [[color, soft, forms], ...]` colours the skin inside those forms.
//!
//! Sheets are cloth and leaves: `shape = "sheet", rows = [[[x, y, z], ...], ...],
//! thick = 0.02, detail = 6`, seen from the front with rows from top to bottom.
//!
//! `ball`: middle, half sizes, turn in degrees, blend. `limb`: both ends,
//! thickness at the ends, blend. `box`: middle, half sizes, turn, blend, round.
//! What is left out at the end is 0. `cut` takes away, `keep` leaves only what
//! lies inside.

use crate::stage::{list, number, Args};
use crate::{suggest, Result, ScriptError, Value};
use killer_core::sculpture::{Coat, Form, FormKind, FormWork, Sculpture};
use killer_core::sheet::Sheet;

const DETAIL: u32 = 64;
const KINDS: [&str; 5] = ["ball", "limb", "box", "tube", "outline"];

fn fail<T>(m: impl Into<String>) -> Result<T> {
    Err(ScriptError(m.into()))
}

pub(crate) fn sculpture(a: &mut Args) -> Result<Sculpture> {
    let detail = a.count("detail", DETAIL)?;
    let Some(rows) = a.get("forms") else {
        return fail("sculpture: forms = [[\"ball\", [x, y, z], size], ...] is missing");
    };
    let forms = forms(rows).map_err(|e| ScriptError(format!("sculpture: {}", e.0)))?;
    let paint = match a.get("paint") {
        None => Vec::new(),
        Some(Value::List(l)) => l
            .iter()
            .enumerate()
            .map(|(i, v)| coat(v).map_err(|e| ScriptError(format!("sculpture: paint {}: {}", i + 1, e.0))))
            .collect::<Result<_>>()?,
        Some(_) => return fail("sculpture: paint = [[color, soft, forms], ...]"),
    };
    let s = Sculpture { detail, forms, paint };
    s.check().map_err(|e| ScriptError(format!("sculpture: {e}")))?;
    Ok(s)
}

fn forms(v: &Value) -> Result<Vec<Form>> {
    let Value::List(rows) = v else { return fail("the forms must be a list") };
    let numbered = |(i, v)| form(v).map_err(|e| ScriptError(format!("form {}: {}", i + 1, e.0)));
    rows.iter().enumerate().map(numbered).collect()
}

fn coat(v: &Value) -> Result<Coat> {
    let Value::List(v) = v else { return fail("a list is needed: [color, soft, forms]") };
    let [color, soft, inside] = v.as_slice() else { return fail("three values are needed: color, soft, forms") };
    let color = match some::<4>(Some(color), "the color", None) {
        Ok(c) if matches!(color, Value::List(_)) => c,
        _ => {
            let c: [f32; 3] = some(Some(color), "the color", None)?;
            [c[0], c[1], c[2], 1.0]
        }
    };
    Ok(Coat { color, soft: one(Some(soft), "soft")?, forms: forms(inside)? })
}

/// A list of places.
fn places<const N: usize>(v: Option<&Value>, what: &str) -> Result<Vec<[f32; N]>> {
    match v {
        Some(Value::List(l)) => l
            .iter()
            .map(|p| if matches!(p, Value::List(_)) { some(Some(p), what, None) } else { some(None, what, None) })
            .collect(),
        _ => fail(format!("{what} must be a list of lists of {N} numbers")),
    }
}

pub(crate) fn sheet(a: &mut Args) -> Result<Sheet> {
    let Some(Value::List(rows)) = a.get("rows") else {
        return fail("sheet: rows = [[[x, y, z], ...], ...] is missing");
    };
    let row = |(i, r)| places(Some(r), "the row").map_err(|e| ScriptError(format!("sheet: row {}: {}", i + 1, e.0)));
    let rows = rows.iter().enumerate().map(row).collect::<Result<_>>()?;
    let s = Sheet { rows, thick: a.number("thick", 0.02)?, detail: a.count("detail", 6)? };
    s.check().map_err(|e| ScriptError(format!("sheet: {e}")))?;
    Ok(s)
}

pub(crate) fn rows_text(s: &Sheet) -> String {
    let row = |r: &Vec<[f32; 3]>| format!("[{}]", r.iter().map(|p| list(p)).collect::<Vec<_>>().join(", "));
    format!("[{}]", s.rows.iter().map(row).collect::<Vec<_>>().join(", "))
}

fn one(v: Option<&Value>, what: &str) -> Result<f32> {
    match v {
        None => Ok(0.0),
        Some(Value::Num(n)) => Ok(*n as f32),
        Some(_) => fail(format!("{what} must be a number")),
    }
}

/// `N` numbers, or one that stands for all.
fn some<const N: usize>(v: Option<&Value>, what: &str, usual: Option<f32>) -> Result<[f32; N]> {
    let wrong = || ScriptError(format!("{what} must be a list of {N} numbers"));
    match (v, usual) {
        (None, Some(u)) => Ok([u; N]),
        (Some(Value::Num(n)), None) => Ok([*n as f32; N]),
        (Some(Value::List(l)), _) => {
            let all: Option<Vec<f32>> = l.iter().map(|v| if let Value::Num(n) = v { Some(*n as f32) } else { None }).collect();
            all.and_then(|l| l.try_into().ok()).ok_or_else(wrong)
        }
        _ => Err(wrong()),
    }
}

fn form(v: &Value) -> Result<Form> {
    let Value::List(v) = v else { return fail("a list is needed, such as [\"ball\", [0, 1, 0], 0.5]") };
    let Some(Value::Str(word)) = v.first() else { return fail("the first word is \"ball\", \"limb\", \"box\", \"tube\" or \"outline\"") };
    let (work, kind) = match word.split_once(' ') {
        Some(("cut", k)) => (FormWork::Cut, k),
        Some(("keep", k)) => (FormWork::Keep, k),
        _ => (FormWork::Add, word.as_str()),
    };
    let most = match kind {
        "box" => 6,
        "tube" => 4,
        _ => 5,
    };
    if v.len() > most {
        return fail(format!("{kind} has at most {} values after its name", most - 1));
    }
    let (kind, blend) = match kind {
        "ball" => {
            let (at, size) = (some(v.get(1), "the middle", None)?, some(v.get(2), "the size", None)?);
            (FormKind::Ball { at, size, turn: some(v.get(3), "the turn", Some(0.0))? }, one(v.get(4), "blend")?)
        }
        "limb" => {
            let (from, to) = (some(v.get(1), "the start", None)?, some(v.get(2), "the end", None)?);
            (FormKind::Limb { from, to, radius: some(v.get(3), "the thickness", None)? }, one(v.get(4), "blend")?)
        }
        "box" => {
            let (at, size) = (some(v.get(1), "the middle", None)?, some(v.get(2), "the size", None)?);
            let (turn, round) = (some(v.get(3), "the turn", Some(0.0))?, one(v.get(5), "round")?);
            (FormKind::Box { at, size, turn, round }, one(v.get(4), "blend")?)
        }
        "tube" => {
            let points: Vec<[f32; 3]> = places(v.get(1), "the points")?;
            let radii = match v.get(2) {
                Some(Value::Num(n)) => vec![*n as f32; points.len()],
                Some(Value::List(l)) => l.iter().map(|r| one(Some(r), "the thickness")).collect::<Result<_>>()?,
                _ => return fail("the thickness must be a number or a list with one for every point"),
            };
            (FormKind::Tube { points, radii }, one(v.get(3), "blend")?)
        }
        "outline" => {
            let points = places(v.get(1), "the points")?;
            let depth = some(v.get(2), "the depth", None)?;
            (FormKind::Outline { points, depth, grow: one(v.get(3), "grow")? }, one(v.get(4), "blend")?)
        }
        _ => return fail(format!("unknown form {word:?}{}", suggest(kind, KINDS.into_iter()))),
    };
    Ok(Form { kind, blend, work })
}

pub(crate) fn paint_text(s: &Sculpture) -> String {
    let row = |c: &Coat| format!("[{}, {}, {}]", list(&c.color), number(c.soft), forms_text(&c.forms));
    format!("[{}]", s.paint.iter().map(row).collect::<Vec<_>>().join(", "))
}

pub(crate) fn forms_text(forms: &[Form]) -> String {
    let row = |f: &Form| {
        let work = match f.work {
            FormWork::Add => "",
            FormWork::Cut => "cut ",
            FormWork::Keep => "keep ",
        };
        let b = number(f.blend);
        match &f.kind {
            FormKind::Ball { at, size, turn } => {
                format!("[\"{work}ball\", {}, {}, {}, {b}]", list(at), list(size), list(turn))
            }
            FormKind::Limb { from, to, radius } => {
                format!("[\"{work}limb\", {}, {}, {}, {b}]", list(from), list(to), list(radius))
            }
            FormKind::Box { at, size, turn, round } => {
                format!("[\"{work}box\", {}, {}, {}, {b}, {}]", list(at), list(size), list(turn), number(*round))
            }
            FormKind::Tube { points, radii } => {
                let points: Vec<String> = points.iter().map(|p| list(p)).collect();
                format!("[\"{work}tube\", [{}], {}, {b}]", points.join(", "), list(radii))
            }
            FormKind::Outline { points, depth, grow } => {
                let points: Vec<String> = points.iter().map(|p| list(p)).collect();
                format!("[\"{work}outline\", [{}], {}, {}, {b}]", points.join(", "), list(depth), number(*grow))
            }
        }
    };
    format!("[{}]", forms.iter().map(row).collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    use crate::run_killer_stage;

    #[test]
    fn sculptures_are_text() {
        let s = run_killer_stage(
            "studio.mesh(\"Arm\", shape = \"sculpture\", detail = 40, forms = [
                [\"limb\", [0, 0, 0], [0.6, -0.3, 0], [0.16, 0.12]],
                [\"ball\", [0.3, 0, 0], 0.2, [0, 0, -27], 0.08],
                [\"cut box\", [0.9, 0, 0], [0.1, 0.2, 0.3], [0, 45, 0], 0.01, 0.02],
                [\"keep ball\", [0.3, 0, 0], 2]],
                paint = [[[1, 0, 0], 0.02, [[\"outline\", [[0, 0], [1, 0], [1, 1]], [0, 2], 0.1]]],
                         [[1, 1, 0, 0.5], 0.1, [[\"tube\", [[0, 0, 0], [1, 0, 0], [1, 1, 0]], 0.1],
                                                [\"cut tube\", [[0, 0, 0], [1, 0, 0]], [0.1, 0.2], 0.01]]]])
            let more = []
            for i in range(4) { more = more + [[i, 0, sin(i)]] }
            studio.mesh(\"Cape\", shape = \"sheet\", rows = [more, [[0, 1, 0], [1, 1, 0], [2, 1, 0], [3, 1, 0]]], thick = 0.03, detail = 3)
            studio.object(\"Head\", shape = \"sculpture\", forms = [[\"ball\", [0, 0, 0], [1, 2, 1]]], color = \"green\")",
        )
        .unwrap();
        assert_eq!((s.sculptures.len(), s.sheets.len()), (2, 1));
        assert_eq!(s.sheets.values().next().unwrap().rows[0].len(), 4);
        assert_eq!(s.sculptures.values().next().unwrap().forms.len(), 4);
        let text = s.to_killer();
        let back = run_killer_stage(&text).unwrap();
        assert_eq!((&back, back.to_killer()), (&s, text));
    }

    #[test]
    fn the_sculpted_hero_is_a_film() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/watermelon_cape.killer");
        let s = run_killer_stage(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(s.sculptures.len() > 25 && s.sheets.len() == 1);
        assert!(s.sculptures.values().any(|s| s.paint.len() > 5));
        // He can move: arms, legs, boots, glove and the cape have weights.
        assert_eq!(s.rigs["Watermelon"].skins.len(), 14);
    }

    #[test]
    fn a_grid_of_bones_carries_a_sheet() {
        use killer_core::skeleton::Weights;
        let script = |grid: &str| {
            format!(
                "let hero = studio.group(\"Hero\")
                let cape = studio.object(\"Cape\", parent = hero, shape = \"sheet\", color = \"red\", detail = 4,
                    rows = [[[0, 1, 0], [1, 1, 0]], [[0, 0, 0], [1, 0, 0]]])
                rig \"Hero\" {{
                    root hero
                    bone \"A\", at = [0, 1, 0]
                    bone \"B\", at = [1, 1, 0]
                    bone \"C\", at = [0, 0, 0]
                    bone \"D\", at = [1, 0, 0]
                    weights cape, grid = {grid}
                }}"
            )
        };
        let s = run_killer_stage(&script("[[\"A\", \"B\"], [\"C\", \"D\"]]")).unwrap();
        let mesh = s.sheets.values().next().unwrap().mesh();
        let Weights::Stored(all) = &s.rigs["Hero"].skins.values().next().unwrap().weights else { panic!("not stored") };
        assert_eq!(all.len(), mesh.positions.len());
        for (v, uv) in all.iter().zip(&mesh.uvs) {
            assert!((v.weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
            // In a corner only its own bone counts.
            if uv.iter().all(|t| *t == 0.0 || *t == 1.0) {
                assert_eq!((v.bones[0], v.weights[0]), (uv[0] as u16 + 2 * uv[1] as u16, 1.0));
            }
        }
        let back = run_killer_stage(&s.to_killer()).unwrap();
        assert_eq!(back, s);
        for (grid, want) in [("[[\"A\", \"B\"]]", "2 rows or more"), ("[[\"A\", \"X\"], [\"C\", \"D\"]]", "X")] {
            let e = run_killer_stage(&script(grid)).unwrap_err().0;
            assert!(e.contains(want), "{e}");
        }
    }

    #[test]
    fn mistakes_in_sculptures_are_explained() {
        for (forms, want) in [
            ("", "forms = "),
            (", forms = []", "the first form must add"),
            (", forms = [[\"cut ball\", [0, 0, 0], 1]]", "the first form must add"),
            (", forms = [[\"bal\", [0, 0, 0], 1]]", "form 1: unknown form \"bal\", did you mean 'ball'?"),
            (", forms = [[\"ball\", [0, 0], 1]]", "form 1: the middle must be a list of 3 numbers"),
            (", forms = [[\"ball\", [0, 0, 0], 0]]", "form 1: sizes must be"),
            (", forms = [[\"ball\", [0, 0, 0], 1, [0, 0, 0], 0, 3]]", "at most 4 values"),
            (", forms = [[\"limb\", [0, 0, 0], [0, 1, 0], 1, \"x\"]]", "blend must be a number"),
            (", forms = [[\"tube\", [[0, 0, 0], [0, 1, 0]], [1, 1, 1]]]", "a tube needs"),
            (", forms = [[\"tube\", [1, 2], 1]]", "the points must be a list of 3 numbers"),
            (", forms = [[\"outline\", [[0, 0], [0, 1]], [0, 1]]]", "an outline needs 3 points"),
            (", forms = [[\"ball\", [0, 0, 0], 1]], paint = [[[1, 0], 0, []]]", "paint 1: the color"),
            (", forms = [[\"ball\", [0, 0, 0], 1]], paint = [[[1, 0, 0], 0, []]]", "paint 1: the first form"),
            (", forms = [3]", "form 1: a list is needed"),
            (", detail = 9000, forms = [[\"ball\", [0, 0, 0], 1]]", "detail must be"),
        ] {
            let e = run_killer_stage(&format!("\nstudio.mesh(\"m\", shape = \"sculpture\"{forms})")).unwrap_err().0;
            assert!(e.starts_with("line 2: ") && e.contains(want), "{forms}: {e}");
        }
    }
}
