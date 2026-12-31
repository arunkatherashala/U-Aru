//! Quantum algorithms on Killer Quantum: Grover search, QFT, Shor.
//!
//! Two forms, both honest about what they are:
//! - [`grover_search`]: general n-qubit Grover on the simulator. The
//!   oracle is a phase flip of the marked basis state and diffusion is
//!   H/X + phase flip of |11..1> + X/H — exact simulator operations,
//!   NOT decomposed into a hardware gate set (a real device would need
//!   a multi-controlled-Z decomposition or an oracle circuit for the
//!   actual problem).
//! - [`grover_ir_2qubit`]: the 4-item case as real Killer Quantum IR
//!   gates only (X flips + CZ oracle + CZ diffusion), exportable to
//!   OpenQASM 3. The same circuit in Killer syntax is
//!   `examples/quantum_grover.killer`.

use crate::ir::{IrCircuit, IrOp};
use crate::{Register, Rng};

/// Optimal Grover iterations for one marked item among `n_items`:
/// round(π/(4θ) − 1/2) with θ = asin(1/√N) (≈ π/4·√N for large N),
/// at least 1. More iterations than this *reduce*
/// the success probability (amplitude rotates past the marked state).
pub fn grover_iterations(n_items: usize) -> usize {
    assert!(n_items >= 2, "need at least 2 items");
    let theta = (1.0 / (n_items as f64).sqrt()).asin();
    let k = (std::f64::consts::PI / (4.0 * theta) - 0.5).round() as usize;
    k.max(1)
}

/// Grover search over 2^`num_qubits` items for basis index `marked`.
/// Returns the final register; P(marked) is high (see tests) but not
/// exactly 1 except for the 4-item case.
pub fn grover_search(num_qubits: usize, marked: usize) -> Register {
    let n_items = 1usize << num_qubits;
    assert!(marked < n_items, "marked {marked} out of range for {num_qubits} qubits");
    let mut reg = Register::new(num_qubits);
    for q in 0..num_qubits {
        reg.h(q);
    }
    for _ in 0..grover_iterations(n_items) {
        // Oracle: flip phase of the marked state.
        reg.flip_phase(marked);
        // Diffusion: reflect about the mean,
        // H^⊗n X^⊗n (phase flip |11..1>) X^⊗n H^⊗n
        // (= -(2|s><s| - I); global sign is unobservable).
        for q in 0..num_qubits {
            reg.h(q);
            reg.x(q);
        }
        reg.flip_phase(n_items - 1);
        for q in 0..num_qubits {
            reg.x(q);
            reg.h(q);
        }
    }
    reg
}

/// 2-qubit (4-item) Grover as pure IR gates: oracle marks `marked`
/// (0..=3) with X flips around a CZ; diffusion is H X CZ X H per qubit.
/// One iteration finds the marked item with probability exactly 1.
pub fn grover_ir_2qubit(marked: usize) -> IrCircuit {
    assert!(marked < 4, "marked must be 0..=3, got {marked}");
    let mut ir = IrCircuit::new("Grover4", 2);
    ir.ops.push(IrOp::H(0));
    ir.ops.push(IrOp::H(1));
    // Oracle: flip qubits where marked has 0, CZ, flip back.
    for q in 0..2 {
        if (marked >> q) & 1 == 0 {
            ir.ops.push(IrOp::X(q));
        }
    }
    ir.ops.push(IrOp::Cz(0, 1));
    for q in 0..2 {
        if (marked >> q) & 1 == 0 {
            ir.ops.push(IrOp::X(q));
        }
    }
    // Diffusion.
    for q in 0..2 {
        ir.ops.push(IrOp::H(q));
        ir.ops.push(IrOp::X(q));
    }
    ir.ops.push(IrOp::Cz(0, 1));
    for q in 0..2 {
        ir.ops.push(IrOp::X(q));
        ir.ops.push(IrOp::H(q));
    }
    ir.measure(0, "r0").measure(1, "r1")
}

