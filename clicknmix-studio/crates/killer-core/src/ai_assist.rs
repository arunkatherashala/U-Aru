//! K Studios AI Assistant connect, phase 1 (missing-6 build).
//!
//! The safe bridge between an AI (Luna / Kore Brain) and the
//! studio: the AI emits STRUCTURED instructions, never free code.
//! Every instruction is parsed against an allowlist, range-checked,
//! and only then turned into a Killer script the studio runs.
//! Unknown or dangerous instructions are rejected with a reason —
//! the "teach AI when NOT to click" lesson, applied to our studio.

#[derive(Clone, Debug, PartialEq)]
pub enum Instruction {
    CreateCharacter { name: String, kind: String },
    SetExpression { character: String, expression: String },
    PlayClip { character: String, clip: String, seconds: f32 },
    Camera { angle_deg: f32, radius: f32 },
    Lens { mm: f32 },
    AddVfx { preset: String, seconds: f32 },
    Sculpt { brush: String, strength: f32 },
    Model { operation: String },
    Hair { strands: usize, length: f32 },
    Composite { look: String },
    Render { file: String, seconds: f32 },
}

pub const CHARACTER_KINDS: [&str; 8] = ["apple_king", "dark_king", "watermelon",
    "banana", "strawberry", "grapes", "mango_bear", "orange"];
pub const EXPRESSIONS_OK: [&str; 10] = ["happy", "determined", "surprised",
    "laugh", "sad", "angry", "shocked", "smirk", "battle", "neutral"];
pub const VFX_OK: [&str; 6] = ["solar_sword", "void_portal", "lightning",
    "energy_shield", "shockwave", "energy_beam"];
pub const MODEL_OPS: [&str; 7] = ["extrude", "bevel", "boolean_union",
    "boolean_difference", "mirror", "array", "subdivide"];
pub const LOOKS: [&str; 3] = ["film", "bright_kids", "dark_cinematic"];

fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Parse one structured instruction line: `verb key=value ...`.
/// This is the only format the AI may use — no code, no shell.
pub fn parse_instruction(line: &str) -> Result<Instruction, String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Err("empty instruction".into());
    }
    // Hard reject anything that smells like code execution.
    for bad in [";", "&&", "|", "$(", "`", "import", "exec", "system", ".."] {
        if line.contains(bad) {
            return Err(format!("rejected: contains '{bad}' — structured instructions only"));
        }
    }
    let mut parts = line.split_whitespace();
    let verb = parts.next().unwrap_or("");
    let mut kv = std::collections::HashMap::new();
    for part in parts {
        let (k, v) = part.split_once('=')
            .ok_or(format!("expected key=value, got '{part}'"))?;
        kv.insert(k.to_string(), v.to_string());
    }
    let get = |k: &str| kv.get(k).cloned().ok_or(format!("{verb}: missing {k}="));
    let num = |k: &str| -> Result<f32, String> {
        get(k)?.parse::<f32>().map_err(|_| format!("{verb}: {k} must be a number"))
    };
    let inst = match verb {
        "create_character" => Instruction::CreateCharacter {
            name: get("name")?, kind: get("kind")? },
        "set_expression" => Instruction::SetExpression {
            character: get("character")?, expression: get("expression")? },
        "play_clip" => Instruction::PlayClip {
            character: get("character")?, clip: get("clip")?, seconds: num("seconds")? },
        "camera" => Instruction::Camera { angle_deg: num("angle")?, radius: num("radius")? },
        "lens" => Instruction::Lens { mm: num("mm")? },
        "add_vfx" => Instruction::AddVfx { preset: get("preset")?, seconds: num("seconds")? },
        "sculpt" => Instruction::Sculpt { brush: get("brush")?, strength: num("strength")? },
        "model" => Instruction::Model { operation: get("operation")? },
        "hair" => Instruction::Hair {
            strands: get("strands")?.parse().map_err(|_| "hair: strands must be a count")?,
            length: num("length")? },
        "composite" => Instruction::Composite { look: get("look")? },
        "render" => Instruction::Render { file: get("file")?, seconds: num("seconds")? },
        other => return Err(format!("unknown instruction '{other}' — not in allowlist")),
    };
    validate(&inst)?;
    Ok(inst)
}

