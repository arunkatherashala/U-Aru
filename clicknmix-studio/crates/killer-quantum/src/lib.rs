//! Killer Quantum — Phase 1: state-vector quantum simulator.
//!
//! Own core, no external dependencies. A register of `n` qubits is a
//! vector of `2^n` complex amplitudes. Qubit 0 is the least-significant
//! bit of the basis index. Gates are applied in place.
//!
//! Honest limits: exact state-vector simulation is exponential — memory
//! doubles per qubit (16 bytes/amplitude: 20 qubits = 16 MB, 30 qubits
//! = 16 GB). This is a classical simulator, not quantum hardware.
//!
//! Parallelism: gate application splits the state vector across
//! `std::thread` scoped threads (no external deps, no `unsafe`).
//! Every gate here acts on disjoint amplitude pairs (or single
//! amplitudes, for diagonal gates), and the split gives each thread
//! pairs no other thread touches, so parallel results are bit-for-bit
//! identical to single-threaded ones. Threads only engage above
//! [`PAR_MIN_AMPS`] amplitudes, where spawning pays for itself.
//! Reductions (`prob_one`, measurement) stay serial so their
//! floating-point summation order never changes with thread count.

pub mod algorithms;
pub mod ir;
pub mod noise;
pub mod provider;
pub mod qasm;
pub mod syntax;
pub use algorithms::{
    grover_ir_2qubit, grover_iterations, grover_search, inverse_qft, iqft, qft, shor_factor,
    shor_factor_15, ShorResult,
};
pub use ir::{IrCircuit, IrError, IrOp, OptStats};
pub use noise::{DensityMatrix, MitigationError, NoiseModel, ZneMethod};
pub use provider::{
    doctor_from_env, doctor_from_lookup, provider_from_env, provider_from_lookup, BackendKind,
    DoctorCheck, DoctorReport, ExternalCommandProvider, ExternalConfig, JobId, JobRequest,
    JobResult, JobStatus, JobSubmission, ProviderCapabilities, ProviderError, QuantumProvider,
    SimulatorProvider,
};
pub use qasm::{parse_openqasm, parse_openqasm_named, QasmError};
pub use syntax::{parse, parse_program, run_source, Circuit, Op, ParseError, RunResult};

use std::f64::consts::FRAC_1_SQRT_2;
use std::ops::{Add, Mul, Neg, Sub};

/// Complex number (f64 pair), no external deps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };
    pub const I: Self = Self { re: 0.0, im: 1.0 };
    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    pub fn from_polar(r: f64, theta: f64) -> Self {
        Self::new(r * theta.cos(), r * theta.sin())
    }
    pub fn norm_sqr(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    pub fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }
}
impl Sub for Complex {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }
}
impl Mul for Complex {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}
impl Mul<f64> for Complex {
    type Output = Self;
    fn mul(self, s: f64) -> Self {
        Self::new(self.re * s, self.im * s)
    }
}
impl Neg for Complex {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.re, -self.im)
    }
}

/// Seeded RNG (xorshift64*) — deterministic measurement for tests/repro.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// 2x2 unitary gate matrix [[a, b], [c, d]].
pub type Gate1 = [[Complex; 2]; 2];

