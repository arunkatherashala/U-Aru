//! Simple Killer quantum syntax — parse and run on the simulator.
//!
//! ```killer
//! quantum circuit BellPair {
//!     qubit q0
//!     qubit q1
//!     H(q0)
//!     CNOT(q0, q1)
//!     measure q0 -> r0
//!     measure q1 -> r1
//! }
//! ```
//!
//! Design goal: the circuit reads like the idea. No register objects,
//! no backend setup, no imports. Gates: H X Y Z S T, rotations
//! `RX(q, angle)` / `RY` / `RZ` (angle in radians, `pi`/`tau` allowed,
//! e.g. `RY(q0, pi/2)`), two-qubit CNOT CZ SWAP. `//`, `/* */` and
//! `#` comments. Semicolons optional. Errors carry line:column.
//!
//! Honest limits: this is a small front-end parser in the quantum
//! crate, not yet integrated into the main Killer VM/type system.
//! Probabilities reported are the state just before the first
//! measurement (or final state if nothing is measured).

use crate::{Register, Rng};
use std::collections::HashMap;
use std::fmt;

/// Parse/validation error with source position.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.col, self.message)
    }
}
impl std::error::Error for ParseError {}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Gate1 { name: String, qubit: usize },
    Rotate { name: String, qubit: usize, angle: f64 },
    Gate2 { name: String, a: usize, b: usize },
    Measure { qubit: usize, result: String },
}

/// A parsed `quantum circuit Name { ... }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    pub name: String,
    pub qubits: Vec<String>,
    pub ops: Vec<Op>,
}

/// Result of one seeded run.
#[derive(Clone, Debug, PartialEq)]
pub struct RunResult {
    pub name: String,
    pub qubits: Vec<String>,
    /// Basis-state probabilities before first measurement.
    /// Index bit q = qubit q (qubit 0 = LSB, as in `Register`).
    pub probabilities: Vec<f64>,
    /// (result name, 0/1) in measurement order.
    pub measurements: Vec<(String, u8)>,
}

impl RunResult {
    /// Basis label like `|11>` (highest qubit leftmost).
    pub fn label(&self, index: usize) -> String {
        let bits: String = (0..self.qubits.len())
            .rev()
            .map(|q| if (index >> q) & 1 == 1 { '1' } else { '0' })
            .collect();
        format!("|{bits}>")
    }
}

// ---------- lexer ----------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Number(f64),
    LBrace,
    RBrace,
    LParen,
    RParen,
    Comma,
    Semi,
    Arrow,
    Plus,
    Minus,
    Star,
    Slash,
}

#[derive(Clone, Debug)]
struct Token {
    tok: Tok,
    line: usize,
    col: usize,
}

