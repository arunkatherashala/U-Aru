//! Killer Quantum IR — own intermediate representation.
//!
//! Killer syntax (and Rust builders) lower into [`IrCircuit`]: a typed
//! list of gate/measurement ops on indexed qubits (qubit 0 = LSB, same
//! convention as [`Register`]). The IR is what the optimizer rewrites,
//! what OpenQASM 3 export emits, and what the simulator executes — one
//! core, bridges at the edges (OpenQASM now, QIR later), not a wrapper
//! around Qiskit/Cirq.
//!
//! Optimizer (peephole, exact rewrites only):
//! - self-inverse cancellation: H·H, X·X, Y·Y, Z·Z, CNOT·CNOT (same
//!   control/target), CZ·CZ, SWAP·SWAP — including pairs separated only
//!   by ops on disjoint qubits (which commute), never across a measure.
//! - rotation merging: RX(a)·RX(b) = RX(a+b) (same for RY/RZ), dropping
//!   the result when it is a multiple of 2π (identity up to global
//!   phase, which is unobservable for these uncontrolled gates).
//! - phase-gate merging: S·S = Z, T·T = S.
//!
//! Honest limits: no commutation analysis beyond disjoint qubits, no
//! gate fusion into arbitrary unitaries, no qubit mapping/routing, no
//! noise-aware layout yet. OpenQASM import lives in [`crate::qasm`]
//! (2.0/3.0 subset); nothing has been submitted to real quantum
//! hardware.

use crate::syntax::{Circuit, Op, RunResult};
use crate::{Register, Rng};
use std::fmt;

/// One IR operation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IrOp {
    H(usize),
    X(usize),
    Y(usize),
    Z(usize),
    S(usize),
    T(usize),
    Rx(usize, f64),
    Ry(usize, f64),
    Rz(usize, f64),
    Cnot(usize, usize),
    Cz(usize, usize),
    Swap(usize, usize),
    /// Measure qubit into classical result slot `result` (index into
    /// [`IrCircuit::result_names`]).
    Measure { qubit: usize, result: usize },
}

impl IrOp {
    /// Qubits this op acts on (1 or 2 entries).
    pub fn qubits(&self) -> (usize, Option<usize>) {
        match *self {
            IrOp::H(q)
            | IrOp::X(q)
            | IrOp::Y(q)
            | IrOp::Z(q)
            | IrOp::S(q)
            | IrOp::T(q)
            | IrOp::Rx(q, _)
            | IrOp::Ry(q, _)
            | IrOp::Rz(q, _)
            | IrOp::Measure { qubit: q, .. } => (q, None),
            IrOp::Cnot(a, b) | IrOp::Cz(a, b) | IrOp::Swap(a, b) => (a, Some(b)),
        }
    }
    pub fn is_measure(&self) -> bool {
        matches!(self, IrOp::Measure { .. })
    }
    fn touches(&self, other: &IrOp) -> bool {
        let (a, b) = self.qubits();
        let (c, d) = other.qubits();
        a == c || Some(a) == d || b == Some(c) || (b.is_some() && b == d)
    }
}

/// IR validation error.
#[derive(Clone, Debug, PartialEq)]
pub struct IrError(pub String);
impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "quantum IR error: {}", self.0)
    }
}
impl std::error::Error for IrError {}

/// A quantum circuit in Killer Quantum IR.
#[derive(Clone, Debug, PartialEq)]
pub struct IrCircuit {
    pub name: String,
    pub qubit_names: Vec<String>,
    pub result_names: Vec<String>,
    pub ops: Vec<IrOp>,
}