/// Range + allowlist validation. The AI proposes, the studio disposes.
pub fn validate(inst: &Instruction) -> Result<(), String> {
    match inst {
        Instruction::CreateCharacter { name, kind } => {
            if !valid_name(name) { return Err(format!("bad character name '{name}'")); }
            if !CHARACTER_KINDS.contains(&kind.as_str()) {
                return Err(format!("unknown character kind '{kind}'"));
            }
        }
        Instruction::SetExpression { character, expression } => {
            if !valid_name(character) { return Err("bad character name".into()); }
            if !EXPRESSIONS_OK.contains(&expression.as_str()) {
                return Err(format!("unknown expression '{expression}'"));
            }
        }
        Instruction::PlayClip { character, clip, seconds } => {
            if !valid_name(character) || !valid_name(clip) {
                return Err("bad character/clip name".into());
            }
            if !(0.1..=30.0).contains(seconds) {
                return Err("clip seconds must be 0.1..30".into());
            }
        }
        Instruction::Camera { angle_deg, radius } => {
            if !(-360.0..=360.0).contains(angle_deg) || !(1.0..=50.0).contains(radius) {
                return Err("camera angle/radius out of range".into());
            }
        }
        Instruction::Lens { mm } => {
            if ![24.0, 35.0, 50.0, 85.0].contains(mm) {
                return Err("lens must be 24/35/50/85mm".into());
            }
        }
        Instruction::AddVfx { preset, seconds } => {
            if !VFX_OK.contains(&preset.as_str()) {
                return Err(format!("unknown vfx preset '{preset}'"));
            }
            if !(0.1..=30.0).contains(seconds) { return Err("vfx seconds 0.1..30".into()); }
        }
        Instruction::Sculpt { brush, strength } => {
            crate::sculpting::Brush::from_name(brush)?;
            if !(-1.0..=1.0).contains(strength) { return Err("strength -1..1".into()); }
        }
        Instruction::Model { operation } => {
            if !MODEL_OPS.contains(&operation.as_str()) {
                return Err(format!("unknown model operation '{operation}'"));
            }
        }
        Instruction::Hair { strands, length } => {
            if *strands == 0 || *strands > 5000 { return Err("strands 1..5000".into()); }
            if !(0.05..=3.0).contains(length) { return Err("hair length 0.05..3".into()); }
        }
        Instruction::Composite { look } => {
            if !LOOKS.contains(&look.as_str()) {
                return Err(format!("unknown look '{look}'"));
            }
        }
        Instruction::Render { file, seconds } => {
            if !valid_name(file) { return Err("bad render file name".into()); }
            if !(0.1..=120.0).contains(seconds) { return Err("render seconds 0.1..120".into()); }
        }
    }
    Ok(())
}

/// A whole AI plan: parse + validate every line, or reject the
/// plan with the first bad line (nothing half-executes).
pub fn parse_plan(text: &str) -> Result<Vec<Instruction>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.trim().starts_with('#') { continue; }
        out.push(parse_instruction(line)
            .map_err(|e| format!("line {}: {e}", i + 1))?);
    }
    if out.is_empty() { return Err("empty plan".into()); }
    Ok(out)
}

/// Turn a validated plan into a Killer script (Killer-first: the
/// AI's plan becomes Sai's language, readable and editable).
pub fn plan_to_killer(plan: &[Instruction]) -> String {
    let mut s = String::from("# Generated by K Studios AI Assistant (validated plan)\n");
    for inst in plan {
        match inst {
            Instruction::CreateCharacter { name, kind } =>
                s += &format!("studio.character(\"{name}\") # kind={kind}\n"),
            Instruction::SetExpression { character, expression } =>
                s += &format!("hero.expression(\"{expression}\") # {character}\n"),
            Instruction::PlayClip { character, clip, seconds } =>
                s += &format!("studio.play({character}, \"{clip}\", {seconds})\n"),
            Instruction::Camera { angle_deg, radius } =>
                s += &format!("studio.camera({angle_deg}, {radius})\n"),
            Instruction::Lens { mm } => s += &format!("studio.lens({mm})\n"),
            Instruction::AddVfx { preset, seconds } =>
                s += &format!("studio.vfx(\"{preset}\", {seconds})\n"),
            Instruction::Sculpt { brush, strength } =>
                s += &format!("# sculpt brush={brush} strength={strength} (studio.sculpt native: phase 2)\n"),
            Instruction::Model { operation } =>
                s += &format!("# model operation={operation} (studio.model native: phase 2)\n"),
            Instruction::Hair { strands, length } =>
                s += &format!("# hair strands={strands} length={length} (hero.hair native: phase 2)\n"),
            Instruction::Composite { look } => {
                // Map look -> existing studio.composite(bloom, glare,
                // fog, grain, temperature, saturation) native.
                let params = match look.as_str() {
                    "bright_kids" => "0.25, 0.05, 0.0, 0.0, 0.05, 1.2",
                    "dark_cinematic" => "0.42, 0.22, 0.32, 0.22, 0.12, 1.06",
                    _ => "0.35, 0.12, 0.1, 0.1, 0.0, 1.1",
                };
                s += &format!("studio.composite({params}) # look={look}\n");
            }
            Instruction::Render { file, seconds } =>
                s += &format!("studio.render_movie(\"{file}\", {seconds})\n"),
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_plan_becomes_killer() {
        let plan = parse_plan(
            "# Fruit Wars shot\n\
             create_character name=apple kind=apple_king\n\
             set_expression character=apple expression=battle\n\
             camera angle=30 radius=8\n\
             lens mm=50\n\
             add_vfx preset=solar_sword seconds=2\n\
             play_clip character=apple clip=skyfall_strike seconds=2.5\n\
             composite look=dark_cinematic\n\
             render file=fruit_wars_shot seconds=10\n").unwrap();
        assert_eq!(plan.len(), 8);
        let killer = plan_to_killer(&plan);
        assert!(killer.contains("studio.character(\"apple\")"));
        assert!(killer.contains("studio.lens(50)"));
        assert!(killer.contains("studio.render_movie"));
    }

    #[test]
    fn dangerous_and_unknown_rejected() {
        for bad in [
            "exec cmd=rm",                       // not in allowlist
            "render file=x;rm seconds=1",        // code smell
            "create_character name=a kind=superman", // unknown kind
            "lens mm=12",                        // unsupported lens
            "camera angle=999 radius=8",         // out of range
            "hair strands=99999 length=1",       // too many
            "sculpt brush=laser strength=0.5",   // unknown brush
            "play_clip character=a clip=x seconds=999",
            "render file=../secret seconds=1",
        ] {
            assert!(parse_instruction(bad).is_err(), "should reject: {bad}");
        }
        // One bad line rejects the whole plan (no half-execution).
        assert!(parse_plan("lens mm=50\nexec cmd=x").is_err());
        assert!(parse_plan("").is_err());
    }
}