pub fn gate_h() -> Gate1 {
    let s = FRAC_1_SQRT_2;
    [
        [Complex::new(s, 0.0), Complex::new(s, 0.0)],
        [Complex::new(s, 0.0), Complex::new(-s, 0.0)],
    ]
}
pub fn gate_x() -> Gate1 {
    [[Complex::ZERO, Complex::ONE], [Complex::ONE, Complex::ZERO]]
}
pub fn gate_y() -> Gate1 {
    [[Complex::ZERO, -Complex::I], [Complex::I, Complex::ZERO]]
}
pub fn gate_z() -> Gate1 {
    [[Complex::ONE, Complex::ZERO], [Complex::ZERO, -Complex::ONE]]
}
pub fn gate_s() -> Gate1 {
    [[Complex::ONE, Complex::ZERO], [Complex::ZERO, Complex::I]]
}
pub fn gate_t() -> Gate1 {
    let p = std::f64::consts::FRAC_PI_4;
    [
        [Complex::ONE, Complex::ZERO],
        [Complex::ZERO, Complex::from_polar(1.0, p)],
    ]
}
pub fn gate_rx(theta: f64) -> Gate1 {
    let (c, s) = ((theta / 2.0).cos(), (theta / 2.0).sin());
    [
        [Complex::new(c, 0.0), Complex::new(0.0, -s)],
        [Complex::new(0.0, -s), Complex::new(c, 0.0)],
    ]
}
pub fn gate_ry(theta: f64) -> Gate1 {
    let (c, s) = ((theta / 2.0).cos(), (theta / 2.0).sin());
    [
        [Complex::new(c, 0.0), Complex::new(-s, 0.0)],
        [Complex::new(s, 0.0), Complex::new(c, 0.0)],
    ]
}
/// Phase gate P(θ) = diag(1, e^{iθ}).
pub fn gate_p(theta: f64) -> Gate1 {
    [
        [Complex::ONE, Complex::ZERO],
        [Complex::ZERO, Complex::from_polar(1.0, theta)],
    ]
}
pub fn gate_rz(theta: f64) -> Gate1 {
    [
        [Complex::from_polar(1.0, -theta / 2.0), Complex::ZERO],
        [Complex::ZERO, Complex::from_polar(1.0, theta / 2.0)],
    ]
}

/// Below this many amplitudes gate application stays single-threaded:
/// spawning scoped threads per gate would cost more than the gate.
/// 8192 amplitudes = 128 KB of state.
pub const PAR_MIN_AMPS: usize = 8192;

/// Sensible default thread count: available parallelism, capped at 16
/// (state-vector gates are memory-bandwidth bound; more threads than
/// that rarely help and always cost spawn time).
pub fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, 16)
}

/// Apply `f(global_index, amp)` to every amplitude, in parallel when
/// worthwhile. Diagonal gates (CZ, controlled-phase): each amplitude
/// is independent, so plain contiguous chunks are disjoint.
fn par_diag<F>(amps: &mut [Complex], base: usize, threads: usize, f: &F)
where
    F: Fn(usize, &mut Complex) + Sync,
{
    if threads <= 1 || amps.len() <= PAR_MIN_AMPS {
        for (off, amp) in amps.iter_mut().enumerate() {
            f(base + off, amp);
        }
        return;
    }
    let chunk = amps.len().div_ceil(threads);
    let mut chunks: Vec<(usize, &mut [Complex])> = amps
        .chunks_mut(chunk)
        .enumerate()
        .map(|(i, c)| (base + i * chunk, c))
        .collect();
    let (first_off, first) = chunks.remove(0);
    std::thread::scope(|s| {
        for (off, c) in chunks {
            s.spawn(move || {
                for (k, amp) in c.iter_mut().enumerate() {
                    f(off + k, amp);
                }
            });
        }
        for (k, amp) in first.iter_mut().enumerate() {
            f(first_off + k, amp);
        }
    });
}

