//! Planning Engine P0 — Identity Card, clamp, gate, ledger.
//!
//! Sai's rule from the fruit-match thrash, made into software so
//! future K-Studios users get the discipline automatically:
//! `scale_clamp = [0.80, 1.30]`, `change_per_step <= 0.10`,
//! one lever per step, screenshot/gate before the next step, and a
//! ledger that remembers failed values so they are never repeated.
//!
//! Content (identity cards, plans) is authored in `.killer`;
//! this module is only the Rust mechanism that checks it.

/// Smallest allowed scale value in one authored step.
pub const SCALE_MIN: f32 = 0.80;
/// Largest allowed scale value in one authored step.
pub const SCALE_MAX: f32 = 1.30;
/// Largest change allowed in a single step.
pub const MAX_DELTA: f32 = 0.10;
/// Default pin tolerance (normalized hero space).
pub const PIN_TOLERANCE: f32 = 0.12;

/// One pin-to-pin reference point from an Identity Card.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub part: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub scale: f32,
}

/// Reference spec for one character: what makes it itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IdentityCard {
    pub character: String,
    pub must_haves: Vec<String>,
    pub must_nots: Vec<String>,
    pub pins: Vec<Pin>,
    /// P2 presence map: identity term -> node part that proves
    /// it exists in the built character (hero.identity_part).
    pub part_map: Vec<(String, String)>,
}

impl IdentityCard {
    pub fn new(character: &str) -> Self {
        Self { character: character.into(), ..Default::default() }
    }
    pub fn require(&mut self, item: &str) {
        if !self.must_haves.iter().any(|m| m == item) {
            self.must_haves.push(item.into());
        }
    }
    pub fn forbid(&mut self, item: &str) {
        if !self.must_nots.iter().any(|m| m == item) {
            self.must_nots.push(item.into());
        }
    }
    /// Add/replace a pin. One authoritative source per part:
    /// re-pinning the same part replaces it, never duplicates.
    pub fn pin(&mut self, part: &str, x: f32, y: f32, z: f32, scale: f32) {
        let pin = Pin { part: part.into(), x, y, z, scale };
        if let Some(old) = self.pins.iter_mut().find(|p| p.part == part) {
            *old = pin;
        } else {
            self.pins.push(pin);
        }
    }
    /// Map an identity term to the part that proves it.
    /// Re-mapping replaces, never duplicates.
    pub fn identity_part(&mut self, term: &str, part: &str) {
        if let Some(old) = self.part_map.iter_mut().find(|(t, _)| t == term) {
            old.1 = part.into();
        } else {
            self.part_map.push((term.into(), part.into()));
        }
    }
    pub fn part_for(&self, term: &str) -> Option<&str> {
        self.part_map.iter().find(|(t, _)| t == term).map(|(_, p)| p.as_str())
    }
    pub fn pin_for(&self, part: &str) -> Option<&Pin> {
        self.pins.iter().find(|p| p.part == part)
    }
}

/// Is a scale inside the clamp?
pub fn scale_in_clamp(value: f32) -> bool {
    (SCALE_MIN..=SCALE_MAX).contains(&value)
}

/// Clamp a scale into [SCALE_MIN, SCALE_MAX].
pub fn clamp_scale(value: f32) -> f32 {
    value.clamp(SCALE_MIN, SCALE_MAX)
}

/// Is one step's change within the per-step delta?
pub fn delta_ok(old: f32, new: f32) -> bool {
    (new - old).abs() <= MAX_DELTA + 1e-6
}

/// Apply one step toward a target: move at most MAX_DELTA, and
/// land inside the clamp. This is the anti-thrash move — a big
/// correction becomes several small, gated steps instead of one
/// overshoot that breaks the next part.
pub fn apply_step(old: f32, target: f32) -> f32 {
    let stepped = old + (target - old).clamp(-MAX_DELTA, MAX_DELTA);
    clamp_scale(stepped)
}