impl IrCircuit {
    pub fn new(name: impl Into<String>, num_qubits: usize) -> Self {
        Self {
            name: name.into(),
            qubit_names: (0..num_qubits).map(|i| format!("q{i}")).collect(),
            result_names: Vec::new(),
            ops: Vec::new(),
        }
    }
    pub fn num_qubits(&self) -> usize {
        self.qubit_names.len()
    }
    /// Builder: append an op, returns self for chaining.
    pub fn push(mut self, op: IrOp) -> Self {
        self.ops.push(op);
        self
    }
    pub fn measure(mut self, qubit: usize, result_name: impl Into<String>) -> Self {
        let result = self.result_names.len();
        self.result_names.push(result_name.into());
        self.ops.push(IrOp::Measure { qubit, result });
        self
    }
    /// Number of gate ops (measurements excluded).
    pub fn gate_count(&self) -> usize {
        self.ops.iter().filter(|o| !o.is_measure()).count()
    }
    /// Circuit depth: longest chain of ops sharing qubits (greedy layer
    /// assignment; measurements count as a layer on their qubit).
    pub fn depth(&self) -> usize {
        let mut layer = vec![0usize; self.num_qubits()];
        let mut max = 0;
        for op in &self.ops {
            let (a, b) = op.qubits();
            let l = layer[a].max(b.map_or(0, |b| layer[b])) + 1;
            layer[a] = l;
            if let Some(b) = b {
                layer[b] = l;
            }
            max = max.max(l);
        }
        max
    }

    pub fn validate(&self) -> Result<(), IrError> {
        let n = self.num_qubits();
        if n == 0 || n > 30 {
            return Err(IrError(format!("qubit count must be 1..=30, got {n}")));
        }
        for (i, op) in self.ops.iter().enumerate() {
            let (a, b) = op.qubits();
            if a >= n || b.is_some_and(|b| b >= n) {
                return Err(IrError(format!("op {i} ({op:?}) qubit out of range (n={n})")));
            }
            if b == Some(a) {
                return Err(IrError(format!("op {i} ({op:?}) uses qubit {a} twice")));
            }
            let angle = match op {
                IrOp::Rx(_, t) | IrOp::Ry(_, t) | IrOp::Rz(_, t) => Some(*t),
                _ => None,
            };
            if angle.is_some_and(|t| !t.is_finite()) {
                return Err(IrError(format!("op {i} ({op:?}) angle is not finite")));
            }
            if let IrOp::Measure { result, .. } = op {
                if *result >= self.result_names.len() {
                    return Err(IrError(format!("op {i} measure result slot {result} has no name")));
                }
            }
        }
        Ok(())
    }

    /// Execute on the state-vector simulator (seeded, deterministic).
    /// Probabilities are the state just before the first measurement.
    pub fn run(&self, seed: u64) -> Result<RunResult, IrError> {
        self.validate()?;
        let mut reg = Register::new(self.num_qubits());
        let mut rng = Rng::new(seed);
        let mut probabilities = None;
        let mut measurements = Vec::new();
        for op in &self.ops {
            match *op {
                IrOp::H(q) => reg.h(q),
                IrOp::X(q) => reg.x(q),
                IrOp::Y(q) => reg.y(q),
                IrOp::Z(q) => reg.z(q),
                IrOp::S(q) => reg.s(q),
                IrOp::T(q) => reg.t(q),
                IrOp::Rx(q, t) => reg.rx(q, t),
                IrOp::Ry(q, t) => reg.ry(q, t),
                IrOp::Rz(q, t) => reg.rz(q, t),
                IrOp::Cnot(a, b) => reg.cnot(a, b),
                IrOp::Cz(a, b) => reg.cz(a, b),
                IrOp::Swap(a, b) => reg.swap(a, b),
                IrOp::Measure { qubit, result } => {
                    if probabilities.is_none() {
                        probabilities = Some(reg.probabilities());
                    }
                    let v = reg.measure(qubit, &mut rng);
                    measurements.push((self.result_names[result].clone(), v));
                }
            }
        }
        Ok(RunResult {
            name: self.name.clone(),
            qubits: self.qubit_names.clone(),
            probabilities: probabilities.unwrap_or_else(|| reg.probabilities()),
            measurements,
        })
    }

