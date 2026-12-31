//! OpenQASM import — the inbound bridge to Killer Quantum IR.
//!
//! Export already existed ([`IrCircuit::to_openqasm3`]); this module
//! parses OpenQASM back into [`IrCircuit`] so circuits written for
//! Qiskit/Cirq/IBM tooling can run on Killer's own simulator,
//! optimizer and noise model. Own parser, zero dependencies — the
//! IR stays the core, QASM is a bridge at the edge.
//!
//! Supported subset (OpenQASM 3.0 and 2.0):
//! - `OPENQASM 3.0;` / `OPENQASM 2.0;` header (optional but checked)
//! - `include "stdgates.inc";` / `include "qelib1.inc";` (ignored)
//! - Registers: `qubit[n] q;`, `bit[n] c;`, `qubit q;`,
//!   `qreg q[n];`, `creg c[n];` — multiple registers concatenate
//!   in declaration order (qubit 0 = first declared, matching the
//!   IR/simulator LSB convention by index).
//! - Gates: `h x y z s t sdg tdg id`, `rx/ry/rz(angle)`,
//!   `cx cz swap`, plus QASM 2 spellings `CNOT` etc. (case-insensitive).
//!   `sdg`/`tdg` lower to `rz(-pi/2)` / `rz(-pi/4)` (equal up to
//!   global phase, unobservable for uncontrolled gates). `id` is a
//!   no-op and is dropped. Gate on a whole register broadcasts:
//!   `h q;` applies H to every qubit in `q`.
//! - Angles: numbers, `pi`, `tau`, `+ - * /`, parentheses, unary
//!   minus — e.g. `rz(pi/2)`, `rx(-0.5)`, `ry(2*pi/3)`.
//! - Measurement: `c[i] = measure q[j];`, `measure q[j] -> c[i];`,
//!   and whole-register `c = measure q;` / `measure q -> c;`.
//! - `barrier ...;` and `reset q[j];` — barrier is dropped (it has
//!   no semantics); reset is rejected with a clear error rather
//!   than silently mis-simulated.
//! - `//` and `/* */` comments.
//!
//! Not supported (clear line:col errors, never silent wrong
//! results): custom `gate` definitions, `if`/classical control,
//! `U`/`u3`/`u2`/`u1`/`p`/`cp`/`ccx` and other gates outside the
//! IR set, `let`/`const` declarations, timing, `defcal`.
//!
//! Round-trip: `IrCircuit::from_openqasm(&ir.to_openqasm3())`
//! reproduces the same ops (result slots named `c0, c1, ...`).

use crate::ir::{IrCircuit, IrOp};
use std::collections::HashMap;
use std::fmt;

/// OpenQASM import error with source position.
#[derive(Clone, Debug, PartialEq)]
pub struct QasmError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}
impl fmt::Display for QasmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OpenQASM import error at {}:{}: {}", self.line, self.col, self.message)
    }
}
impl std::error::Error for QasmError {}

type Result<T> = std::result::Result<T, QasmError>;

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Num(f64),
    Str(String),
    Sym(char),
    Arrow, // ->
}

#[derive(Clone, Debug)]
struct Spanned {
    tok: Tok,
    line: usize,
    col: usize,
}