/// Half-strength correction (default when the user has not given
/// exact values): halfway from current toward suggested, then
/// still bounded by the per-step delta and clamp.
pub fn half_step(old: f32, suggested: f32) -> f32 {
    apply_step(old, old + (suggested - old) * 0.5)
}

/// One ordered plan step: one lever, one gate.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanStep {
    pub name: String,
    pub lever: String,
    pub gate: String,
    pub max_delta: f32,
}

/// An ordered plan for one goal (character pass, episode, poster).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub goal: String,
    pub steps: Vec<PlanStep>,
}

impl Plan {
    pub fn new(goal: &str) -> Self {
        Self { goal: goal.into(), steps: Vec::new() }
    }
    /// Append a step. Duplicate step names are a planner error
    /// (one authoritative step per lever), as is a max_delta
    /// above the global per-step cap.
    pub fn step(&mut self, name: &str, lever: &str, gate: &str, max_delta: f32)
        -> Result<(), String>
    {
        if self.steps.iter().any(|s| s.name == name) {
            return Err(format!("plan '{}': duplicate step '{name}'", self.goal));
        }
        if max_delta <= 0.0 || max_delta > MAX_DELTA + 1e-6 {
            return Err(format!(
                "plan '{}': step '{name}' max_delta {max_delta} outside (0, {MAX_DELTA}]",
                self.goal));
        }
        self.steps.push(PlanStep {
            name: name.into(), lever: lever.into(),
            gate: gate.into(), max_delta,
        });
        Ok(())
    }
    pub fn step_names(&self) -> Vec<&str> {
        self.steps.iter().map(|s| s.name.as_str()).collect()
    }
}

/// Outcome of a quality gate. `reasons` is empty iff passed.
#[derive(Clone, Debug, PartialEq)]
pub struct GateResult {
    pub passed: bool,
    pub reasons: Vec<String>,
}

impl GateResult {
    pub fn pass() -> Self { Self { passed: true, reasons: Vec::new() } }
    pub fn summary(&self) -> String {
        if self.passed { "GATE PASS".into() }
        else { format!("GATE FAIL: {}", self.reasons.join("; ")) }
    }
}

/// Identity + pin + regression gate (P0 form).
///
/// - every must-have must be present, every must-not absent;
/// - measured pins must sit within PIN_TOLERANCE of the card;
/// - regression: a score below the previous best fails, so a
///   backwards pass can never ship (match17 rule). The user's
///   score is final; the gate never raises it.
pub fn evaluate_gate(
    card: &IdentityCard,
    present: &[&str],
    measured: &[Pin],
    score: f32,
    previous_best: f32,
) -> GateResult {
    let mut reasons = Vec::new();
    for need in &card.must_haves {
        if !present.iter().any(|p| p == need) {
            reasons.push(format!("identity missing '{need}'"));
        }
    }
    for banned in &card.must_nots {
        if present.iter().any(|p| p == banned) {
            reasons.push(format!("identity forbidden '{banned}' present"));
        }
    }
    for pin in &card.pins {
        match measured.iter().find(|m| m.part == pin.part) {
            None => reasons.push(format!("pin '{}' not measured", pin.part)),
            Some(m) => {
                let d = ((m.x - pin.x).powi(2) + (m.y - pin.y).powi(2)
                    + (m.z - pin.z).powi(2)).sqrt();
                if d > PIN_TOLERANCE {
                    reasons.push(format!(
                        "pin '{}' off by {d:.2} (tolerance {PIN_TOLERANCE})",
                        pin.part));
                }
                if !scale_in_clamp(m.scale) {
                    reasons.push(format!(
                        "pin '{}' scale {} outside clamp [{SCALE_MIN}, {SCALE_MAX}]",
                        pin.part, m.scale));
                }
            }
        }
    }
    if score < previous_best {
        reasons.push(format!(
            "regression: score {score} below previous best {previous_best} — reject + rollback"));
    }
    GateResult { passed: reasons.is_empty(), reasons }
}

