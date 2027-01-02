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
    /// P2 measured presence: identity term -> built part name
    /// that proves it (e.g. "diamond_skin" -> "Body"). A term
    /// with no mapping is NOT present in a measured gate — the
    /// card cannot vouch for itself.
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
    pub fn pin_for(&self, part: &str) -> Option<&Pin> {
        self.pins.iter().find(|p| p.part == part)
    }
    /// Map an identity term to the built part that proves it
    /// (Killer: `hero.identity_part("diamond_skin", "Body")`).
    /// Also registers the term as a must-have. Re-mapping a
    /// term replaces its part, never duplicates.
    pub fn identity_part(&mut self, term: &str, part: &str) {
        self.require(term);
        if let Some(old) = self.part_map.iter_mut().find(|(t, _)| t == term) {
            old.1 = part.into();
        } else {
            self.part_map.push((term.into(), part.into()));
        }
    }
}

/// P2 measured presence: identity terms proven by built parts.
/// Only terms mapped via [`IdentityCard::identity_part`] whose
/// part actually exists in `parts` (visible mesh part names)
/// count as present. Unmapped must-haves are absent here even
/// if authored — that is the point of measuring instead of
/// trusting the card. Forbidden terms mapped to a built part
/// are reported present too, so the gate can flag them.
pub fn present_terms<'a>(card: &'a IdentityCard, parts: &[String]) -> Vec<&'a str> {
    let mut present: Vec<&str> = Vec::new();
    for (term, part) in &card.part_map {
        if parts.iter().any(|p| p == part) && !present.contains(&term.as_str()) {
            present.push(term.as_str());
        }
    }
    present
}