fn lex(src: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = src.as_bytes();
    let (mut i, mut line, mut col) = (0usize, 1usize, 1usize);
    let mut out = Vec::new();
    let err = |line, col, message: &str| ParseError { line, col, message: message.into() };
    while i < bytes.len() {
        let c = bytes[i] as char;
        let (l, cc) = (line, col);
        let adv = |i: &mut usize, line: &mut usize, col: &mut usize, n: usize| {
            for _ in 0..n {
                if bytes[*i] == b'\n' {
                    *line += 1;
                    *col = 1;
                } else {
                    *col += 1;
                }
                *i += 1;
            }
        };
        match c {
            c if c.is_whitespace() => adv(&mut i, &mut line, &mut col, 1),
            '/' if src[i..].starts_with("//") => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    adv(&mut i, &mut line, &mut col, 1);
                }
            }
            '#' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    adv(&mut i, &mut line, &mut col, 1);
                }
            }
            '/' if src[i..].starts_with("/*") => {
                adv(&mut i, &mut line, &mut col, 2);
                let mut closed = false;
                while i < bytes.len() {
                    if src[i..].starts_with("*/") {
                        adv(&mut i, &mut line, &mut col, 2);
                        closed = true;
                        break;
                    }
                    adv(&mut i, &mut line, &mut col, 1);
                }
                if !closed {
                    return Err(err(l, cc, "unterminated /* comment"));
                }
            }
            '{' | '}' | '(' | ')' | ',' | ';' | '+' | '*' => {
                let tok = match c {
                    '{' => Tok::LBrace,
                    '}' => Tok::RBrace,
                    '(' => Tok::LParen,
                    ')' => Tok::RParen,
                    ',' => Tok::Comma,
                    ';' => Tok::Semi,
                    '+' => Tok::Plus,
                    _ => Tok::Star,
                };
                out.push(Token { tok, line: l, col: cc });
                adv(&mut i, &mut line, &mut col, 1);
            }
            '-' if src[i..].starts_with("->") => {
                out.push(Token { tok: Tok::Arrow, line: l, col: cc });
                adv(&mut i, &mut line, &mut col, 2);
            }
            '-' => {
                out.push(Token { tok: Tok::Minus, line: l, col: cc });
                adv(&mut i, &mut line, &mut col, 1);
            }
            '/' => {
                out.push(Token { tok: Tok::Slash, line: l, col: cc });
                adv(&mut i, &mut line, &mut col, 1);
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    adv(&mut i, &mut line, &mut col, 1);
                }
                out.push(Token { tok: Tok::Ident(src[start..i].to_string()), line: l, col: cc });
            }
            c if c.is_ascii_digit() || (c == '.' && bytes.get(i + 1).is_some_and(|b| b.is_ascii_digit())) => {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_digit() || matches!(bytes[i], b'.' | b'e' | b'E'))
                {
                    // Stop 'e' eating a following identifier start is fine:
                    // numbers like 1e3 lex whole; 1foo errors in parse below.
                    adv(&mut i, &mut line, &mut col, 1);
                    if matches!(bytes[i - 1], b'e' | b'E')
                        && i < bytes.len()
                        && matches!(bytes[i], b'+' | b'-')
                    {
                        adv(&mut i, &mut line, &mut col, 1);
                    }
                }
                let text = &src[start..i];
                let value: f64 = text
                    .parse()
                    .map_err(|_| err(l, cc, &format!("invalid number '{text}'")))?;
                out.push(Token { tok: Tok::Number(value), line: l, col: cc });
            }
            _ => return Err(err(l, cc, &format!("unexpected character '{c}'"))),
        }
    }
    Ok(out)
}

// ---------- parser ----------

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    end_line: usize,
}