    /// Export as OpenQASM 3.0 (stdgates). Qubit index i in Killer IR is
    /// `q[i]` in OpenQASM; measurement result slot r is `c[r]`. Note
    /// OpenQASM bit-string display order is hardware/tool dependent —
    /// the mapping here is by index, documented, not by string order.
    pub fn to_openqasm3(&self) -> String {
        let mut s = String::new();
        s.push_str("OPENQASM 3.0;\n");
        s.push_str(&format!("// Killer Quantum IR export: {}\n", self.name));
        s.push_str("include \"stdgates.inc\";\n");
        s.push_str(&format!("qubit[{}] q;\n", self.num_qubits()));
        if !self.result_names.is_empty() {
            s.push_str(&format!("bit[{}] c;\n", self.result_names.len()));
        }
        for op in &self.ops {
            match *op {
                IrOp::H(q) => s.push_str(&format!("h q[{q}];\n")),
                IrOp::X(q) => s.push_str(&format!("x q[{q}];\n")),
                IrOp::Y(q) => s.push_str(&format!("y q[{q}];\n")),
                IrOp::Z(q) => s.push_str(&format!("z q[{q}];\n")),
                IrOp::S(q) => s.push_str(&format!("s q[{q}];\n")),
                IrOp::T(q) => s.push_str(&format!("t q[{q}];\n")),
                IrOp::Rx(q, t) => s.push_str(&format!("rx({t}) q[{q}];\n")),
                IrOp::Ry(q, t) => s.push_str(&format!("ry({t}) q[{q}];\n")),
                IrOp::Rz(q, t) => s.push_str(&format!("rz({t}) q[{q}];\n")),
                IrOp::Cnot(a, b) => s.push_str(&format!("cx q[{a}], q[{b}];\n")),
                IrOp::Cz(a, b) => s.push_str(&format!("cz q[{a}], q[{b}];\n")),
                IrOp::Swap(a, b) => s.push_str(&format!("swap q[{a}], q[{b}];\n")),
                IrOp::Measure { qubit, result } => {
                    s.push_str(&format!("c[{result}] = measure q[{qubit}];\n"))
                }
            }
        }
        s
    }

    /// Optimized copy (see module docs for the exact rewrites).
    pub fn optimized(&self) -> IrCircuit {
        self.optimize_with_stats().0
    }

    pub fn optimize_with_stats(&self) -> (IrCircuit, OptStats) {
        let mut ops = self.ops.clone();
        let mut stats = OptStats {
            gates_before: self.gate_count(),
            ..Default::default()
        };
        // Repeat passes until no rewrite fires (each rewrite shrinks or
        // simplifies the op list, so this terminates).
        loop {
            match rewrite_once(&mut ops) {
                Some(Rewrite::Cancelled) => stats.cancelled_pairs += 1,
                Some(Rewrite::Merged) => stats.merged_pairs += 1,
                None => break,
            }
        }
        let out = IrCircuit {
            name: self.name.clone(),
            qubit_names: self.qubit_names.clone(),
            result_names: self.result_names.clone(),
            ops,
        };
        stats.gates_after = out.gate_count();
        (out, stats)
    }
}

/// What the optimizer did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptStats {
    pub gates_before: usize,
    pub gates_after: usize,
    /// Self-inverse pairs removed (H·H, CNOT·CNOT, ...).
    pub cancelled_pairs: usize,
    /// Pairs merged into one gate (rotations, S·S→Z, T·T→S).
    pub merged_pairs: usize,
}

enum Rewrite {
    Cancelled,
    Merged,
}