fn lex(src: &str) -> Result<Vec<Spanned>> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line, mut col) = (0usize, 1usize, 1usize);
    let err = |line, col, message: &str| QasmError { line, col, message: message.into() };
    while i < chars.len() {
        let c = chars[i];
        let (l, cc) = (line, col);
        let adv = |n: usize, chars: &[char], i: &mut usize, line: &mut usize, col: &mut usize| {
            for _ in 0..n {
                if *i < chars.len() {
                    if chars[*i] == '\n' {
                        *line += 1;
                        *col = 1;
                    } else {
                        *col += 1;
                    }
                    *i += 1;
                }
            }
        };
        match c {
            c if c.is_whitespace() => adv(1, &chars, &mut i, &mut line, &mut col),
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    adv(1, &chars, &mut i, &mut line, &mut col);
                }
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                adv(2, &chars, &mut i, &mut line, &mut col);
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                        adv(2, &chars, &mut i, &mut line, &mut col);
                        closed = true;
                        break;
                    }
                    adv(1, &chars, &mut i, &mut line, &mut col);
                }
                if !closed {
                    return Err(err(l, cc, "unterminated /* */ comment"));
                }
            }
            '-' if chars.get(i + 1) == Some(&'>') => {
                out.push(Spanned { tok: Tok::Arrow, line: l, col: cc });
                adv(2, &chars, &mut i, &mut line, &mut col);
            }
            '"' => {
                adv(1, &chars, &mut i, &mut line, &mut col);
                let mut s = String::new();
                while i < chars.len() && chars[i] != '"' {
                    s.push(chars[i]);
                    adv(1, &chars, &mut i, &mut line, &mut col);
                }
                if i >= chars.len() {
                    return Err(err(l, cc, "unterminated string"));
                }
                adv(1, &chars, &mut i, &mut line, &mut col);
                out.push(Spanned { tok: Tok::Str(s), line: l, col: cc });
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut s = String::new();
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    s.push(chars[i]);
                    adv(1, &chars, &mut i, &mut line, &mut col);
                }
                out.push(Spanned { tok: Tok::Ident(s), line: l, col: cc });
            }
            c if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) => {
                let mut s = String::new();
                while i < chars.len()
                    && (chars[i].is_ascii_digit() || matches!(chars[i], '.' | 'e' | 'E'))
                {
                    // Stop exponent sign handling: 1e-3
                    s.push(chars[i]);
                    adv(1, &chars, &mut i, &mut line, &mut col);
                    if matches!(s.chars().last(), Some('e' | 'E'))
                        && matches!(chars.get(i), Some('+' | '-'))
                    {
                        s.push(chars[i]);
                        adv(1, &chars, &mut i, &mut line, &mut col);
                    }
                }
                let v: f64 = s
                    .parse()
                    .map_err(|_| err(l, cc, &format!("bad number '{s}'")))?;
                out.push(Spanned { tok: Tok::Num(v), line: l, col: cc });
            }
            c if "()[],;=+-*/{}".contains(c) => {
                out.push(Spanned { tok: Tok::Sym(c), line: l, col: cc });
                adv(1, &chars, &mut i, &mut line, &mut col);
            }
            c => return Err(err(l, cc, &format!("unexpected character '{c}'"))),
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Spanned>,
    pos: usize,
    /// register name -> (offset, size, is_qubit)
    regs: HashMap<String, (usize, usize, bool)>,
    num_qubits: usize,
    num_bits: usize,
    ops: Vec<IrOp>,
    /// classical slot -> result name, grown on demand
    result_names: Vec<String>,
}