const GATES1: [&str; 6] = ["H", "X", "Y", "Z", "S", "T"];
const ROTATIONS: [&str; 3] = ["RX", "RY", "RZ"];
const GATES2: [&str; 3] = ["CNOT", "CZ", "SWAP"];

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.toks.get(self.pos)
    }
    fn next(&mut self) -> Option<Token> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn err<T>(&self, tok: Option<&Token>, message: impl Into<String>) -> Result<T, ParseError> {
        let (line, col) = tok.map(|t| (t.line, t.col)).unwrap_or((self.end_line, 1));
        Err(ParseError { line, col, message: message.into() })
    }
    fn describe(tok: &Tok) -> String {
        match tok {
            Tok::Ident(s) => format!("'{s}'"),
            Tok::Number(n) => format!("number {n}"),
            Tok::LBrace => "'{'".into(),
            Tok::RBrace => "'}'".into(),
            Tok::LParen => "'('".into(),
            Tok::RParen => "')'".into(),
            Tok::Comma => "','".into(),
            Tok::Semi => "';'".into(),
            Tok::Arrow => "'->'".into(),
            Tok::Plus => "'+'".into(),
            Tok::Minus => "'-'".into(),
            Tok::Star => "'*'".into(),
            Tok::Slash => "'/'".into(),
        }
    }
    fn expect(&mut self, want: &Tok, what: &str) -> Result<Token, ParseError> {
        match self.next() {
            Some(t) if &t.tok == want => Ok(t),
            Some(t) => self.err(Some(&t), format!("expected {what}, found {}", Self::describe(&t.tok))),
            None => self.err(None, format!("expected {what}, found end of input")),
        }
    }
    fn expect_ident(&mut self, what: &str) -> Result<(String, Token), ParseError> {
        match self.next() {
            Some(t) => match &t.tok {
                Tok::Ident(s) => Ok((s.clone(), t)),
                _ => self.err(Some(&t), format!("expected {what}, found {}", Self::describe(&t.tok))),
            },
            None => self.err(None, format!("expected {what}, found end of input")),
        }
    }
    fn skip_semis(&mut self) {
        while matches!(self.peek().map(|t| &t.tok), Some(Tok::Semi)) {
            self.pos += 1;
        }
    }

    /// angle := term (('+'|'-') term)* ; term := factor (('*'|'/') factor)*
    fn angle(&mut self) -> Result<f64, ParseError> {
        let mut v = self.angle_term()?;
        loop {
            match self.peek().map(|t| &t.tok) {
                Some(Tok::Plus) => {
                    self.pos += 1;
                    v += self.angle_term()?;
                }
                Some(Tok::Minus) => {
                    self.pos += 1;
                    v -= self.angle_term()?;
                }
                _ => return Ok(v),
            }
        }
    }
    fn angle_term(&mut self) -> Result<f64, ParseError> {
        let mut v = self.angle_factor()?;
        loop {
            match self.peek().map(|t| &t.tok) {
                Some(Tok::Star) => {
                    self.pos += 1;
                    v *= self.angle_factor()?;
                }
                Some(Tok::Slash) => {
                    let t = self.next().unwrap();
                    let d = self.angle_factor()?;
                    if d == 0.0 {
                        return self.err(Some(&t), "division by zero in angle");
                    }
                    v /= d;
                }
                _ => return Ok(v),
            }
        }
    }
    fn angle_factor(&mut self) -> Result<f64, ParseError> {
        match self.next() {
            Some(t) => match &t.tok {
                Tok::Number(n) => Ok(*n),
                Tok::Minus => Ok(-self.angle_factor()?),
                Tok::Plus => self.angle_factor(),
                Tok::LParen => {
                    let v = self.angle()?;
                    self.expect(&Tok::RParen, "')' after angle")?;
                    Ok(v)
                }
                Tok::Ident(s) if s.eq_ignore_ascii_case("pi") => Ok(std::f64::consts::PI),
                Tok::Ident(s) if s.eq_ignore_ascii_case("tau") => Ok(std::f64::consts::TAU),
                _ => self.err(
                    Some(&t),
                    format!("expected angle (number, pi, tau), found {}", Self::describe(&t.tok)),
                ),
            },
            None => self.err(None, "expected angle, found end of input"),
        }
    }
}

/// Parse one or more `quantum circuit` blocks.
pub fn parse_program(src: &str) -> Result<Vec<Circuit>, ParseError> {
    let mut p = Parser {
        toks: lex(src)?,
        pos: 0,
        end_line: src.lines().count().max(1),
    };
    let mut circuits = Vec::new();
    p.skip_semis();
    while p.peek().is_some() {
        circuits.push(parse_circuit(&mut p)?);
        p.skip_semis();
    }
    if circuits.is_empty() {
        return p.err(None, "empty program: expected 'quantum circuit Name { ... }'");
    }
    Ok(circuits)
}

/// Parse a source containing exactly one circuit.
pub fn parse(src: &str) -> Result<Circuit, ParseError> {
    let mut all = parse_program(src)?;
    if all.len() > 1 {
        return Err(ParseError {
            line: 1,
            col: 1,
            message: format!("expected one circuit, found {}; use parse_program", all.len()),
        });
    }
    Ok(all.remove(0))
}