/// If `a` followed by `b` (with only commuting ops between) simplifies,
/// return the replacement op, or `None` inside `Some` for full cancel.
/// Outer `None` = no rewrite for this pair.
fn pair_rewrite(a: &IrOp, b: &IrOp) -> Option<Option<IrOp>> {
    use IrOp::*;
    let cancel = Some(None);
    match (*a, *b) {
        (H(x), H(y)) | (X(x), X(y)) | (Y(x), Y(y)) | (Z(x), Z(y)) if x == y => cancel,
        (Cnot(a1, b1), Cnot(a2, b2)) if a1 == a2 && b1 == b2 => cancel,
        (Cz(a1, b1), Cz(a2, b2)) if (a1 == a2 && b1 == b2) || (a1 == b2 && b1 == a2) => cancel,
        (Swap(a1, b1), Swap(a2, b2)) if (a1 == a2 && b1 == b2) || (a1 == b2 && b1 == a2) => cancel,
        (S(x), S(y)) if x == y => Some(Some(Z(x))),
        (T(x), T(y)) if x == y => Some(Some(S(x))),
        (Rx(x, t1), Rx(y, t2)) if x == y => Some(merged_rotation(Rx(x, t1 + t2), t1 + t2)),
        (Ry(x, t1), Ry(y, t2)) if x == y => Some(merged_rotation(Ry(x, t1 + t2), t1 + t2)),
        (Rz(x, t1), Rz(y, t2)) if x == y => Some(merged_rotation(Rz(x, t1 + t2), t1 + t2)),
        _ => None,
    }
}

fn merged_rotation(op: IrOp, total: f64) -> Option<IrOp> {
    // Multiple of 2π = identity up to global phase (unobservable here).
    let turns = total / std::f64::consts::TAU;
    if (turns - turns.round()).abs() < 1e-12 {
        None
    } else {
        Some(op)
    }
}

/// One peephole rewrite anywhere in `ops`; true if one fired.
fn rewrite_once(ops: &mut Vec<IrOp>) -> Option<Rewrite> {
    for i in 0..ops.len() {
        if ops[i].is_measure() {
            continue;
        }
        for j in (i + 1)..ops.len() {
            if ops[j].is_measure() {
                break; // never rewrite across a measurement
            }
            if let Some(replacement) = pair_rewrite(&ops[i], &ops[j]) {
                // All ops between i and j must commute with both: they
                // act on disjoint qubits (checked incrementally below).
                let cancelled = replacement.is_none();
                ops.remove(j);
                match replacement {
                    Some(op) => ops[i] = op,
                    None => {
                        ops.remove(i);
                    }
                }
                return Some(if cancelled { Rewrite::Cancelled } else { Rewrite::Merged });
            }
            // If ops[j] shares a qubit with ops[i], it blocks any
            // later pairing for i (it does not commute in general).
            if ops[j].touches(&ops[i]) {
                break;
            }
        }
    }
    None
}

/// Lower parsed Killer syntax into IR.
impl From<&Circuit> for IrCircuit {
    fn from(c: &Circuit) -> Self {
        let mut ir = IrCircuit {
            name: c.name.clone(),
            qubit_names: c.qubits.clone(),
            result_names: Vec::new(),
            ops: Vec::new(),
        };
        for op in &c.ops {
            match op {
                Op::Gate1 { name, qubit } => ir.ops.push(match name.as_str() {
                    "H" => IrOp::H(*qubit),
                    "X" => IrOp::X(*qubit),
                    "Y" => IrOp::Y(*qubit),
                    "Z" => IrOp::Z(*qubit),
                    "S" => IrOp::S(*qubit),
                    "T" => IrOp::T(*qubit),
                    _ => unreachable!("parser only emits known gates"),
                }),
                Op::Rotate { name, qubit, angle } => ir.ops.push(match name.as_str() {
                    "RX" => IrOp::Rx(*qubit, *angle),
                    "RY" => IrOp::Ry(*qubit, *angle),
                    "RZ" => IrOp::Rz(*qubit, *angle),
                    _ => unreachable!("parser only emits known gates"),
                }),
                Op::Gate2 { name, a, b } => ir.ops.push(match name.as_str() {
                    "CNOT" => IrOp::Cnot(*a, *b),
                    "CZ" => IrOp::Cz(*a, *b),
                    "SWAP" => IrOp::Swap(*a, *b),
                    _ => unreachable!("parser only emits known gates"),
                }),
                Op::Measure { qubit, result } => {
                    let slot = ir.result_names.len();
                    ir.result_names.push(result.clone());
                    ir.ops.push(IrOp::Measure { qubit: *qubit, result: slot });
                }
            }
        }
        ir
    }
}