impl Parser {
    fn peek(&self) -> Option<&Spanned> {
        self.toks.get(self.pos)
    }
    fn next(&mut self) -> Option<Spanned> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn err_at(&self, at: Option<&Spanned>, message: impl Into<String>) -> QasmError {
        let (line, col) = at
            .map(|t| (t.line, t.col))
            .or_else(|| self.toks.last().map(|t| (t.line, t.col)))
            .unwrap_or((1, 1));
        QasmError { line, col, message: message.into() }
    }
    fn expect_sym(&mut self, c: char) -> Result<()> {
        match self.next() {
            Some(t) if t.tok == Tok::Sym(c) => Ok(()),
            other => Err(self.err_at(other.as_ref(), format!("expected '{c}'"))),
        }
    }
    fn eat_sym(&mut self, c: char) -> bool {
        if self.peek().is_some_and(|t| t.tok == Tok::Sym(c)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect_ident(&mut self) -> Result<(String, Spanned)> {
        match self.next() {
            Some(t) => match &t.tok {
                Tok::Ident(s) => Ok((s.clone(), t)),
                _ => Err(self.err_at(Some(&t), "expected a name")),
            },
            None => Err(self.err_at(None, "expected a name, found end of input")),
        }
    }
    fn expect_usize(&mut self) -> Result<usize> {
        match self.next() {
            Some(t) => match t.tok {
                Tok::Num(v) if v >= 0.0 && v.fract() == 0.0 && v <= 1e6 => Ok(v as usize),
                _ => Err(self.err_at(Some(&t), "expected a non-negative integer size/index")),
            },
            None => Err(self.err_at(None, "expected an integer, found end of input")),
        }
    }

    /// Angle expression: + - * / parentheses, pi, tau, numbers.
    fn angle(&mut self) -> Result<f64> {
        self.angle_expr()
    }
    fn angle_expr(&mut self) -> Result<f64> {
        let mut v = self.angle_term()?;
        loop {
            if self.eat_sym('+') {
                v += self.angle_term()?;
            } else if self.eat_sym('-') {
                v -= self.angle_term()?;
            } else {
                return Ok(v);
            }
        }
    }
    fn angle_term(&mut self) -> Result<f64> {
        let mut v = self.angle_factor()?;
        loop {
            if self.eat_sym('*') {
                v *= self.angle_factor()?;
            } else if self.eat_sym('/') {
                let d = self.angle_factor()?;
                if d == 0.0 {
                    return Err(self.err_at(self.peek(), "angle division by zero"));
                }
                v /= d;
            } else {
                return Ok(v);
            }
        }
    }
    fn angle_factor(&mut self) -> Result<f64> {
        if self.eat_sym('-') {
            return Ok(-self.angle_factor()?);
        }
        if self.eat_sym('+') {
            return self.angle_factor();
        }
        match self.next() {
            Some(t) => match &t.tok {
                Tok::Num(v) => Ok(*v),
                Tok::Ident(s) if s == "pi" => Ok(std::f64::consts::PI),
                Tok::Ident(s) if s == "tau" => Ok(std::f64::consts::TAU),
                Tok::Sym('(') => {
                    let v = self.angle_expr()?;
                    self.expect_sym(')')?;
                    Ok(v)
                }
                _ => Err(self.err_at(Some(&t), "expected an angle (number, pi, tau, or expression)")),
            },
            None => Err(self.err_at(None, "expected an angle, found end of input")),
        }
    }

    /// Resolve `name` or `name[i]` to absolute indices. Whole
    /// register => all its indices (broadcast).
    fn resolve(&mut self, want_qubit: bool) -> Result<Vec<usize>> {
        let (name, at) = self.expect_ident()?;
        let (offset, size, is_qubit) = *self
            .regs
            .get(&name)
            .ok_or_else(|| self.err_at(Some(&at), format!("unknown register '{name}'")))?;
        if is_qubit != want_qubit {
            return Err(self.err_at(
                Some(&at),
                format!(
                    "'{name}' is a {} register, expected {}",
                    if is_qubit { "qubit" } else { "bit" },
                    if want_qubit { "qubit" } else { "bit" }
                ),
            ));
        }
        if self.eat_sym('[') {
            let idx = self.expect_usize()?;
            self.expect_sym(']')?;
            if idx >= size {
                return Err(self.err_at(
                    Some(&at),
                    format!("index {idx} out of range for '{name}' (size {size})"),
                ));
            }
            Ok(vec![offset + idx])
        } else {
            Ok((offset..offset + size).collect())
        }
    }

    fn result_slot(&mut self, bit_index: usize) -> usize {
        // Result slots are named c0, c1, ... by classical index;
        // grow the name table so slot == bit index.
        while self.result_names.len() <= bit_index {
            let n = self.result_names.len();
            self.result_names.push(format!("c{n}"));
        }
        bit_index
    }

    fn statement(&mut self) -> Result<()> {
        let (head, at) = self.expect_ident()?;
        let lower = head.to_ascii_lowercase();
        match lower.as_str() {
            "openqasm" => {
                match self.next() {
                    Some(t) => match t.tok {
                        Tok::Num(v) if (v - 3.0).abs() < 0.51 || (v - 2.0).abs() < 0.01 => {}
                        _ => {
                            return Err(self.err_at(
                                Some(&t),
                                "only OpenQASM 2.0 / 3.x headers are supported",
                            ))
                        }
                    },
                    None => return Err(self.err_at(None, "expected OpenQASM version")),
                }
                self.expect_sym(';')
            }
            "include" => {
                match self.next() {
                    Some(t) if matches!(t.tok, Tok::Str(_)) => {}
                    other => return Err(self.err_at(other.as_ref(), "expected include \"file\";")),
                }
                self.expect_sym(';')
            }
            "qubit" | "bit" => {
                let is_qubit = lower == "qubit";
                let size = if self.eat_sym('[') {
                    let n = self.expect_usize()?;
                    self.expect_sym(']')?;
                    n
                } else {
                    1
                };
                let (name, nat) = self.expect_ident()?;
                self.expect_sym(';')?;
                self.declare(name, size, is_qubit, &nat)
            }
            "qreg" | "creg" => {
                let is_qubit = lower == "qreg";
                let (name, nat) = self.expect_ident()?;
                self.expect_sym('[')?;
                let size = self.expect_usize()?;
                self.expect_sym(']')?;
                self.expect_sym(';')?;
                self.declare(name, size, is_qubit, &nat)
            }
            "barrier" => {
                // No semantics: skip to ';'.
                while let Some(t) = self.next() {
                    if t.tok == Tok::Sym(';') {
                        return Ok(());
                    }
                }
                Err(self.err_at(Some(&at), "barrier statement missing ';'"))
            }
            "reset" => Err(self.err_at(
                Some(&at),
                "reset is not supported by Killer IR import (would need mid-circuit reset semantics)",
            )),
            "gate" | "defcal" | "def" | "if" | "let" | "const" | "while" | "for" => Err(
                self.err_at(
                    Some(&at),
                    format!("'{lower}' definitions/classical control are not supported by Killer IR import"),
                ),
            ),
            "measure" => {
                // measure q[j] -> c[i];  |  measure q -> c;
                let qubits = self.resolve(true)?;
                match self.next() {
                    Some(t) if t.tok == Tok::Arrow => {}
                    other => return Err(self.err_at(other.as_ref(), "expected '->' after measure")),
                }
                let bits = self.resolve(false)?;
                self.expect_sym(';')?;
                self.push_measures(&qubits, &bits, &at)
            }
            _ if self.regs.contains_key(&head) => {
                // c[i] = measure q[j];  |  c = measure q;
                self.pos -= 1; // re-read register name in resolve
                let bits = self.resolve(false)?;
                self.expect_sym('=')?;
                let (m, mat) = self.expect_ident()?;
                if m.to_ascii_lowercase() != "measure" {
                    return Err(self.err_at(Some(&mat), "expected 'measure' after '='"));
                }
                let qubits = self.resolve(true)?;
                self.expect_sym(';')?;
                self.push_measures(&qubits, &bits, &at)
            }
            _ => self.gate(&lower, &at),
        }
    }

    fn declare(&mut self, name: String, size: usize, is_qubit: bool, at: &Spanned) -> Result<()> {
        if size == 0 {
            return Err(self.err_at(Some(at), format!("register '{name}' size must be >= 1")));
        }
        if self.regs.contains_key(&name) {
            return Err(self.err_at(Some(at), format!("register '{name}' declared twice")));
        }
        let offset = if is_qubit { self.num_qubits } else { self.num_bits };
        if is_qubit {
            self.num_qubits += size;
            if self.num_qubits > 30 {
                return Err(self.err_at(
                    Some(at),
                    format!("total qubits {} exceeds simulator limit 30", self.num_qubits),
                ));
            }
        } else {
            self.num_bits += size;
        }
        self.regs.insert(name, (offset, size, is_qubit));
        Ok(())
    }

    fn push_measures(&mut self, qubits: &[usize], bits: &[usize], at: &Spanned) -> Result<()> {
        if qubits.len() != bits.len() {
            return Err(self.err_at(
                Some(at),
                format!(
                    "measure width mismatch: {} qubits into {} bits",
                    qubits.len(),
                    bits.len()
                ),
            ));
        }
        for (&q, &b) in qubits.iter().zip(bits) {
            let result = self.result_slot(b);
            self.ops.push(IrOp::Measure { qubit: q, result });
        }
        Ok(())
    }

    fn gate(&mut self, name: &str, at: &Spanned) -> Result<()> {
        // Optional angle parameters.
        let mut angles = Vec::new();
        if self.eat_sym('(') {
            loop {
                angles.push(self.angle()?);
                if self.eat_sym(',') {
                    continue;
                }
                break;
            }
            self.expect_sym(')')?;
        }
        // Operands: q[i] (, q[j])*
        let mut operands: Vec<Vec<usize>> = vec![self.resolve(true)?];
        while self.eat_sym(',') {
            operands.push(self.resolve(true)?);
        }
        self.expect_sym(';')?;

        let need_angles = |n: usize| -> Result<()> {
            if angles.len() == n {
                Ok(())
            } else {
                Err(self.err_at(
                    Some(at),
                    format!("gate '{name}' takes {n} angle(s), got {}", angles.len()),
                ))
            }
        };
        let one = |p: &Self| -> Result<&Vec<usize>> {
            if operands.len() == 1 {
                Ok(&operands[0])
            } else {
                Err(p.err_at(Some(at), format!("gate '{name}' takes 1 qubit operand")))
            }
        };
        match name {
            "h" | "x" | "y" | "z" | "s" | "t" | "sdg" | "tdg" | "id" => {
                need_angles(0)?;
                for &q in one(self)? {
                    let op = match name {
                        "h" => Some(IrOp::H(q)),
                        "x" => Some(IrOp::X(q)),
                        "y" => Some(IrOp::Y(q)),
                        "z" => Some(IrOp::Z(q)),
                        "s" => Some(IrOp::S(q)),
                        "t" => Some(IrOp::T(q)),
                        "sdg" => Some(IrOp::Rz(q, -std::f64::consts::FRAC_PI_2)),
                        "tdg" => Some(IrOp::Rz(q, -std::f64::consts::FRAC_PI_4)),
                        _ => None, // id: no-op
                    };
                    if let Some(op) = op {
                        self.ops.push(op);
                    }
                }
                Ok(())
            }
            "rx" | "ry" | "rz" => {
                need_angles(1)?;
                for &q in one(self)? {
                    self.ops.push(match name {
                        "rx" => IrOp::Rx(q, angles[0]),
                        "ry" => IrOp::Ry(q, angles[0]),
                        _ => IrOp::Rz(q, angles[0]),
                    });
                }
                Ok(())
            }
            "cx" | "cnot" | "cz" | "swap" => {
                need_angles(0)?;
                if operands.len() != 2 {
                    return Err(self.err_at(
                        Some(at),
                        format!("gate '{name}' takes 2 qubit operands"),
                    ));
                }
                let (a_list, b_list) = (&operands[0], &operands[1]);
                // Broadcast: equal widths pair up; a single index
                // against a register repeats (QASM 3 broadcasting).
                let pairs: Vec<(usize, usize)> = match (a_list.len(), b_list.len()) {
                    (a, b) if a == b => a_list.iter().copied().zip(b_list.iter().copied()).collect(),
                    (1, _) => b_list.iter().map(|&b| (a_list[0], b)).collect(),
                    (_, 1) => a_list.iter().map(|&a| (a, b_list[0])).collect(),
                    _ => {
                        return Err(self.err_at(
                            Some(at),
                            format!(
                                "gate '{name}' operand width mismatch: {} vs {}",
                                a_list.len(),
                                b_list.len()
                            ),
                        ))
                    }
                };
                for (a, b) in pairs {
                    if a == b {
                        return Err(self.err_at(
                            Some(at),
                            format!("gate '{name}' uses qubit {a} twice"),
                        ));
                    }
                    self.ops.push(match name {
                        "cx" | "cnot" => IrOp::Cnot(a, b),
                        "cz" => IrOp::Cz(a, b),
                        _ => IrOp::Swap(a, b),
                    });
                }
                Ok(())
            }
            _ => Err(self.err_at(
                Some(at),
                format!(
                    "gate '{name}' is not in the Killer IR set \
                     (h x y z s t sdg tdg id rx ry rz cx cz swap); \
                     decompose it before import"
                ),
            )),
        }
    }
}

/// Parse OpenQASM 2.0/3.0 source (supported subset: see module
/// docs) into Killer Quantum IR. Circuit name is `"openqasm-import"`;
/// use [`parse_openqasm_named`] to set it.
pub fn parse_openqasm(src: &str) -> Result<IrCircuit> {
    parse_openqasm_named(src, "openqasm-import")
}

pub fn parse_openqasm_named(src: &str, name: impl Into<String>) -> Result<IrCircuit> {
    let mut p = Parser {
        toks: lex(src)?,
        pos: 0,
        regs: HashMap::new(),
        num_qubits: 0,
        num_bits: 0,
        ops: Vec::new(),
        result_names: Vec::new(),
    };
    while p.peek().is_some() {
        p.statement()?;
    }
    if p.num_qubits == 0 {
        return Err(QasmError {
            line: 1,
            col: 1,
            message: "no qubit register declared".into(),
        });
    }
    let ir = IrCircuit {
        name: name.into(),
        qubit_names: (0..p.num_qubits).map(|i| format!("q{i}")).collect(),
        result_names: p.result_names,
        ops: p.ops,
    };
    ir.validate().map_err(|e| QasmError { line: 1, col: 1, message: e.0 })?;
    Ok(ir)
}

impl IrCircuit {
    /// Import OpenQASM 2.0/3.0 source into Killer Quantum IR.
    /// Inverse of [`IrCircuit::to_openqasm3`] for the supported
    /// gate set (see `qasm` module docs for the exact subset).
    pub fn from_openqasm(src: &str) -> Result<IrCircuit> {
        parse_openqasm(src)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn import_qasm3_bell_runs() {
        let ir = parse_openqasm(
            "OPENQASM 3.0;\ninclude \"stdgates.inc\";\nqubit[2] q;\nbit[2] c;\n\
             h q[0];\ncx q[0], q[1];\nc[0] = measure q[0];\nc[1] = measure q[1];\n",
        )
        .unwrap();
        assert_eq!(ir.num_qubits(), 2);
        assert_eq!(ir.ops.len(), 4);
        let r = ir.run(42).unwrap();
        assert!(close(r.probabilities[0], 0.5));
        assert!(close(r.probabilities[3], 0.5));
        assert_eq!(r.measurements[0].1, r.measurements[1].1);
        assert_eq!(r.measurements[0].0, "c0");
    }

    #[test]
    fn import_qasm2_bell_runs() {
        let ir = parse_openqasm(
            "OPENQASM 2.0;\ninclude \"qelib1.inc\";\nqreg q[2];\ncreg c[2];\n\
             h q[0];\ncx q[0],q[1];\nmeasure q -> c;\n",
        )
        .unwrap();
        assert_eq!(ir.gate_count(), 2);
        let r = ir.run(7).unwrap();
        assert!(close(r.probabilities[0] + r.probabilities[3], 1.0));
        assert_eq!(r.measurements.len(), 2);
    }

    #[test]
    fn export_import_roundtrip_preserves_ops_and_probs() {
        let ir = IrCircuit::new("RT", 3)
            .push(IrOp::H(0))
            .push(IrOp::Ry(1, 0.7))
            .push(IrOp::Cnot(0, 1))
            .push(IrOp::Cz(1, 2))
            .push(IrOp::Swap(0, 2))
            .push(IrOp::T(2))
            .push(IrOp::Rz(0, PI / 3.0))
            .measure(0, "r0")
            .measure(2, "r1");
        let back = IrCircuit::from_openqasm(&ir.to_openqasm3()).unwrap();
        assert_eq!(back.num_qubits(), 3);
        assert_eq!(back.ops, ir.ops);
        let (pa, pb) = (ir.run(1).unwrap().probabilities, back.run(1).unwrap().probabilities);
        for (x, y) in pa.iter().zip(&pb) {
            assert!(close(*x, *y), "{pa:?} vs {pb:?}");
        }
        // And import -> export -> import is stable too.
        let back2 = IrCircuit::from_openqasm(&back.to_openqasm3()).unwrap();
        assert_eq!(back2.ops, back.ops);
    }

    #[test]
    fn angles_pi_expressions_and_daggers() {
        let ir = parse_openqasm(
            "qubit[1] q; rz(pi/2) q[0]; rx(-0.5) q[0]; ry(2*pi/3) q[0]; \
             sdg q[0]; tdg q[0]; id q[0];",
        )
        .unwrap();
        assert_eq!(
            ir.ops,
            [
                IrOp::Rz(0, PI / 2.0),
                IrOp::Rx(0, -0.5),
                IrOp::Ry(0, 2.0 * PI / 3.0),
                IrOp::Rz(0, -PI / 2.0),
                IrOp::Rz(0, -PI / 4.0),
            ]
        );
    }

    #[test]
    fn broadcast_and_multiple_registers() {
        let ir = parse_openqasm(
            "qubit[2] a; qubit[1] b; bit[3] c; h a; cx a[0], b[0]; c = measure a;",
        )
        .unwrap_err(); // measure width 2 into 3 bits must fail
        assert!(ir.message.contains("width mismatch"), "{ir}");
        let ir = parse_openqasm(
            "qubit[2] a; qubit[1] b; bit[2] c; h a; cx a[0], b[0]; c = measure a;",
        )
        .unwrap();
        assert_eq!(ir.num_qubits(), 3);
        assert_eq!(
            ir.ops,
            [
                IrOp::H(0),
                IrOp::H(1),
                IrOp::Cnot(0, 2),
                IrOp::Measure { qubit: 0, result: 0 },
                IrOp::Measure { qubit: 1, result: 1 },
            ]
        );
    }

    #[test]
    fn comments_and_barrier() {
        let ir = parse_openqasm(
            "// bell\nqubit[2] q; /* two qubits */ bit[2] c;\n\
             h q[0]; barrier q; cx q[0], q[1]; measure q -> c;",
        )
        .unwrap();
        assert_eq!(ir.gate_count(), 2);
    }

    #[test]
    fn import_errors_are_clear_with_position() {
        // Unknown gate (ccx not in IR set).
        let e = parse_openqasm("qubit[3] q;\nccx q[0], q[1], q[2];").unwrap_err();
        assert_eq!(e.line, 2);
        assert!(e.message.contains("ccx"), "{e}");
        // Unknown register, index out of range, duplicate register.
        assert!(parse_openqasm("qubit[1] q; h r[0];").unwrap_err().message.contains("unknown register"));
        assert!(parse_openqasm("qubit[1] q; h q[5];").unwrap_err().message.contains("out of range"));
        assert!(parse_openqasm("qubit[1] q; qubit[1] q;").unwrap_err().message.contains("twice"));
        // Custom gate definition, reset, bad version, no qubits.
        assert!(parse_openqasm("qubit[1] q; gate foo a { h a; }").unwrap_err().message.contains("not supported"));
        assert!(parse_openqasm("qubit[1] q; reset q[0];").unwrap_err().message.contains("reset"));
        assert!(parse_openqasm("OPENQASM 9.0; qubit[1] q;").is_err());
        assert!(parse_openqasm("bit[1] c;").unwrap_err().message.contains("no qubit"));
        // Same qubit twice in cx.
        assert!(parse_openqasm("qubit[2] q; cx q[1], q[1];").unwrap_err().message.contains("twice"));
        // Angle errors.
        assert!(parse_openqasm("qubit[1] q; rz(pi/0) q[0];").unwrap_err().message.contains("zero"));
        assert!(parse_openqasm("qubit[1] q; rz q[0];").is_err());
    }

    #[test]
    fn imported_circuit_optimizes_and_measures() {
        // H-H cancels after import: optimizer works on imported IR.
        let ir = parse_openqasm("qubit[1] q; bit[1] c; h q[0]; h q[0]; x q[0]; c[0] = measure q[0];")
            .unwrap();
        let opt = ir.optimized();
        assert_eq!(opt.gate_count(), 1);
        let r = opt.run(3).unwrap();
        assert!(close(r.probabilities[1], 1.0));
        assert_eq!(r.measurements[0].1, 1);
    }
}