fn parse_circuit(p: &mut Parser) -> Result<Circuit, ParseError> {
    let (kw, kw_tok) = p.expect_ident("'quantum'")?;
    if !kw.eq_ignore_ascii_case("quantum") {
        return p.err(Some(&kw_tok), format!("expected 'quantum circuit', found '{kw}'"));
    }
    let (kw2, kw2_tok) = p.expect_ident("'circuit' after 'quantum'")?;
    if !kw2.eq_ignore_ascii_case("circuit") {
        return p.err(Some(&kw2_tok), format!("expected 'circuit' after 'quantum', found '{kw2}'"));
    }
    let (name, _) = p.expect_ident("circuit name")?;
    p.expect(&Tok::LBrace, "'{' after circuit name")?;

    let mut qubits: Vec<String> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut ops: Vec<Op> = Vec::new();
    let mut results: Vec<String> = Vec::new();

    let qubit_index = |p: &Parser,
                       index: &HashMap<String, usize>,
                       name: &str,
                       tok: &Token|
     -> Result<usize, ParseError> {
        index.get(name).copied().ok_or_else(|| ParseError {
            line: tok.line,
            col: tok.col,
            message: format!("unknown qubit '{name}' (declare it first: qubit {name})"),
        })
        .map_err(|e| { let _ = p; e })
    };

    loop {
        p.skip_semis();
        let Some(tok) = p.peek().cloned() else {
            return p.err(None, format!("missing '}}' to close circuit '{name}'"));
        };
        if tok.tok == Tok::RBrace {
            p.pos += 1;
            break;
        }
        let (word, word_tok) = p.expect_ident("statement (qubit, gate, measure)")?;
        let upper = word.to_ascii_uppercase();
        if word.eq_ignore_ascii_case("qubit") {
            let (qname, qtok) = p.expect_ident("qubit name after 'qubit'")?;
            if index.contains_key(&qname) {
                return p.err(Some(&qtok), format!("duplicate qubit '{qname}'"));
            }
            if qubits.len() >= 30 {
                return p.err(Some(&qtok), "too many qubits (simulator limit 30)");
            }
            index.insert(qname.clone(), qubits.len());
            qubits.push(qname);
        } else if word.eq_ignore_ascii_case("measure") {
            let (qname, qtok) = p.expect_ident("qubit name after 'measure'")?;
            let q = qubit_index(p, &index, &qname, &qtok)?;
            // `measure q -> r` or bare `measure q` (result named after qubit).
            let result = if matches!(p.peek().map(|t| &t.tok), Some(Tok::Arrow)) {
                p.pos += 1;
                let (r, rtok) = p.expect_ident("result name after '->'")?;
                if results.contains(&r) {
                    return p.err(Some(&rtok), format!("duplicate measurement result '{r}'"));
                }
                r
            } else {
                qname.clone()
            };
            results.push(result.clone());
            ops.push(Op::Measure { qubit: q, result });
        } else if word.eq_ignore_ascii_case("return") {
            // Optional `return r0, r1` — accepted, results already named.
            loop {
                let _ = p.expect_ident("result name after 'return'")?;
                if matches!(p.peek().map(|t| &t.tok), Some(Tok::Comma)) {
                    p.pos += 1;
                } else {
                    break;
                }
            }
        } else if GATES1.contains(&upper.as_str())
            || ROTATIONS.contains(&upper.as_str())
            || GATES2.contains(&upper.as_str())
        {
            p.expect(&Tok::LParen, &format!("'(' after gate {upper}"))?;
            if GATES1.contains(&upper.as_str()) {
                let (qname, qtok) = p.expect_ident(&format!("qubit for {upper}(...)"))?;
                let q = qubit_index(p, &index, &qname, &qtok)?;
                p.expect(&Tok::RParen, &format!("')' — {upper} takes exactly one qubit"))?;
                ops.push(Op::Gate1 { name: upper, qubit: q });
            } else if ROTATIONS.contains(&upper.as_str()) {
                let (qname, qtok) = p.expect_ident(&format!("qubit for {upper}(qubit, angle)"))?;
                let q = qubit_index(p, &index, &qname, &qtok)?;
                p.expect(&Tok::Comma, &format!("',' — write {upper}({qname}, angle)"))?;
                let angle = p.angle()?;
                p.expect(&Tok::RParen, "')' after rotation angle")?;
                ops.push(Op::Rotate { name: upper, qubit: q, angle });
            } else {
                let (an, atok) = p.expect_ident(&format!("first qubit for {upper}(a, b)"))?;
                let a = qubit_index(p, &index, &an, &atok)?;
                p.expect(&Tok::Comma, &format!("',' — write {upper}({an}, other)"))?;
                let (bn, btok) = p.expect_ident(&format!("second qubit for {upper}(a, b)"))?;
                let b = qubit_index(p, &index, &bn, &btok)?;
                if a == b {
                    return p.err(Some(&btok), format!("{upper} needs two different qubits, got '{an}' twice"));
                }
                p.expect(&Tok::RParen, &format!("')' — {upper} takes exactly two qubits"))?;
                ops.push(Op::Gate2 { name: upper, a, b });
            }
        } else {
            return p.err(
                Some(&word_tok),
                format!(
                    "unknown statement '{word}' (expected qubit, measure, or a gate: {})",
                    [GATES1.as_slice(), ROTATIONS.as_slice(), GATES2.as_slice()].concat().join(" ")
                ),
            );
        }
    }
    if qubits.is_empty() {
        return p.err(None, format!("circuit '{name}' declares no qubits"));
    }
    Ok(Circuit { name, qubits, ops })
}