/// Apply `f(global_i, amp_i, amp_{i|bit})` to every disjoint pair
/// (i, i|bit) with i's `bit` clear. Single-qubit gates and CNOT have
/// exactly this pair structure.
///
/// Safe split without `unsafe`: halve the slice. If the halving bit
/// is not `bit`, every pair lies inside one half — recurse on both
/// halves in parallel. If it is `bit`, pairs are (lo[k], hi[k]) —
/// chunk both halves correspondingly. Invariant: `amps` is an
/// aligned power-of-two block and `bit < amps.len()`, so a pair never
/// straddles the block boundary. Each pair is touched by exactly one
/// thread and computed with the same arithmetic as serial, hence
/// bit-identical results.
fn par_pair<F>(amps: &mut [Complex], base: usize, bit: usize, threads: usize, f: &F)
where
    F: Fn(usize, &mut Complex, &mut Complex) + Sync,
{
    debug_assert!(bit < amps.len() && amps.len().is_power_of_two());
    if threads <= 1 || amps.len() <= PAR_MIN_AMPS {
        for (ci, block) in amps.chunks_mut(bit * 2).enumerate() {
            let (lo, hi) = block.split_at_mut(bit);
            for k in 0..bit {
                f(base + ci * bit * 2 + k, &mut lo[k], &mut hi[k]);
            }
        }
        return;
    }
    let half = amps.len() / 2;
    let (lo, hi) = amps.split_at_mut(half);
    if bit == half {
        let chunk = half.div_ceil(threads);
        let mut pairs: Vec<(usize, &mut [Complex], &mut [Complex])> = lo
            .chunks_mut(chunk)
            .zip(hi.chunks_mut(chunk))
            .enumerate()
            .map(|(i, (l, h))| (base + i * chunk, l, h))
            .collect();
        let (first_off, first_lo, first_hi) = pairs.remove(0);
        std::thread::scope(|s| {
            for (off, l, h) in pairs {
                s.spawn(move || {
                    for k in 0..l.len() {
                        f(off + k, &mut l[k], &mut h[k]);
                    }
                });
            }
            for k in 0..first_lo.len() {
                f(first_off + k, &mut first_lo[k], &mut first_hi[k]);
            }
        });
    } else {
        let t_lo = threads / 2;
        let t_hi = threads - t_lo;
        std::thread::scope(|s| {
            s.spawn(move || par_pair(lo, base, bit, t_lo, f));
            par_pair(hi, base + half, bit, t_hi, f);
        });
    }
}

/// SWAP amplitudes whose indices differ in bits `ba`/`bb` (pairs
/// a=0,b=1 <-> a=1,b=0). Same halving split as [`par_pair`]: if the
/// halving bit is neither, recurse; if it is one of them, partners
/// sit in corresponding chunks of the two halves provided the chunk
/// length is a multiple of twice the other bit (so clearing the
/// other bit stays inside the chunk). When that forces one chunk
/// (swapping the two highest qubits) the gate runs serially — still
/// correct, just not parallel for that one gate.
fn par_swap(amps: &mut [Complex], base: usize, ba: usize, bb: usize, threads: usize) {
    debug_assert!(ba < amps.len() && bb < amps.len() && amps.len().is_power_of_two());
    if threads <= 1 || amps.len() <= PAR_MIN_AMPS {
        for off in 0..amps.len() {
            if off & ba == 0 && off & bb != 0 {
                amps.swap(off, (off | ba) & !bb);
            }
        }
        return;
    }
    let half = amps.len() / 2;
    let (lo, hi) = amps.split_at_mut(half);
    if ba == half || bb == half {
        let other = if ba == half { bb } else { ba };
        let block = other * 2;
        let chunk = half.div_ceil(threads).div_ceil(block) * block;
        let run = |l: &mut [Complex], h: &mut [Complex]| {
            for off in 0..l.len() {
                if off & other != 0 {
                    std::mem::swap(&mut l[off], &mut h[off & !other]);
                }
            }
        };
        if chunk >= half {
            run(lo, hi);
            return;
        }
        let mut pairs: Vec<(&mut [Complex], &mut [Complex])> =
            lo.chunks_mut(chunk).zip(hi.chunks_mut(chunk)).collect();
        let (first_lo, first_hi) = pairs.remove(0);
        std::thread::scope(|s| {
            for (l, h) in pairs {
                s.spawn(move || run(l, h));
            }
            run(first_lo, first_hi);
        });
    } else {
        let t_lo = threads / 2;
        let t_hi = threads - t_lo;
        std::thread::scope(|s| {
            s.spawn(move || par_swap(lo, base, ba, bb, t_lo));
            par_swap(hi, base + half, ba, bb, t_hi);
        });
    }
}

/// Quantum register: exact state vector.
#[derive(Clone, Debug)]
pub struct Register {
    n: usize,
    amps: Vec<Complex>,
    threads: usize,
}