/// Ship/rollback decision against the ledger best (match17
/// rule): a score below the previous best never ships. With no
/// recorded best (`best <= 0`) the first scored pass ships.
pub fn rollback_decision(score: f32, best: f32) -> (bool, String) {
    if best <= 0.0 {
        (true, format!("SHIP score {score:.2} (no previous best)"))
    } else if score >= best {
        (true, format!("SHIP score {score:.2} >= best {best:.2}"))
    } else {
        (false, format!("ROLLBACK score {score:.2} below best {best:.2}"))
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
    /// Highest-scoring entry for a character — the rollback
    /// target ("roll back to sculpt torso.bulge=0.88").
    pub fn best_entry(&self, character: &str) -> Option<&LedgerEntry> {
        self.entries.iter().filter(|e| e.character == character)
            .max_by(|a, b| a.score.partial_cmp(&b.score)
                .unwrap_or(std::cmp::Ordering::Equal))
    }
    /// Best recorded score for a character (0 if none).
    pub fn best_score(&self, character: &str) -> f32 {
        self.entries.iter().filter(|e| e.character == character)
            .map(|e| e.score).fold(0.0, f32::max)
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


/// P3: one visual check written BEFORE the build starts.
/// `weight` is its share of the scorecard (relative, need not
/// sum to 1); `target` is what the reference demands.
#[derive(Clone, Debug, PartialEq)]
pub struct VisualCheck {
    pub name: String,
    pub target: String,
    pub weight: f32,
}

/// P3 pre-build character plan: reference target, proportions
/// and visual checks are written before any part is built, so
/// the render is judged against a plan made in advance — not
/// against excuses invented after seeing it. Content is
/// authored in `.killer` (studio.character_plan); this is only
/// the mechanism that validates and scores it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterPlan {
    pub character: String,
    pub reference: String,
    pub proportions: Vec<(String, String)>,
    pub checks: Vec<VisualCheck>,
    pub locked: Vec<String>,
}

impl CharacterPlan {
    pub fn new(character: &str, reference: &str) -> Self {
        Self { character: character.into(), reference: reference.into(),
               ..Default::default() }
    }
    /// One proportion target (re-declaring replaces, one source).
    pub fn proportion(&mut self, name: &str, target: &str) {
        if let Some(old) = self.proportions.iter_mut().find(|(n, _)| n == name) {
            old.1 = target.into();
        } else {
            self.proportions.push((name.into(), target.into()));
        }
    }
    /// One visual check. Duplicate names replace; weight must
    /// be positive so no check can silently count for nothing.
    pub fn check(&mut self, name: &str, target: &str, weight: f32)
        -> Result<(), String>
    {
        if weight <= 0.0 {
            return Err(format!(
                "character plan '{}': check '{name}' weight {weight} must be > 0",
                self.character));
        }
        let c = VisualCheck { name: name.into(), target: target.into(), weight };
        if let Some(old) = self.checks.iter_mut().find(|c| c.name == name) {
            *old = c;
        } else {
            self.checks.push(c);
        }
        Ok(())
    }
    pub fn lock(&mut self, item: &str) {
        if !self.locked.iter().any(|l| l == item) {
            self.locked.push(item.into());
        }
    }
    /// A plan is buildable only when it names its reference,
    /// at least one proportion and at least three visual
    /// checks — a one-check plan is a rubber stamp.
    pub fn validate(&self) -> Result<(), String> {
        if self.reference.trim().is_empty() {
            return Err(format!(
                "character plan '{}': no reference target written", self.character));
        }
        if self.proportions.is_empty() {
            return Err(format!(
                "character plan '{}': no proportions written", self.character));
        }
        if self.checks.len() < 3 {
            return Err(format!(
                "character plan '{}': {} visual checks, need at least 3",
                self.character, self.checks.len()));
        }
        Ok(())
    }
    /// The written plan, diff-friendly markdown.
    pub fn to_text(&self) -> String {
        let mut out = format!("# Character Plan: {}\n\nReference: {}\n\n## Proportions\n",
            self.character, self.reference);
        for (n, t) in &self.proportions {
            out.push_str(&format!("- {n}: {t}\n"));
        }
        out.push_str("\n## Visual checks (scored after render)\n");
        for c in &self.checks {
            out.push_str(&format!("- {} (weight {:.2}): {}\n", c.name, c.weight, c.target));
        }
        if !self.locked.is_empty() {
            out.push_str(&format!("\nLocked (do not touch): {}\n", self.locked.join(", ")));
        }
        out
    }
    /// Score a render against this plan. Every check must be
    /// scored 0..=1; unknown or missing checks are an error,
    /// never silently dropped (that would inflate the score).
    pub fn score(&self, scores: &[(&str, f32)]) -> Result<Scorecard, String> {
        self.validate()?;
        for (name, _) in scores {
            if !self.checks.iter().any(|c| c.name == *name) {
                return Err(format!(
                    "scorecard '{}': unknown check '{name}' (not in plan)",
                    self.character));
            }
        }
        let mut rows = Vec::new();
        let (mut weighted, mut total_w) = (0.0f32, 0.0f32);
        for c in &self.checks {
            let s = scores.iter().find(|(n, _)| *n == c.name)
                .map(|(_, s)| *s)
                .ok_or_else(|| format!(
                    "scorecard '{}': check '{}' not scored", self.character, c.name))?;
            if !(0.0..=1.0).contains(&s) {
                return Err(format!(
                    "scorecard '{}': check '{}' score {s} outside 0..=1",
                    self.character, c.name));
            }
            weighted += s * c.weight;
            total_w += c.weight;
            rows.push(ScoreRow { name: c.name.clone(), target: c.target.clone(),
                                 score: s, weight: c.weight });
        }
        let overall = if total_w > 0.0 { weighted / total_w } else { 0.0 };
        // Exactly one biggest next fix: largest weighted gap.
        let biggest = rows.iter()
            .max_by(|a, b| (a.weight * (1.0 - a.score))
                .partial_cmp(&(b.weight * (1.0 - b.score)))
                .unwrap_or(std::cmp::Ordering::Equal))
            .map(|r| r.name.clone()).unwrap_or_default();
        Ok(Scorecard { character: self.character.clone(),
                       reference: self.reference.clone(),
                       rows, overall, biggest_fix: biggest })
    }
}

/// One scored check on a scorecard.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoreRow {
    pub name: String,
    pub target: String,
    pub score: f32,
    pub weight: f32,
}

/// P3 scorecard: honest per-check scores, weighted overall,
/// remaining gap, and exactly ONE biggest next fix queued.
#[derive(Clone, Debug, PartialEq)]
pub struct Scorecard {
    pub character: String,
    pub reference: String,
    pub rows: Vec<ScoreRow>,
    pub overall: f32,
    pub biggest_fix: String,
}

impl Scorecard {
    pub fn gap(&self) -> f32 { 1.0 - self.overall }
    pub fn to_text(&self) -> String {
        let mut out = format!(
            "# Scorecard: {}\n\nReference: {}\n\n| Check | Target | Score |\n|---|---|---|\n",
            self.character, self.reference);
        for r in &self.rows {
            out.push_str(&format!("| {} | {} | {:.0}% |\n",
                r.name, r.target, r.score * 100.0));
        }
        out.push_str(&format!(
            "\nOverall: {:.0}% of reference. Remaining gap: {:.0}%.\n\nNEXT FIX (one only): {}\n",
            self.overall * 100.0, self.gap() * 100.0, self.biggest_fix));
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
    fn measured_presence_needs_built_part() {
        let mut c = IdentityCard::new("PineappleKing");
        c.identity_part("diamond_skin", "Body");
        c.identity_part("black_gold_armor", "VestL");
        c.require("unmapped_term");
        // Re-mapping replaces, never duplicates.
        c.identity_part("diamond_skin", "Body");
        assert_eq!(c.part_map.len(), 2);
        let parts = vec!["Body".to_string(), "LeftShoe".to_string()];
        // VestL not built, unmapped term unproven: only Body's
        // term is present — the card cannot vouch for itself.
        assert_eq!(present_terms(&c, &parts), vec!["diamond_skin"]);
        let parts = vec!["Body".to_string(), "VestL".to_string()];
        assert_eq!(present_terms(&c, &parts).len(), 2);
    }

    #[test]
    fn rollback_decision_and_best_entry() {
        assert!(rollback_decision(0.68, 0.0).0, "first pass ships");
        assert!(rollback_decision(0.68, 0.66).0);
        let (ship, reason) = rollback_decision(0.60, 0.66);
        assert!(!ship && reason.contains("ROLLBACK"));
        let mut l = Ledger::default();
        assert!(l.best_entry("PineappleKing").is_none());
        l.record(LedgerEntry {
            character: "PineappleKing".into(), step: "sculpt".into(),
            field: "torso.bulge".into(), old: 0.55, new: 0.88,
            verdict: "pass".into(), score: 0.66,
        });
        l.record(LedgerEntry {
            character: "Other".into(), step: "x".into(),
            field: "y".into(), old: 0.0, new: 1.0,
            verdict: "pass".into(), score: 0.99,
        });
        let best = l.best_entry("PineappleKing").unwrap();
        assert_eq!((best.step.as_str(), best.new), ("sculpt", 0.88));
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
    fn p3_character_plan_validates_and_scores_one_fix() {
        let mut p = CharacterPlan::new("BananaNinja", "original banana reference");
        // Not buildable until reference+proportions+3 checks exist.
        assert!(p.validate().is_err());
        p.proportion("body_scale", "0.84,1.25,0.92 taller narrower");
        p.check("silhouette", "tall curved banana, tip bent", 0.30).unwrap();
        p.check("face", "angry brows, grin, eyes not half the face", 0.30).unwrap();
        assert!(p.validate().is_err());
        p.check("costume", "black gi + black pants + headband tails", 0.40).unwrap();
        assert!(p.check("bad", "x", 0.0).is_err());
        p.lock("headband_tails");
        assert!(p.validate().is_ok());
        assert!(p.to_text().contains("Visual checks"));
        // Missing / unknown / out-of-range scores never inflate.
        assert!(p.score(&[("silhouette", 0.7), ("face", 0.6)]).is_err());
        assert!(p.score(&[("silhouette", 0.7), ("face", 0.6),
                          ("costume", 0.8), ("extra", 1.0)]).is_err());
        assert!(p.score(&[("silhouette", 1.2), ("face", 0.6),
                          ("costume", 0.8)]).is_err());
        let card = p.score(&[("silhouette", 0.70), ("face", 0.60),
                             ("costume", 0.80)]).unwrap();
        assert!((card.overall - 0.71).abs() < 1e-6, "{}", card.to_text());
        assert!((card.gap() - 0.29).abs() < 1e-6);
        // Largest weighted gap: face 0.30*0.40=0.12 > silhouette 0.09.
        assert_eq!(card.biggest_fix, "face");
        let text = card.to_text();
        assert_eq!(text.matches("NEXT FIX").count(), 1);
        assert!(text.contains("Remaining gap: 29%"));
    }
}