impl Circuit {
    /// Run once on the simulator with a seeded RNG (deterministic).
    pub fn run(&self, seed: u64) -> RunResult {
        let mut reg = Register::new(self.qubits.len());
        let mut rng = Rng::new(seed);
        let mut probabilities = None;
        let mut measurements = Vec::new();
        for op in &self.ops {
            match op {
                Op::Gate1 { name, qubit } => match name.as_str() {
                    "H" => reg.h(*qubit),
                    "X" => reg.x(*qubit),
                    "Y" => reg.y(*qubit),
                    "Z" => reg.z(*qubit),
                    "S" => reg.s(*qubit),
                    "T" => reg.t(*qubit),
                    _ => unreachable!("parser only emits known gates"),
                },
                Op::Rotate { name, qubit, angle } => match name.as_str() {
                    "RX" => reg.rx(*qubit, *angle),
                    "RY" => reg.ry(*qubit, *angle),
                    "RZ" => reg.rz(*qubit, *angle),
                    _ => unreachable!("parser only emits known gates"),
                },
                Op::Gate2 { name, a, b } => match name.as_str() {
                    "CNOT" => reg.cnot(*a, *b),
                    "CZ" => reg.cz(*a, *b),
                    "SWAP" => reg.swap(*a, *b),
                    _ => unreachable!("parser only emits known gates"),
                },
                Op::Measure { qubit, result } => {
                    if probabilities.is_none() {
                        probabilities = Some(reg.probabilities());
                    }
                    let v = reg.measure(*qubit, &mut rng);
                    measurements.push((result.clone(), v));
                }
            }
        }
        RunResult {
            name: self.name.clone(),
            qubits: self.qubits.clone(),
            probabilities: probabilities.unwrap_or_else(|| reg.probabilities()),
            measurements,
        }
    }

    /// Run `shots` times; counts keyed by measurement bit-string
    /// (in measurement order, e.g. "00"/"11" for BellPair).
    pub fn run_shots(&self, seed: u64, shots: usize) -> Vec<(String, usize)> {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for shot in 0..shots {
            let r = self.run(seed.wrapping_add(shot as u64));
            let key: String = r.measurements.iter().map(|(_, v)| char::from(b'0' + v)).collect();
            *counts.entry(key).or_default() += 1;
        }
        let mut out: Vec<_> = counts.into_iter().collect();
        out.sort();
        out
    }
}