impl Register {
    /// |0...0> on `n` qubits, using [`default_threads`] for large
    /// gates. Panics if n == 0 or n > 30 (memory guard).
    pub fn new(n: usize) -> Self {
        Self::with_threads(n, default_threads())
    }
    /// |0...0> on `n` qubits with an explicit thread count for gate
    /// application (clamped to 1..=64; 1 = fully serial). Results are
    /// identical for every thread count — see module docs.
    pub fn with_threads(n: usize, threads: usize) -> Self {
        assert!((1..=30).contains(&n), "qubits must be 1..=30, got {n}");
        let mut amps = vec![Complex::ZERO; 1usize << n];
        amps[0] = Complex::ONE;
        Self { n, amps, threads: threads.clamp(1, 64) }
    }
    /// Set the thread count for subsequent gates (clamped 1..=64).
    pub fn set_threads(&mut self, threads: usize) -> &mut Self {
        self.threads = threads.clamp(1, 64);
        self
    }
    /// Current thread count for gate application.
    pub fn threads(&self) -> usize {
        self.threads
    }
    pub fn num_qubits(&self) -> usize {
        self.n
    }
    pub fn amplitudes(&self) -> &[Complex] {
        &self.amps
    }
    /// Probability of each basis state |i>.
    pub fn probabilities(&self) -> Vec<f64> {
        self.amps.iter().map(|a| a.norm_sqr()).collect()
    }
    /// P(qubit = 1).
    pub fn prob_one(&self, q: usize) -> f64 {
        self.check(q);
        self.amps
            .iter()
            .enumerate()
            .filter(|(i, _)| (i >> q) & 1 == 1)
            .map(|(_, a)| a.norm_sqr())
            .sum()
    }
    fn check(&self, q: usize) {
        assert!(q < self.n, "qubit {q} out of range (n={})", self.n);
    }

    /// Apply a single-qubit gate (parallel over disjoint pairs when
    /// the register is large enough; see module docs).
    pub fn apply1(&mut self, q: usize, g: Gate1) {
        self.check(q);
        let bit = 1usize << q;
        par_pair(&mut self.amps, 0, bit, self.threads, &|_, a, b| {
            let (x, y) = (*a, *b);
            *a = g[0][0] * x + g[0][1] * y;
            *b = g[1][0] * x + g[1][1] * y;
        });
    }
    pub fn h(&mut self, q: usize) { self.apply1(q, gate_h()); }
    pub fn x(&mut self, q: usize) { self.apply1(q, gate_x()); }
    pub fn y(&mut self, q: usize) { self.apply1(q, gate_y()); }
    pub fn z(&mut self, q: usize) { self.apply1(q, gate_z()); }
    pub fn s(&mut self, q: usize) { self.apply1(q, gate_s()); }
    pub fn t(&mut self, q: usize) { self.apply1(q, gate_t()); }
    pub fn rx(&mut self, q: usize, theta: f64) { self.apply1(q, gate_rx(theta)); }
    pub fn ry(&mut self, q: usize, theta: f64) { self.apply1(q, gate_ry(theta)); }
    pub fn rz(&mut self, q: usize, theta: f64) { self.apply1(q, gate_rz(theta)); }
    /// Phase gate P(θ) = diag(1, e^{iθ}).
    pub fn p(&mut self, q: usize, theta: f64) { self.apply1(q, gate_p(theta)); }