/// P1 compare-sheet report: identity coverage + pin drift in
/// one number the compare gate can reject on. Coverage is the
/// share of must-haves present (forbidden present counts
/// against it); pin_score falls with mean drift.
#[derive(Clone, Debug, PartialEq)]
pub struct CompareReport {
    pub coverage: f32,
    pub pin_drift_max: f32,
    pub pin_score: f32,
    pub identity_score: f32,
    pub passed: bool,
    pub reasons: Vec<String>,
}
impl CompareReport {
    pub fn summary(&self) -> String {
        format!("COMPARE {} coverage {:.2} pin_drift {:.2} identity {:.2}{}",
            if self.passed {"PASS"} else {"FAIL"}, self.coverage,
            self.pin_drift_max, self.identity_score,
            if self.reasons.is_empty() { String::new() }
            else { format!(": {}", self.reasons.join("; ")) })
    }
}
/// Compare gate (P1): evaluate_gate plus coverage floor, so a
/// render missing identity parts fails even at a good score.
pub fn compare_gate(card:&IdentityCard, present:&[&str], measured:&[Pin],
    score:f32, previous_best:f32, min_coverage:f32) -> CompareReport {
    let base = evaluate_gate(card, present, measured, score, previous_best);
    let mut reasons = base.reasons;
    let have = card.must_haves.iter().filter(|n| present.iter().any(|p| p==*n)).count();
    let banned = card.must_nots.iter().filter(|n| present.iter().any(|p| p==*n)).count();
    let denom = (card.must_haves.len()+card.must_nots.len()).max(1) as f32;
    let coverage = ((have as f32 + (card.must_nots.len()-banned) as f32)/denom).clamp(0.0,1.0);
    if coverage < min_coverage {
        reasons.push(format!("coverage {coverage:.2} below floor {min_coverage:.2}"));
    }
    let mut drift_max=0.0f32; let mut drift_sum=0.0f32; let mut n=0usize;
    for pin in &card.pins {
        if let Some(m)=measured.iter().find(|m| m.part==pin.part) {
            let d=((m.x-pin.x).powi(2)+(m.y-pin.y).powi(2)+(m.z-pin.z).powi(2)).sqrt();
            drift_max=drift_max.max(d); drift_sum+=d; n+=1;
        }
    }
    let mean = if n>0 { drift_sum/n as f32 } else { 1.0 };
    let pin_score = (1.0-mean/PIN_TOLERANCE).clamp(0.0,1.0);
    let identity_score = (coverage*0.6+pin_score*0.4).clamp(0.0,1.0);
    CompareReport{ coverage, pin_drift_max:drift_max, pin_score,
        identity_score, passed: reasons.is_empty(), reasons }
}

/// P2 presence check: which identity terms are actually
/// proven by built parts. A term is present when its mapped
/// part (hero.identity_part) exists among mesh part names;
/// unmapped terms fall back to a normalized name match
/// (crown_leaf ~ CrownLeaf0). Authored must-haves alone no
/// longer count as present (that was the P1 self-check).
pub fn present_terms<'a>(card: &'a IdentityCard,
                         mesh_parts: &[String]) -> Vec<&'a str> {
    let norm = |s: &str| s.to_lowercase().replace('_', "");
    card.must_haves.iter().filter(|term| {
        if let Some(part) = card.part_for(term) {
            return mesh_parts.iter().any(|n| n == part);
        }
        let t = norm(term);
        mesh_parts.iter().any(|n| norm(n).contains(&t))
    }).map(|s| s.as_str()).collect()
}

/// P2 regression rollback decision: a score below the ledger
/// best rejects the pass and rolls back to the best recorded
/// step; equal/better ships. Returns (ship, reason).
pub fn rollback_decision(score: f32, previous_best: f32)
    -> (bool, String) {
    if previous_best > 0.0 && score < previous_best {
        (false, format!(
            "ROLLBACK score {score:.2} below best {previous_best:.2}"))
    } else {
        (true, format!("SHIP score {score:.2} best {previous_best:.2}"))
    }
}

/// One recorded step in the ledger.
#[derive(Clone, Debug, PartialEq)]
pub struct LedgerEntry {
    pub character: String,
    pub step: String,
    pub field: String,
    pub old: f32,
    pub new: f32,
    pub verdict: String,
    pub score: f32,
}