/// Parse and run a single-circuit source in one call.
pub fn run_source(src: &str, seed: u64) -> Result<RunResult, ParseError> {
    Ok(parse(src)?.run(seed))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BELL: &str = "
        // Bell pair: entangled, outcomes always equal
        quantum circuit BellPair {
            qubit q0;
            qubit q1;
            H(q0);
            CNOT(q0, q1);
            measure q0 -> r0;
            measure q1 -> r1;
        }
    ";

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn parses_bell_pair() {
        let c = parse(BELL).unwrap();
        assert_eq!(c.name, "BellPair");
        assert_eq!(c.qubits, ["q0", "q1"]);
        assert_eq!(c.ops.len(), 4);
    }

    #[test]
    fn bell_probabilities_and_correlation() {
        let r = run_source(BELL, 42).unwrap();
        assert!(close(r.probabilities[0b00], 0.5));
        assert!(close(r.probabilities[0b11], 0.5));
        assert!(close(r.probabilities[0b01], 0.0));
        assert!(close(r.probabilities[0b10], 0.0));
        assert_eq!(r.measurements.len(), 2);
        assert_eq!(r.measurements[0].0, "r0");
        assert_eq!(r.measurements[0].1, r.measurements[1].1);
        assert_eq!(r.label(0b11), "|11>");
        // Seeded = deterministic.
        assert_eq!(run_source(BELL, 42).unwrap(), r);
        // Shots only ever 00 / 11, roughly half each.
        let counts = parse(BELL).unwrap().run_shots(1, 1000);
        assert_eq!(counts.len(), 2);
        for (k, n) in &counts {
            assert!(k == "00" || k == "11");
            assert!((400..600).contains(n), "{k}={n}");
        }
    }

    #[test]
    fn all_gates_and_angles() {
        let src = "quantum circuit All {
            qubit a qubit b   // semicolons optional
            X(a) Y(b) Z(a) S(b) T(a)
            RX(a, pi) RY(b, pi/2) RZ(a, -0.5) RZ(b, tau/4)
            CZ(a, b) SWAP(a, b) CNOT(a, b) H(b)
            measure a -> ra
            measure b -> rb
            return ra, rb
        }";
        let r = run_source(src, 7).unwrap();
        assert!(close(r.probabilities.iter().sum(), 1.0));
        assert_eq!(r.measurements.len(), 2);
        // RY(pi) flips |0> to |1> deterministically.
        let r = run_source(
            "quantum circuit Flip { qubit q RY(q, pi) measure q -> r }",
            3,
        )
        .unwrap();
        assert!(close(r.probabilities[1], 1.0));
        assert_eq!(r.measurements[0].1, 1);
    }

    #[test]
    fn comments_and_bare_measure() {
        let src = "# hash comment
            quantum circuit C { /* block */ qubit q H(q) measure q }";
        let r = run_source(src, 5).unwrap();
        assert!(close(r.probabilities[0], 0.5));
        assert_eq!(r.measurements[0].0, "q");
    }

    #[test]
    fn multiple_circuits() {
        let src = format!("{BELL} quantum circuit One {{ qubit q X(q) measure q -> r }}");
        let all = parse_program(&src).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].run(1).measurements[0].1, 1);
        assert!(parse(&src).is_err());
    }

    #[test]
    fn clear_errors() {
        let cases: [(&str, &str); 9] = [
            ("", "empty program"),
            ("circuit C { qubit q }", "expected 'quantum circuit'"),
            ("quantum circuit C { qubit q H(nope) }", "unknown qubit 'nope'"),
            ("quantum circuit C { qubit q qubit q }", "duplicate qubit 'q'"),
            ("quantum circuit C { qubit q FOO(q) }", "unknown statement 'FOO'"),
            ("quantum circuit C { qubit q CNOT(q, q) }", "two different qubits"),
            ("quantum circuit C { qubit q RX(q) }", "write RX(q, angle)"),
            ("quantum circuit C { qubit q H(q) ", "missing '}'"),
            ("quantum circuit C { H(q) }", "unknown qubit 'q'"),
        ];
        for (src, needle) in cases {
            let e = parse(src).unwrap_err();
            assert!(
                e.message.contains(needle),
                "src={src:?} err={e} wanted '{needle}'"
            );
            assert!(e.line >= 1 && e.col >= 1);
        }
        // Position points at the bad token.
        let e = parse("quantum circuit C {\n qubit q\n H(nope)\n}").unwrap_err();
        assert_eq!(e.line, 3);
    }
}