    /// Controlled-NOT: flip `target` when `control` is 1.
    pub fn cnot(&mut self, control: usize, target: usize) {
        self.check(control);
        self.check(target);
        assert_ne!(control, target);
        let (cb, tb) = (1usize << control, 1usize << target);
        par_pair(&mut self.amps, 0, tb, self.threads, &|i, a, b| {
            if i & cb != 0 {
                std::mem::swap(a, b);
            }
        });
    }
    /// Controlled-Z: phase -1 when both qubits are 1. (Exact negation,
    /// not e^{iπ} multiplication, so amplitudes stay bit-exact.)
    pub fn cz(&mut self, a: usize, b: usize) {
        self.check(a);
        self.check(b);
        assert_ne!(a, b);
        let mask = (1usize << a) | (1usize << b);
        par_diag(&mut self.amps, 0, self.threads, &|i, amp| {
            if i & mask == mask {
                *amp = -*amp;
            }
        });
    }
    /// Controlled-phase: multiply by e^{iθ} when both qubits are 1.
    /// Symmetric in `a`/`b` (it is diagonal). CZ is θ=π; QFT uses
    /// θ = 2π/2^k. Inverse is θ negated.
    pub fn controlled_phase(&mut self, a: usize, b: usize, theta: f64) {
        self.check(a);
        self.check(b);
        assert_ne!(a, b);
        let mask = (1usize << a) | (1usize << b);
        let phase = Complex::from_polar(1.0, theta);
        par_diag(&mut self.amps, 0, self.threads, &|i, amp| {
            if i & mask == mask {
                *amp = *amp * phase;
            }
        });
    }
    /// Short alias for [`Register::controlled_phase`].
    pub fn cp(&mut self, a: usize, b: usize, theta: f64) {
        self.controlled_phase(a, b, theta);
    }
    /// SWAP two qubits.
    pub fn swap(&mut self, a: usize, b: usize) {
        self.check(a);
        self.check(b);
        if a == b {
            return;
        }
        par_swap(&mut self.amps, 0, 1usize << a, 1usize << b, self.threads);
    }

    /// Flip the phase (sign) of one basis state's amplitude.
    /// Simulator-level oracle primitive for Grover; on hardware this
    /// needs an oracle circuit / multi-controlled-Z decomposition.
    pub fn flip_phase(&mut self, index: usize) {
        assert!(index < self.amps.len(), "basis index {index} out of range");
        self.amps[index] = -self.amps[index];
    }

    /// Permute basis states: new amplitude at `perm[i]` = old at `i`.
    /// Simulator-level oracle primitive (like [`Register::flip_phase`]):
    /// Shor's controlled modular multiplication is applied this way.
    /// On hardware that operation needs a reversible arithmetic gate
    /// circuit — this is NOT a gate decomposition, and it allocates a
    /// second state vector. Panics unless `perm` is a permutation of
    /// `0..2^n`.
    pub fn apply_basis_permutation(&mut self, perm: &[usize]) {
        assert_eq!(perm.len(), self.amps.len(), "permutation length must be 2^n");
        let mut seen = vec![false; perm.len()];
        for &p in perm {
            assert!(p < perm.len() && !seen[p], "not a permutation: bad entry {p}");
            seen[p] = true;
        }
        let old = std::mem::replace(&mut self.amps, vec![Complex::ZERO; perm.len()]);
        for (i, &p) in perm.iter().enumerate() {
            self.amps[p] = old[i];
        }
    }

    /// Measure one qubit, collapsing the state. Returns 0 or 1.
    pub fn measure(&mut self, q: usize, rng: &mut Rng) -> u8 {
        let p1 = self.prob_one(q);
        let outcome: u8 = if rng.next_f64() < p1 { 1 } else { 0 };
        let p = if outcome == 1 { p1 } else { 1.0 - p1 };
        let norm = 1.0 / p.sqrt();
        let bit = 1usize << q;
        for (i, amp) in self.amps.iter_mut().enumerate() {
            if ((i & bit != 0) as u8) == outcome {
                *amp = *amp * norm;
            } else {
                *amp = Complex::ZERO;
            }
        }
        outcome
    }
    /// Measure all qubits; returns basis index (qubit q = bit q).
    pub fn measure_all(&mut self, rng: &mut Rng) -> usize {
        let r = rng.next_f64();
        let mut acc = 0.0;
        let mut idx = self.amps.len() - 1;
        for (i, a) in self.amps.iter().enumerate() {
            acc += a.norm_sqr();
            if r < acc {
                idx = i;
                break;
            }
        }
        for (i, amp) in self.amps.iter_mut().enumerate() {
            *amp = if i == idx { Complex::ONE } else { Complex::ZERO };
        }
        idx
    }
}