/// Quantum Fourier transform on a subregister.
///
/// Convention (matches `Register`: qubit 0 = LSB): `qubits[k]` holds
/// bit k of the subregister value, i.e. `qubits[0]` is the least
/// significant bit. With N = 2^len(qubits):
///   QFT|x> = (1/√N) Σ_y e^{2πi·x·y/N} |y>
/// Other qubits in the register are untouched (they may be entangled
/// spectators). Gate circuit only: H + controlled-phase + reversal
/// SWAPs, O(n²) gates — the same circuit hardware would run.
/// Panics on duplicate/out-of-range qubits; empty slice is a no-op.
pub fn qft(reg: &mut Register, qubits: &[usize]) {
    check_qubits(reg, qubits);
    let n = qubits.len();
    // Process position p from high to low: H(qubits[p]) contributes
    // the x_p/2 phase term, controlled phases from lower positions
    // m < p (still in basis states) contribute x_m/2^{p-m+1}. The
    // resulting product state is bit-reversed, fixed by the SWAPs.
    for p in (0..n).rev() {
        reg.h(qubits[p]);
        for m in 0..p {
            let theta = std::f64::consts::TAU / (1usize << (p - m + 1)) as f64;
            reg.cp(qubits[m], qubits[p], theta);
        }
    }
    for p in 0..n / 2 {
        reg.swap(qubits[p], qubits[n - 1 - p]);
    }
}

/// Inverse QFT: exact reverse of [`qft`] (SWAPs, then negated
/// controlled phases and H in reverse order). This is the transform
/// Shor's period finding applies before measuring the counting
/// register.
pub fn inverse_qft(reg: &mut Register, qubits: &[usize]) {
    check_qubits(reg, qubits);
    let n = qubits.len();
    for p in 0..n / 2 {
        reg.swap(qubits[p], qubits[n - 1 - p]);
    }
    for p in 0..n {
        for m in (0..p).rev() {
            let theta = std::f64::consts::TAU / (1usize << (p - m + 1)) as f64;
            reg.cp(qubits[m], qubits[p], -theta);
        }
        reg.h(qubits[p]);
    }
}

/// Short alias for [`inverse_qft`].
pub fn iqft(reg: &mut Register, qubits: &[usize]) {
    inverse_qft(reg, qubits);
}

fn check_qubits(reg: &Register, qubits: &[usize]) {
    for (i, &q) in qubits.iter().enumerate() {
        assert!(q < reg.num_qubits(), "qubit {q} out of range (n={})", reg.num_qubits());
        assert!(!qubits[..i].contains(&q), "duplicate qubit {q} in subregister");
    }
}

/// Result of a successful Shor factoring run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShorResult {
    pub n: usize,
    pub a: usize,
    /// Period r of a^x mod n found by quantum period finding
    /// (0 when gcd(a, n) already gave a factor classically).
    pub period: usize,
    /// Nontrivial factors (p, q) with p * q = n, p <= q.
    pub factors: (usize, usize),
    /// Counting-register measurement y (≈ k·2^t / r) on the
    /// successful attempt; 0 on the classical-gcd shortcut.
    pub measured: usize,
    pub counting_qubits: usize,
    /// Attempts used, including the successful one (measurement is
    /// probabilistic; y=0 or an odd/unlucky period means retry).
    pub attempts: usize,
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn modpow(mut base: usize, mut exp: usize, modulus: usize) -> usize {
    let mut acc = 1usize % modulus;
    base %= modulus;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc * base % modulus;
        }
        base = base * base % modulus;
        exp >>= 1;
    }
    acc
}

/// Denominator of the best continued-fraction convergent of y/q with
/// denominator <= max_den (Shor's classical post-processing step).
fn continued_fraction_denominator(y: usize, q: usize, max_den: usize) -> usize {
    // Convergents p_k/q_k via the standard recurrence on y/q.
    let (mut num, mut den) = (y, q);
    let (mut p_prev, mut p_cur) = (0usize, 1usize);
    let (mut q_prev, mut q_cur) = (1usize, 0usize);
    let mut best = 1usize;
    loop {
        if den == 0 {
            break;
        }
        let a = num / den;
        let p_next = a * p_cur + p_prev;
        let q_next = a * q_cur + q_prev;
        if q_next > max_den {
            break;
        }
        best = q_next;
        (p_prev, p_cur) = (p_cur, p_next);
        (q_prev, q_cur) = (q_cur, q_next);
        (num, den) = (den, num % den);
        if num == 0 {
            break;
        }
    }
    best
}