impl Circuit {
    /// Lower this parsed circuit into Killer Quantum IR.
    pub fn to_ir(&self) -> IrCircuit {
        IrCircuit::from(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse;
    use std::f64::consts::PI;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }
    fn probs(c: &IrCircuit) -> Vec<f64> {
        c.run(1).unwrap().probabilities
    }
    fn assert_same_probs(a: &IrCircuit, b: &IrCircuit) {
        let (pa, pb) = (probs(a), probs(b));
        assert_eq!(pa.len(), pb.len());
        for (x, y) in pa.iter().zip(&pb) {
            assert!(close(*x, *y), "{pa:?} vs {pb:?}");
        }
    }

    #[test]
    fn bell_syntax_lowers_to_ir_and_runs() {
        let c = parse(
            "quantum circuit BellPair { qubit q0 qubit q1 H(q0) CNOT(q0,q1)
             measure q0 -> r0 measure q1 -> r1 }",
        )
        .unwrap();
        let ir = c.to_ir();
        assert_eq!(ir.num_qubits(), 2);
        assert_eq!(ir.gate_count(), 2);
        assert_eq!(ir.depth(), 3); // H, CNOT, measure layers
        let r = ir.run(42).unwrap();
        assert!(close(r.probabilities[0], 0.5));
        assert!(close(r.probabilities[3], 0.5));
        assert_eq!(r.measurements[0].1, r.measurements[1].1);
    }

    #[test]
    fn openqasm3_export_bell_and_rotations() {
        let ir = IrCircuit::new("BellPair", 2)
            .push(IrOp::H(0))
            .push(IrOp::Cnot(0, 1))
            .push(IrOp::Rz(1, PI / 2.0))
            .measure(0, "r0")
            .measure(1, "r1");
        let qasm = ir.to_openqasm3();
        assert!(qasm.starts_with("OPENQASM 3.0;\n"), "{qasm}");
        assert!(qasm.contains("include \"stdgates.inc\";"));
        assert!(qasm.contains("qubit[2] q;"));
        assert!(qasm.contains("bit[2] c;"));
        assert!(qasm.contains("h q[0];"));
        assert!(qasm.contains("cx q[0], q[1];"));
        assert!(qasm.contains("rz(1.5707963267948966) q[1];"), "{qasm}");
        assert!(qasm.contains("c[0] = measure q[0];"));
        assert!(qasm.contains("c[1] = measure q[1];"));
        // Gate order preserved: h before cx before measure.
        assert!(qasm.find("h q[0]").unwrap() < qasm.find("cx").unwrap());
        assert!(qasm.find("cx").unwrap() < qasm.find("measure").unwrap());
    }

    #[test]
    fn optimizer_cancels_self_inverse_pairs() {
        // H-H, X-X, CNOT-CNOT all cancel; one H survives.
        let ir = IrCircuit::new("C", 2)
            .push(IrOp::H(0))
            .push(IrOp::H(0))
            .push(IrOp::X(1))
            .push(IrOp::Cnot(0, 1))
            .push(IrOp::Cnot(0, 1))
            .push(IrOp::X(1))
            .push(IrOp::H(1));
        let (opt, stats) = ir.optimize_with_stats();
        assert_eq!(stats.gates_before, 7);
        assert_eq!(stats.gates_after, 1);
        assert_eq!(stats.cancelled_pairs, 3);
        assert_eq!(opt.ops, [IrOp::H(1)]);
        assert_same_probs(&ir, &opt);
    }