/// Bell pair (|00> + |11>)/sqrt(2): H(0), CNOT(0,1).
pub fn bell_pair() -> Register {
    let mut r = Register::new(2);
    r.h(0);
    r.cnot(0, 1);
    r
}

/// GHZ state (|0...0> + |1...1>)/sqrt(2) on n qubits.
pub fn ghz(n: usize) -> Register {
    let mut r = Register::new(n);
    r.h(0);
    for q in 1..n {
        r.cnot(0, q);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn initial_state_is_zero() {
        let r = Register::new(3);
        assert!(close(r.probabilities()[0], 1.0));
        assert!(close(r.probabilities().iter().sum(), 1.0));
    }

    #[test]
    fn x_flips_qubit() {
        let mut r = Register::new(1);
        r.x(0);
        assert!(close(r.prob_one(0), 1.0));
        r.x(0);
        assert!(close(r.prob_one(0), 0.0));
    }

    #[test]
    fn h_creates_equal_superposition() {
        let mut r = Register::new(1);
        r.h(0);
        assert!(close(r.prob_one(0), 0.5));
        // H twice = identity.
        r.h(0);
        assert!(close(r.prob_one(0), 0.0));
    }

    #[test]
    fn y_and_z_phases() {
        let mut r = Register::new(1);
        r.y(0); // Y|0> = i|1>
        assert!(close(r.prob_one(0), 1.0));
        assert!(close(r.amplitudes()[1].im, 1.0));
        let mut r = Register::new(1);
        r.h(0);
        r.z(0); // (|0>-|1>)/sqrt2, probs unchanged
        assert!(close(r.prob_one(0), 0.5));
        r.h(0); // -> |1>
        assert!(close(r.prob_one(0), 1.0));
    }

    #[test]
    fn s_and_t_phases() {
        // S: H S H |0> has P(1)=0.5 with phase; check amplitude directly.
        let mut r = Register::new(1);
        r.h(0);
        r.s(0);
        assert!(close(r.amplitudes()[1].im, FRAC_1_SQRT_2));
        let mut r = Register::new(1);
        r.h(0);
        r.t(0);
        let a = r.amplitudes()[1];
        assert!(close(a.norm_sqr(), 0.5));
        assert!(close(a.re, 0.5)); // cos(pi/4)/sqrt2 = 0.5
        assert!(close(a.im, 0.5));
    }

    #[test]
    fn rotations() {
        let mut r = Register::new(1);
        r.ry(0, std::f64::consts::PI); // Ry(pi)|0> = |1>
        assert!(close(r.prob_one(0), 1.0));
        let mut r = Register::new(1);
        r.rx(0, std::f64::consts::PI);
        assert!(close(r.prob_one(0), 1.0));
        let mut r = Register::new(1);
        r.ry(0, std::f64::consts::FRAC_PI_2);
        assert!(close(r.prob_one(0), 0.5));
        let mut r = Register::new(1);
        r.h(0);
        r.rz(0, std::f64::consts::PI); // like Z up to global phase
        assert!(close(r.prob_one(0), 0.5));
        r.h(0);
        assert!(close(r.prob_one(0), 1.0));
    }

    #[test]
    fn bell_pair_probabilities() {
        let r = bell_pair();
        let p = r.probabilities();
        assert!(close(p[0b00], 0.5));
        assert!(close(p[0b11], 0.5));
        assert!(close(p[0b01], 0.0));
        assert!(close(p[0b10], 0.0));
    }

    #[test]
    fn bell_measurement_is_correlated() {
        let mut rng = Rng::new(42);
        for _ in 0..200 {
            let mut r = bell_pair();
            let a = r.measure(0, &mut rng);
            let b = r.measure(1, &mut rng);
            assert_eq!(a, b, "Bell pair outcomes must match");
        }
    }

    #[test]
    fn ghz_probabilities() {
        let r = ghz(4);
        let p = r.probabilities();
        assert!(close(p[0], 0.5));
        assert!(close(p[15], 0.5));
        assert!(close(p.iter().sum::<f64>(), 1.0));
        assert!(p[1..15].iter().all(|&x| close(x, 0.0)));
    }

    #[test]
    fn cz_and_swap() {
        // CZ on |11> flips sign only.
        let mut r = Register::new(2);
        r.x(0);
        r.x(1);
        r.cz(0, 1);
        assert!(close(r.amplitudes()[0b11].re, -1.0));
        // SWAP |01> (q0=1) -> |10> (q1=1).
        let mut r = Register::new(2);
        r.x(0);
        r.swap(0, 1);
        assert!(close(r.prob_one(0), 0.0));
        assert!(close(r.prob_one(1), 1.0));
    }

    #[test]
    fn cnot_truth_table() {
        for (c, t, expect_t) in [(0, 0, 0.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 0.0)] {
            let mut r = Register::new(2);
            if c == 1 { r.x(0); }
            if t == 1 { r.x(1); }
            r.cnot(0, 1);
            assert!(close(r.prob_one(1), expect_t), "c={c} t={t}");
            assert!(close(r.prob_one(0), c as f64));
        }
    }

    #[test]
    fn measurement_statistics_seeded() {
        // H then measure: ~50/50 over many shots, deterministic seed.
        let mut rng = Rng::new(12345);
        let mut ones = 0;
        for _ in 0..4000 {
            let mut r = Register::new(1);
            r.h(0);
            ones += r.measure(0, &mut rng) as u32;
        }
        let frac = ones as f64 / 4000.0;
        assert!((0.46..0.54).contains(&frac), "frac={frac}");
    }

    #[test]
    fn measure_all_collapses() {
        let mut rng = Rng::new(7);
        let mut r = ghz(3);
        let idx = r.measure_all(&mut rng);
        assert!(idx == 0 || idx == 7);
        assert!(close(r.probabilities()[idx], 1.0));
    }

    #[test]
    fn threads_api() {
        assert!(default_threads() >= 1);
        assert_eq!(Register::with_threads(3, 1).threads(), 1);
        assert_eq!(Register::with_threads(3, 0).threads(), 1, "0 clamps to 1");
        let mut r = Register::with_threads(2, 1);
        r.set_threads(4);
        assert_eq!(r.threads(), 4);
        // Small register with threads set: below PAR_MIN_AMPS it runs
        // serially internally, result still exact.
        r.h(0);
        r.cnot(0, 1);
        assert!(close(r.probabilities()[0], 0.5));
        assert!(close(r.probabilities()[3], 0.5));
    }

    #[test]
    fn cp_and_p_phases() {
        // CP(pi/2) on |11> multiplies by i; symmetric in its qubits.
        for (a, b) in [(0, 1), (1, 0)] {
            let mut r = Register::new(2);
            r.x(0);
            r.x(1);
            r.cp(a, b, std::f64::consts::FRAC_PI_2);
            assert!(close(r.amplitudes()[0b11].re, 0.0));
            assert!(close(r.amplitudes()[0b11].im, 1.0));
            // Inverse undoes it.
            r.cp(a, b, -std::f64::consts::FRAC_PI_2);
            assert!(close(r.amplitudes()[0b11].re, 1.0));
        }
        // CP does nothing unless both qubits are 1.
        let mut r = Register::new(2);
        r.x(0);
        r.cp(0, 1, 1.23);
        assert!(close(r.amplitudes()[0b01].re, 1.0));
        // P(pi) = Z.
        let mut r = Register::new(1);
        r.h(0);
        r.p(0, std::f64::consts::PI);
        r.h(0);
        assert!(close(r.prob_one(0), 1.0));
    }

    #[test]
    fn basis_permutation() {
        let mut r = Register::new(2);
        r.x(0); // |01>
        // perm[i] = i^0b10 flips qubit 1: |01> -> |11>.
        r.apply_basis_permutation(&[2, 3, 0, 1]);
        assert!(close(r.probabilities()[0b11], 1.0));
    }

    #[test]
    fn parallel_matches_serial_exactly_random_circuit() {
        // 15 qubits = 32768 amps > PAR_MIN_AMPS, so threads engage.
        // Same pre-generated op list on 1 / 3 / 4 / 8 threads; every
        // gate (incl. CNOT/CZ/CP/SWAP on high and low qubits) touches
        // disjoint pairs, so amplitudes must be bit-identical.
        #[derive(Clone, Copy)]
        enum Op {
            H(usize),
            Rx(usize, f64),
            Ry(usize, f64),
            Rz(usize, f64),
            T(usize),
            Cnot(usize, usize),
            Cz(usize, usize),
            Cp(usize, usize, f64),
            Swap(usize, usize),
        }
        let n = 15;
        let mut rng = Rng::new(2026);
        let mut ops = Vec::new();
        for _ in 0..160 {
            let q = (rng.next_u64() % n as u64) as usize;
            let q2 = (q + 1 + (rng.next_u64() % (n as u64 - 1)) as usize) % n;
            ops.push(match rng.next_u64() % 9 {
                0 => Op::H(q),
                1 => Op::Rx(q, rng.next_f64() * 3.0),
                2 => Op::Ry(q, rng.next_f64() * 3.0),
                3 => Op::Rz(q, rng.next_f64() * 3.0),
                4 => Op::T(q),
                5 => Op::Cnot(q, q2),
                6 => Op::Cz(q, q2),
                7 => Op::Cp(q, q2, rng.next_f64() * 3.0),
                _ => Op::Swap(q, q2),
            });
        }
        // Deterministic edge cases: top-qubit pairs (halving-bit path
        // in par_pair/par_swap) and long-range swaps.
        ops.extend([
            Op::H(14),
            Op::Cnot(14, 0),
            Op::Cnot(0, 14),
            Op::Cz(14, 13),
            Op::Cp(14, 13, 0.7),
            Op::Swap(14, 13),
            Op::Swap(14, 0),
            Op::Swap(0, 14),
            Op::H(0),
            Op::H(14),
        ]);
        let run = |threads: usize| {
            let mut r = Register::with_threads(n, threads);
            for op in &ops {
                match *op {
                    Op::H(q) => r.h(q),
                    Op::Rx(q, a) => r.rx(q, a),
                    Op::Ry(q, a) => r.ry(q, a),
                    Op::Rz(q, a) => r.rz(q, a),
                    Op::T(q) => r.t(q),
                    Op::Cnot(c, t) => r.cnot(c, t),
                    Op::Cz(a, b) => r.cz(a, b),
                    Op::Cp(a, b, t) => r.cp(a, b, t),
                    Op::Swap(a, b) => r.swap(a, b),
                }
            }
            r
        };
        let serial = run(1);
        assert!(close(serial.probabilities().iter().sum(), 1.0));
        for threads in [3usize, 4, 8] {
            let par = run(threads);
            assert_eq!(
                serial.amplitudes(),
                par.amplitudes(),
                "threads={threads} must be bit-identical to serial"
            );
        }
    }

    #[test]
    fn norm_preserved_random_circuit() {
        let mut rng = Rng::new(99);
        let mut r = Register::new(5);
        for _ in 0..200 {
            let q = (rng.next_u64() % 5) as usize;
            match rng.next_u64() % 6 {
                0 => r.h(q),
                1 => r.rx(q, rng.next_f64() * 3.0),
                2 => r.ry(q, rng.next_f64() * 3.0),
                3 => r.rz(q, rng.next_f64() * 3.0),
                4 => r.t(q),
                _ => r.cnot(q, (q + 1) % 5),
            }
        }
        assert!(close(r.probabilities().iter().sum(), 1.0));
    }
}