/// Shor factoring of `n` with base `a` and `counting_qubits` counting
/// qubits, on the simulator. Returns `None` if no attempt in 16 tries
/// yields factors (e.g. a ≡ -1 mod n, whose period gives no factor).
///
/// Honest limits — read before quoting this as "Shor implemented":
/// - The counting register, H layer, inverse QFT and measurement are
///   real gates. The controlled modular exponentiation
///   |j>|y> -> |j>|a^j·y mod n> is applied as a **simulator basis
///   permutation** ([`Register::apply_basis_permutation`]), not
///   decomposed into a reversible-arithmetic gate circuit. On
///   hardware that decomposition is most of Shor's circuit cost.
/// - Like all state-vector simulation this is exponential in qubit
///   count; it factors toy numbers (15, 21, ...) for education and
///   verification, nothing cryptographic.
/// - Period recovery is the real classical part: continued fractions
///   on measured y/2^t, candidate multiples checked, factors from
///   gcd(a^{r/2} ± 1, n). Measurement is seeded/deterministic.
pub fn shor_factor(n: usize, a: usize, counting_qubits: usize, seed: u64) -> Option<ShorResult> {
    assert!(n >= 4, "n must be >= 4, got {n}");
    assert!((2..n).contains(&a), "a must be in 2..n, got a={a} n={n}");
    assert!(counting_qubits >= 2, "need at least 2 counting qubits");
    let g = gcd(a, n);
    if g > 1 {
        let (p, q) = (g.min(n / g), g.max(n / g));
        return Some(ShorResult {
            n,
            a,
            period: 0,
            factors: (p, q),
            measured: 0,
            counting_qubits,
            attempts: 0,
        });
    }
    // Work register holds values mod n: enough qubits for n-1.
    let work_qubits = (usize::BITS - (n - 1).leading_zeros()) as usize;
    let t = counting_qubits;
    assert!(t + work_qubits <= 30, "register too large: {t}+{work_qubits} qubits");
    let counting: Vec<usize> = (0..t).collect();
    let work_base = t;

    for attempt in 1..=16usize {
        let mut reg = Register::new(t + work_qubits);
        // Work register |1>; counting register uniform superposition.
        reg.x(work_base);
        for &q in &counting {
            reg.h(q);
        }
        // Controlled multiply by a^{2^j} mod n for counting qubit j,
        // as a basis permutation (see honest-limits doc above).
        // Work values >= n are left alone (never populated from |1>
        // when gcd(a,n)=1, but the permutation must stay bijective).
        for j in 0..t {
            let mult = modpow(a, 1usize << j, n);
            let control_bit = 1usize << j;
            let work_mask = ((1usize << work_qubits) - 1) << work_base;
            let perm: Vec<usize> = (0..reg.amplitudes().len())
                .map(|idx| {
                    if idx & control_bit == 0 {
                        idx
                    } else {
                        let y = (idx & work_mask) >> work_base;
                        let y2 = if y < n { mult * y % n } else { y };
                        (idx & !work_mask) | (y2 << work_base)
                    }
                })
                .collect();
            reg.apply_basis_permutation(&perm);
        }
        inverse_qft(&mut reg, &counting);
        // Measure counting qubits; bit j of y is counting qubit j.
        let mut rng = Rng::new(seed.wrapping_add((attempt as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        let mut y = 0usize;
        for (j, &q) in counting.iter().enumerate() {
            y |= (reg.measure(q, &mut rng) as usize) << j;
        }
        if y == 0 {
            continue; // No period information; retry.
        }
        // Continued fractions: y/2^t ≈ k/r. The convergent may give a
        // divisor of r (when k/r reduces), so check multiples too.
        let denom = continued_fraction_denominator(y, 1usize << t, n);
        let mut period = None;
        let mut cand = denom;
        while cand <= n {
            if modpow(a, cand, n) == 1 {
                period = Some(cand);
                break;
            }
            cand += denom;
        }
        let Some(r) = period else { continue };
        if r % 2 == 1 {
            continue; // Odd period: no factor from this attempt.
        }
        let x = modpow(a, r / 2, n);
        if x == n - 1 {
            continue; // a^{r/2} ≡ -1: gcds are trivial; retry.
        }
        let p = gcd(x + 1, n);
        let q = gcd(x.wrapping_sub(1), n);
        if p > 1 && p < n && q > 1 && q < n && p * q == n {
            return Some(ShorResult {
                n,
                a,
                period: r,
                factors: (p.min(q), p.max(q)),
                measured: y,
                counting_qubits: t,
                attempts: attempt,
            });
        }
    }
    None
}

/// Demo: factor 15 with a=7 (period 4), 8 counting qubits + 4 work
/// qubits. Panics if 16 seeded attempts all fail (should not happen
/// for a=7; most measurements give y ∈ {64, 128, 192} of 256).
pub fn shor_factor_15(seed: u64) -> ShorResult {
    shor_factor(15, 7, 8, seed).expect("Shor factor 15 with a=7 must succeed within 16 attempts")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse;
    use crate::{Complex, Rng};

    #[test]
    fn iteration_counts() {
        assert_eq!(grover_iterations(4), 1);
        assert_eq!(grover_iterations(8), 2);
        assert_eq!(grover_iterations(16), 3);
        assert_eq!(grover_iterations(1024), 25);
    }

    #[test]
    fn grover_4_items_exact() {
        for marked in 0..4 {
            let p = grover_search(2, marked).probabilities();
            assert!((p[marked] - 1.0).abs() < 1e-9, "marked={marked} p={p:?}");
        }
    }

    #[test]
    fn grover_8_and_16_items_high_probability() {
        // Theory: 8 items, 2 iters -> sin^2(5θ), θ=asin(1/√8) ≈ 0.945.
        let p = grover_search(3, 5).probabilities();
        assert!(p[5] > 0.94, "p[5]={}", p[5]);
        assert!(p.iter().enumerate().all(|(i, &x)| i == 5 || x < p[5]));
        // Theory: 16 items, 3 iters -> sin^2(7θ), θ=asin(1/4) ≈ 0.961.
        let p = grover_search(4, 9).probabilities();
        assert!(p[9] > 0.96, "p[9]={}", p[9]);
        // 64 items, 6 iters -> ≈ 0.997.
        let p = grover_search(6, 42).probabilities();
        assert!(p[42] > 0.99, "p[42]={}", p[42]);
    }

    #[test]
    fn grover_measurement_finds_marked() {
        // Seeded shots: marked item dominates measurement outcomes.
        let mut rng = Rng::new(7);
        let mut found = 0;
        for _ in 0..500 {
            let mut reg = grover_search(4, 9);
            if reg.measure_all(&mut rng) == 9 {
                found += 1;
            }
        }
        assert!(found > 450, "found {found}/500 (expect ~480)");
    }

    #[test]
    fn grover_ir_2qubit_all_marked_and_qasm() {
        for marked in 0..4 {
            let ir = grover_ir_2qubit(marked);
            let r = ir.run(3).unwrap();
            assert!(
                (r.probabilities[marked] - 1.0).abs() < 1e-9,
                "marked={marked} p={:?}",
                r.probabilities
            );
            // Measurement bits reconstruct the marked index.
            let idx = (r.measurements[0].1 as usize) | ((r.measurements[1].1 as usize) << 1);
            assert_eq!(idx, marked);
        }
        let qasm = grover_ir_2qubit(3).to_openqasm3();
        assert!(qasm.contains("cz q[0], q[1];"), "{qasm}");
    }

    #[test]
    fn grover_killer_syntax_example() {
        // Same 4-item Grover (marked |11>) in simple Killer syntax.
        let src = include_str!("../../../examples/quantum_grover.killer");
        let circuit = parse(src).unwrap();
        let r = circuit.run(42);
        assert!((r.probabilities[0b11] - 1.0).abs() < 1e-9, "{:?}", r.probabilities);
        // And via IR lowering + optimizer, probabilities unchanged.
        let ir = circuit.to_ir();
        let opt = ir.optimized();
        let ro = opt.run(42).unwrap();
        assert!((ro.probabilities[0b11] - 1.0).abs() < 1e-9);
    }

    fn assert_amp_close(actual: Complex, expected: Complex) {
        assert!(
            (actual.re - expected.re).abs() < 1e-9 && (actual.im - expected.im).abs() < 1e-9,
            "amp {actual:?} != expected {expected:?}"
        );
    }

    /// DFT definition check: QFT|x> amplitude at y is e^{2πixy/N}/√N.
    fn assert_qft_of_basis(n: usize, x: usize) {
        let mut reg = Register::new(n);
        for q in 0..n {
            if (x >> q) & 1 == 1 {
                reg.x(q);
            }
        }
        qft(&mut reg, &(0..n).collect::<Vec<_>>());
        let big_n = (1usize << n) as f64;
        for y in 0..(1usize << n) {
            let expected =
                Complex::from_polar(1.0 / big_n.sqrt(), std::f64::consts::TAU * (x * y) as f64 / big_n);
            assert_amp_close(reg.amplitudes()[y], expected);
        }
    }

    #[test]
    fn qft_known_transforms() {
        // |0> -> uniform real superposition.
        assert_qft_of_basis(2, 0);
        // |1> on 2 qubits: amps (1, i, -1, -i)/2 at y=0,1,2,3.
        let mut reg = Register::new(2);
        reg.x(0);
        qft(&mut reg, &[0, 1]);
        assert_amp_close(reg.amplitudes()[0], Complex::new(0.5, 0.0));
        assert_amp_close(reg.amplitudes()[1], Complex::new(0.0, 0.5));
        assert_amp_close(reg.amplitudes()[2], Complex::new(-0.5, 0.0));
        assert_amp_close(reg.amplitudes()[3], Complex::new(0.0, -0.5));
        // Full DFT matrix check, 3 qubits, several inputs.
        for x in [1usize, 3, 5, 7] {
            assert_qft_of_basis(3, x);
        }
        // 1-qubit QFT is H.
        assert_qft_of_basis(1, 1);
    }

    #[test]
    fn qft_on_subregister_with_spectator() {
        // Subregister qubits [0, 2] (q0=LSB), spectator q1=1.
        // Sub value x=1 -> amps 1/2, i/2, -1/2, -i/2 at basis
        // indices 0b010, 0b011, 0b110, 0b111; all else zero.
        let mut reg = Register::new(3);
        reg.x(0);
        reg.x(1);
        qft(&mut reg, &[0, 2]);
        assert_amp_close(reg.amplitudes()[0b010], Complex::new(0.5, 0.0));
        assert_amp_close(reg.amplitudes()[0b011], Complex::new(0.0, 0.5));
        assert_amp_close(reg.amplitudes()[0b110], Complex::new(-0.5, 0.0));
        assert_amp_close(reg.amplitudes()[0b111], Complex::new(0.0, -0.5));
        for i in [0b000, 0b001, 0b100, 0b101] {
            assert_amp_close(reg.amplitudes()[i], Complex::ZERO);
        }
    }

    #[test]
    fn qft_inverse_roundtrip_random_state() {
        let mut rng = Rng::new(555);
        let mut reg = Register::new(5);
        for _ in 0..60 {
            let q = (rng.next_u64() % 5) as usize;
            match rng.next_u64() % 4 {
                0 => reg.h(q),
                1 => reg.ry(q, rng.next_f64() * 3.0),
                2 => reg.rz(q, rng.next_f64() * 3.0),
                _ => reg.cnot(q, (q + 1) % 5),
            }
        }
        let before: Vec<Complex> = reg.amplitudes().to_vec();
        // Whole register and a non-contiguous subset both roundtrip.
        qft(&mut reg, &[0, 1, 2, 3, 4]);
        inverse_qft(&mut reg, &[0, 1, 2, 3, 4]);
        for (a, b) in reg.amplitudes().iter().zip(&before) {
            assert_amp_close(*a, *b);
        }
        qft(&mut reg, &[1, 3, 4]);
        iqft(&mut reg, &[1, 3, 4]);
        for (a, b) in reg.amplitudes().iter().zip(&before) {
            assert_amp_close(*a, *b);
        }
    }

    #[test]
    fn continued_fraction_denominators() {
        // y/256 = 192/256 = 3/4 -> r=4; 64/256=1/4 -> 4;
        // 128/256=1/2 -> 2 (a divisor of the period, multiples checked).
        assert_eq!(continued_fraction_denominator(192, 256, 15), 4);
        assert_eq!(continued_fraction_denominator(64, 256, 15), 4);
        assert_eq!(continued_fraction_denominator(128, 256, 15), 2);
    }

    #[test]
    fn shor_factors_15() {
        for seed in [1u64, 7, 42, 12345] {
            let r = shor_factor_15(seed);
            assert_eq!(r.factors, (3, 5), "seed={seed} result={r:?}");
            assert_eq!(r.period, 4, "7^4=2401=1 mod 15, seed={seed}");
            assert_eq!(r.factors.0 * r.factors.1, 15);
            // Period 4 with 256 counting states: y is a multiple of 64.
            assert_eq!(r.measured % 64, 0, "measured={}", r.measured);
            assert_ne!(r.measured, 0);
        }
        // Other bases: a=2 (period 4), a=11 (period 2).
        let r = shor_factor(15, 2, 8, 42).unwrap();
        assert_eq!(r.factors, (3, 5));
        assert_eq!(r.period, 4);
        let r = shor_factor(15, 11, 8, 42).unwrap();
        assert_eq!(r.factors, (3, 5));
        assert_eq!(r.period, 2);
        // gcd shortcut: a=6 shares factor 3 with 15.
        let r = shor_factor(15, 6, 8, 42).unwrap();
        assert_eq!(r.factors, (3, 5));
        assert_eq!(r.period, 0);
    }

    #[test]
    fn shor_unlucky_base_returns_none() {
        // a=14 ≡ -1 mod 15: period 2 but a^{r/2} ≡ -1, so gcds are
        // trivial every attempt — honest None, not a fake factor.
        assert!(shor_factor(15, 14, 8, 42).is_none());
    }
}