    #[test]
    fn optimizer_cancels_across_disjoint_qubits_not_measure() {
        // H(0) ... X(1) ... H(0): X(1) commutes, pair cancels.
        let ir = IrCircuit::new("C", 2)
            .push(IrOp::H(0))
            .push(IrOp::X(1))
            .push(IrOp::H(0));
        let opt = ir.optimized();
        assert_eq!(opt.ops, [IrOp::X(1)]);
        assert_same_probs(&ir, &opt);
        // Across a measurement: must NOT cancel.
        let ir = IrCircuit::new("C", 1)
            .push(IrOp::H(0))
            .measure(0, "r")
            .push(IrOp::H(0));
        assert_eq!(ir.optimized().gate_count(), 2);
        // Blocked by a non-commuting gate on the same qubit.
        let ir = IrCircuit::new("C", 1)
            .push(IrOp::H(0))
            .push(IrOp::X(0))
            .push(IrOp::H(0));
        assert_eq!(ir.optimized().gate_count(), 3);
    }

    #[test]
    fn optimizer_merges_rotations_and_phases() {
        let ir = IrCircuit::new("C", 1)
            .push(IrOp::Ry(0, 0.3))
            .push(IrOp::Ry(0, 0.4))
            .push(IrOp::Rz(0, PI))
            .push(IrOp::Rz(0, PI)) // total 2π -> dropped
            .push(IrOp::T(0))
            .push(IrOp::T(0)) // -> S
            .push(IrOp::S(0)); // S·S -> Z
        let (opt, stats) = ir.optimize_with_stats();
        assert_eq!(stats.gates_before, 7);
        assert_eq!(opt.ops.len(), 2, "{:?}", opt.ops);
        assert!(matches!(opt.ops[0], IrOp::Ry(0, t) if close(t, 0.7)));
        assert_eq!(opt.ops[1], IrOp::Z(0));
        assert_same_probs(&ir, &opt);
    }

    #[test]
    fn optimizer_preserves_random_circuit_probabilities() {
        // Deterministic pseudo-random circuit with planted cancellations.
        let mut rng = Rng::new(2024);
        let mut ir = IrCircuit::new("Rand", 4);
        for _ in 0..120 {
            let q = (rng.next_u64() % 4) as usize;
            ir.ops.push(match rng.next_u64() % 8 {
                0 => IrOp::H(q),
                1 => IrOp::X(q),
                2 => IrOp::Ry(q, rng.next_f64()),
                3 => IrOp::Rz(q, rng.next_f64()),
                4 => IrOp::T(q),
                5 => IrOp::Cnot(q, (q + 1) % 4),
                6 => IrOp::Cz(q, (q + 2) % 4),
                _ => IrOp::S(q),
            });
        }
        // Planted: H(0) X(3)... wait X(3) may not commute past random
        // ops; plant adjacent pairs at the end instead.
        ir.ops.push(IrOp::H(0));
        ir.ops.push(IrOp::H(0));
        ir.ops.push(IrOp::Rx(1, 0.25));
        ir.ops.push(IrOp::Rx(1, 0.25));
        let (opt, stats) = ir.optimize_with_stats();
        assert!(stats.gates_after < stats.gates_before, "{stats:?}");
        assert_same_probs(&ir, &opt);
    }

    #[test]
    fn validate_rejects_bad_ir() {
        assert!(IrCircuit::new("C", 0).validate().is_err());
        assert!(IrCircuit::new("C", 2).push(IrOp::H(5)).validate().is_err());
        assert!(IrCircuit::new("C", 2).push(IrOp::Cnot(1, 1)).validate().is_err());
        assert!(IrCircuit::new("C", 1).push(IrOp::Rx(0, f64::NAN)).validate().is_err());
        assert!(IrCircuit::new("C", 2).push(IrOp::H(0)).validate().is_ok());
        // run() surfaces the error instead of panicking.
        assert!(IrCircuit::new("C", 2).push(IrOp::H(9)).run(1).is_err());
    }
}