/// Memory of every step: values, verdicts, scores. Failed values
/// are remembered so the planner never repeats a known-bad move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ledger {
    pub entries: Vec<LedgerEntry>,
}

impl Ledger {
    pub fn record(&mut self, entry: LedgerEntry) {
        self.entries.push(entry);
    }
    /// Was this exact field=value already tried and judged bad?
    pub fn was_failed(&self, character: &str, field: &str, value: f32) -> bool {
        self.entries.iter().any(|e| {
            e.character == character && e.field == field
                && (e.new - value).abs() < 1e-6
                && (e.verdict == "fail" || e.verdict == "bad" || e.verdict == "reject")
        })
    }
    /// Best recorded score for a character (0 if none).
    pub fn best_score(&self, character: &str) -> f32 {
        self.entries.iter().filter(|e| e.character == character)
            .map(|e| e.score).fold(0.0, f32::max)
    }
    /// Best recorded entry for a character (rollback target).
    pub fn best_entry(&self, character: &str) -> Option<&LedgerEntry> {
        self.entries.iter().filter(|e| e.character == character)
            .max_by(|a, b| a.score.partial_cmp(&b.score)
                    .unwrap_or(std::cmp::Ordering::Equal))
    }
    /// Plain-text ledger, one line per entry (diff-friendly).
    pub fn to_text(&self) -> String {
        let mut out = String::from("# K-Studios Planning Ledger\n");
        for e in &self.entries {
            out.push_str(&format!(
                "{} | {} | {} | {:.3} -> {:.3} | {} | score {:.2}\n",
                e.character, e.step, e.field, e.old, e.new, e.verdict, e.score));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn banana_card() -> IdentityCard {
        let mut c = IdentityCard::new("BananaNinja");
        c.require("ninja_gi");
        c.require("black_pant");
        c.require("headband_tails");
        c.forbid("tongue_out");
        c.pin("Tip", 0.18, 0.92, 0.0, 0.92);
        c.pin("Headband", 0.0, 0.62, -0.06, 0.92);
        c
    }

    #[test]
    fn clamp_bounds_scales() {
        assert!(scale_in_clamp(0.80) && scale_in_clamp(1.30));
        assert!(!scale_in_clamp(0.40) && !scale_in_clamp(1.45));
        assert_eq!(clamp_scale(0.40), SCALE_MIN);
        assert_eq!(clamp_scale(1.45), SCALE_MAX);
    }

    #[test]
    fn step_moves_at_most_delta() {
        // The grapes-hand lesson: 0.72 asked, 0.40 shipped, broke.
        // One step from 1.0 toward 0.40 lands at 0.90, not 0.40.
        assert!((apply_step(1.0, 0.40) - 0.90).abs() < 1e-6);
        assert!((apply_step(1.0, 1.45) - 1.10).abs() < 1e-6);
        assert!(delta_ok(1.0, 1.10) && !delta_ok(1.0, 1.45));
        // Half-strength default, still delta-bounded.
        assert!((half_step(1.0, 1.16) - 1.08).abs() < 1e-6);
        assert!((half_step(1.0, 1.60) - 1.10).abs() < 1e-6);
    }

    #[test]
    fn identity_card_pins_replace_not_duplicate() {
        let mut c = banana_card();
        c.pin("Tip", 0.20, 0.90, 0.0, 0.90);
        assert_eq!(c.pins.len(), 2);
        assert_eq!(c.pin_for("Tip").unwrap().x, 0.20);
        c.require("ninja_gi");
        assert_eq!(c.must_haves.len(), 3);
    }

    #[test]
    fn plan_rejects_duplicate_and_big_delta() {
        let mut p = Plan::new("banana_identity_lock");
        p.step("body", "shape", "compare", 0.10).unwrap();
        p.step("face", "expression", "identity", 0.10).unwrap();
        assert!(p.step("body", "shape", "compare", 0.10).is_err());
        assert!(p.step("limbs", "pose", "compare", 0.25).is_err());
        assert_eq!(p.step_names(), vec!["body", "face"]);
    }

    #[test]
    fn gate_passes_good_and_rejects_regression() {
        let card = banana_card();
        let measured = card.pins.clone();
        let good = evaluate_gate(&card,
            &["ninja_gi", "black_pant", "headband_tails"],
            &measured, 0.80, 0.78);
        assert!(good.passed, "{}", good.summary());
        // Backwards pass (match17) must fail even if identity ok.
        let back = evaluate_gate(&card,
            &["ninja_gi", "black_pant", "headband_tails"],
            &measured, 0.72, 0.80);
        assert!(!back.passed);
        assert!(back.reasons.iter().any(|r| r.contains("regression")));
        // Missing must-have + forbidden present + pin drift.
        let mut drifted = measured.clone();
        drifted[0].y = 0.40;
        let bad = evaluate_gate(&card,
            &["ninja_gi", "tongue_out"], &drifted, 0.80, 0.78);
        assert!(!bad.passed && bad.reasons.len() >= 3);
    }

    #[test]
    fn ledger_remembers_failed_values() {
        let mut l = Ledger::default();
        l.record(LedgerEntry {
            character: "GrapesHero".into(), step: "hands".into(),
            field: "hand.scale".into(), old: 1.0, new: 0.40,
            verdict: "bad".into(), score: 0.60,
        });
        l.record(LedgerEntry {
            character: "GrapesHero".into(), step: "hands".into(),
            field: "hand.scale".into(), old: 0.40, new: 0.95,
            verdict: "pass".into(), score: 0.80,
        });
        assert!(l.was_failed("GrapesHero", "hand.scale", 0.40));
        assert!(!l.was_failed("GrapesHero", "hand.scale", 0.95));
        assert_eq!(l.best_score("GrapesHero"), 0.80);
        assert!(l.to_text().contains("hand.scale"));
    }
    #[test]
    fn compare_gate_coverage_floor_and_drift() {
        let card = banana_card();
        let good = compare_gate(&card,
            &["ninja_gi","black_pant","headband_tails"],
            &card.pins, 0.80, 0.78, 0.90);
        assert!(good.passed && good.coverage==1.0, "{}", good.summary());
        assert!(good.identity_score > 0.95);
        // Missing identity parts fail coverage even at high score.
        let thin = compare_gate(&card, &["ninja_gi"],
            &card.pins, 0.95, 0.78, 0.90);
        assert!(!thin.passed && thin.coverage < 0.90);
        // Drifted pins lower pin_score and fail.
        let mut drifted = card.pins.clone(); drifted[0].y -= 0.30;
        let drift = compare_gate(&card,
            &["ninja_gi","black_pant","headband_tails"],
            &drifted, 0.80, 0.78, 0.90);
        assert!(!drift.passed && drift.pin_drift_max > PIN_TOLERANCE);
    }

    #[test]
    fn p2_presence_needs_built_parts_and_rollback() {
        let mut card = banana_card();
        card.identity_part("ninja_gi", "GiPanel");
        card.identity_part("black_pant", "LeftLegMesh");
        // Authored card alone proves nothing now.
        assert!(present_terms(&card, &[]).is_empty());
        let parts = vec!["GiPanel".to_string(), "LeftLegMesh".to_string(),
                         "HeadbandTail0".to_string()];
        let present = present_terms(&card, &parts);
        assert!(present.contains(&"ninja_gi"));
        assert!(present.contains(&"black_pant"));
        // headband_tails unmapped: normalized match fails vs
        // HeadbandTail0 (tails != tail0) — honest, map it.
        assert!(!present.contains(&"headband_tails"));
        card.identity_part("headband_tails", "HeadbandTail0");
        assert_eq!(present_terms(&card, &parts).len(), 3);
        // Rollback: below best rejects, equal ships.
        assert!(!rollback_decision(0.72, 0.80).0);
        assert!(rollback_decision(0.80, 0.80).0);
        assert!(rollback_decision(0.65, 0.0).0);
    }
}
