//! Quantum noise model + error-mitigation basics.
//!
//! ## Why a density matrix (the honest feasible approach)
//!
//! Noise turns a pure state into a *mixed* state, which a state
//! vector cannot represent at all — there is no amplitude vector for
//! "50% |0>, 50% |1>, no coherence between them". So the gate-noise
//! channels here act on an exact **density matrix** `rho`
//! (`2^n x 2^n` complex entries, qubit 0 = LSB, matching
//! [`Register`]). Each channel is applied in Kraus form
//! `rho -> sum_k K_k rho K_k^dagger` on one qubit at a time, which
//! is exact (no sampling error) and lets noise be interleaved
//! between gates: build a [`DensityMatrix`], apply gates and noise
//! in circuit order, read [`DensityMatrix::probabilities`] at the
//! end. [`NoiseModel::noisy_probabilities`] is the shortcut for
//! "ideal register, then one round of noise on every qubit, then
//! readout error".
//!
//! Readout (measurement) error is different in kind: it corrupts the
//! classical bit *after* measurement, so it acts on sampling
//! probabilities / counts, not on `rho`. It is modelled as an
//! independent per-qubit confusion matrix (asymmetric rates
//! `p01 = P(report 1 | true 0)`, `p10 = P(report 0 | true 1)`),
//! applied to a probability vector.
//!
//! ## Error mitigation
//!
//! - **Readout correction** ([`readout_correction`]): invert the
//!   per-qubit confusion matrices on an observed probability vector
//!   (the standard "matrix inversion" mitigation), then clip small
//!   negative entries to 0 and renormalise. Exact when the rates are
//!   known exactly and the input probabilities are exact; with
//!   finite shots it amplifies sampling noise, and it fails
//!   (returns `Err`) when a confusion matrix is singular
//!   (`p01 + p10 = 1`, readout carries no information).
//! - **Zero-noise extrapolation / ZNE** ([`zne_extrapolate`],
//!   [`zne_estimate`], [`zne_probabilities`]): evaluate an observable
//!   at several amplified noise scales (e.g. 1x, 2x, 3x via
//!   [`NoiseModel::scaled`]) and extrapolate to scale 0, either by
//!   linear least-squares fit or by Richardson (polynomial /
//!   Lagrange) extrapolation through all points. On real hardware
//!   noise amplification (gate folding, pulse stretching) is only
//!   approximate and ZNE is a heuristic with a bias/variance
//!   trade-off; in this simulator scaling is exact, so for channels
//!   applied once per qubit the observable is a low-degree
//!   polynomial in the scale and Richardson can look *suspiciously*
//!   exact — do not expect that on hardware.
//!
//! ## Honest limits
//!
//! - Density matrix memory is `16 * 4^n` bytes: 10 qubits = 16 MB,
//!   12 = 256 MB, so [`DensityMatrix`] is capped at 10 qubits. This
//!   is for studying noise on small circuits, not a scalable noisy
//!   simulator (that would need trajectories / tensor networks).
//! - Channels are Markovian, single-qubit, and uncorrelated between
//!   qubits: no crosstalk, no leakage, no coherent (unitary) errors,
//!   no time-correlated noise, no two-qubit-gate-specific channels.
//!   Parameters are user-supplied constants, not calibrated device
//!   data, and noise is applied where the caller puts it — there is
//!   no automatic "noise after every gate" circuit runner yet.
//! - Mitigation here is basics only: no probabilistic error
//!   cancellation, no Clifford-data regression, no symmetry
//!   verification, and ZNE/readout correction assume the noise model
//!   (rates / scale factors) is known.

use crate::{Complex, Gate1, Register, Rng};
use std::fmt;

/// Why a mitigation routine could not produce an estimate.
#[derive(Clone, Debug, PartialEq)]
pub enum MitigationError {
    /// Readout confusion matrix for this qubit is singular
    /// (`p01 + p10 = 1`): the reported bit is independent of the
    /// true bit, so no correction can recover information.
    SingularReadout { qubit: usize },
    /// Bad shapes / values (wrong lengths, duplicate noise scales,
    /// probabilities that do not sum to anything positive, ...).
    InvalidInput(&'static str),
}

impl fmt::Display for MitigationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MitigationError::SingularReadout { qubit } => {
                write!(f, "readout confusion matrix for qubit {qubit} is singular (p01 + p10 = 1)")
            }
            MitigationError::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
        }
    }
}
impl std::error::Error for MitigationError {}

fn check_prob(name: &str, p: f64) {
    assert!((0.0..=1.0).contains(&p), "{name} must be in [0, 1], got {p}");
}

/// Exact density matrix `rho` for `n` qubits (1..=10; see module
/// docs for the memory cap). Row-major `rho[i * 2^n + j]`, qubit 0
/// is the LSB of the basis index, matching [`Register`].
#[derive(Clone, Debug)]
pub struct DensityMatrix {
    n: usize,
    rho: Vec<Complex>,
}

impl DensityMatrix {
    /// |0...0><0...0| on `n` qubits. Panics outside 1..=10.
    pub fn new(n: usize) -> Self {
        assert!((1..=10).contains(&n), "density matrix qubits must be 1..=10, got {n}");
        let dim = 1usize << n;
        let mut rho = vec![Complex::ZERO; dim * dim];
        rho[0] = Complex::ONE;
        Self { n, rho }
    }

    /// Pure-state density matrix `|psi><psi|` from an ideal register.
    /// Panics if the register has more than 10 qubits.
    pub fn from_register(reg: &Register) -> Self {
        let n = reg.num_qubits();
        assert!(n <= 10, "density matrix capped at 10 qubits, register has {n}");
        let amps = reg.amplitudes();
        let dim = amps.len();
        let mut rho = vec![Complex::ZERO; dim * dim];
        for i in 0..dim {
            for j in 0..dim {
                rho[i * dim + j] = amps[i] * amps[j].conj();
            }
        }
        Self { n, rho }
    }

    pub fn num_qubits(&self) -> usize {
        self.n
    }
    fn dim(&self) -> usize {
        1usize << self.n
    }
    fn check(&self, q: usize) {
        assert!(q < self.n, "qubit {q} out of range (n={})", self.n);
    }

    /// Matrix element `rho[i][j]` (coherences are the off-diagonals).
    pub fn element(&self, i: usize, j: usize) -> Complex {
        let dim = self.dim();
        assert!(i < dim && j < dim, "index ({i}, {j}) out of range for dim {dim}");
        self.rho[i * dim + j]
    }

    /// Measurement probabilities: the diagonal of `rho`.
    pub fn probabilities(&self) -> Vec<f64> {
        let dim = self.dim();
        (0..dim).map(|i| self.rho[i * dim + i].re).collect()
    }

    /// P(qubit = 1) from the diagonal.
    pub fn prob_one(&self, q: usize) -> f64 {
        self.check(q);
        self.probabilities()
            .iter()
            .enumerate()
            .filter(|(i, _)| (i >> q) & 1 == 1)
            .map(|(_, p)| p)
            .sum()
    }

    /// Expectation of Pauli Z on `q`: P(0) - P(1), in [-1, 1].
    /// A typical scalar observable for ZNE.
    pub fn expectation_z(&self, q: usize) -> f64 {
        1.0 - 2.0 * self.prob_one(q)
    }

    /// Tr(rho); 1 for any physical state (channels preserve it).
    pub fn trace(&self) -> f64 {
        self.probabilities().iter().sum()
    }

    /// Purity Tr(rho^2) = sum |rho_ij|^2: 1 for a pure state,
    /// `1/2^n` for the maximally mixed state. Noise lowers it.
    pub fn purity(&self) -> f64 {
        self.rho.iter().map(|c| c.norm_sqr()).sum()
    }

    /// Apply single-qubit Kraus operators on qubit `q`:
    /// `rho -> sum_k K_k rho K_k^dagger`. A unitary gate is the
    /// one-Kraus case. The caller is responsible for the Kraus set
    /// being trace-preserving (`sum K^dagger K = I`); the built-in
    /// channels below all are.
    pub fn apply_kraus_1q(&mut self, q: usize, kraus: &[Gate1]) {
        self.check(q);
        assert!(!kraus.is_empty(), "need at least one Kraus operator");
        let dim = self.dim();
        let bit = 1usize << q;
        let old = self.rho.clone();
        for entry in self.rho.iter_mut() {
            *entry = Complex::ZERO;
        }
        // (K rho K^dag)[i][j] = sum_{a,b} K[i_q][a] conj(K[j_q][b])
        //                        * rho[i with q:=a][j with q:=b]
        for k in kraus {
            for i in 0..dim {
                let iq = (i >> q) & 1;
                let i_base = i & !bit;
                for j in 0..dim {
                    let jq = (j >> q) & 1;
                    let j_base = j & !bit;
                    let mut acc = Complex::ZERO;
                    for a in 0..2 {
                        for b in 0..2 {
                            let coeff = k[iq][a] * k[jq][b].conj();
                            if coeff != Complex::ZERO {
                                acc = acc + coeff * old[(i_base | (a << q)) * dim + (j_base | (b << q))];
                            }
                        }
                    }
                    self.rho[i * dim + j] = self.rho[i * dim + j] + acc;
                }
            }
        }
    }

    /// Apply a single-qubit unitary gate (same matrices as
    /// [`Register::apply1`], e.g. `gate_h()`), so circuits can
    /// interleave gates and noise in order.
    pub fn apply1(&mut self, q: usize, g: Gate1) {
        self.apply_kraus_1q(q, &[g]);
    }
    pub fn h(&mut self, q: usize) { self.apply1(q, crate::gate_h()); }
    pub fn x(&mut self, q: usize) { self.apply1(q, crate::gate_x()); }
    pub fn y(&mut self, q: usize) { self.apply1(q, crate::gate_y()); }
    pub fn z(&mut self, q: usize) { self.apply1(q, crate::gate_z()); }

    fn apply_permutation(&mut self, perm: &[usize]) {
        let dim = self.dim();
        let old = self.rho.clone();
        for i in 0..dim {
            for j in 0..dim {
                self.rho[perm[i] * dim + perm[j]] = old[i * dim + j];
            }
        }
    }

    /// CNOT as conjugation by the basis permutation it induces.
    pub fn cnot(&mut self, control: usize, target: usize) {
        self.check(control);
        self.check(target);
        assert_ne!(control, target);
        let (cb, tb) = (1usize << control, 1usize << target);
        let perm: Vec<usize> = (0..self.dim()).map(|i| if i & cb != 0 { i ^ tb } else { i }).collect();
        self.apply_permutation(&perm);
    }

    /// SWAP two qubits (basis permutation conjugation).
    pub fn swap(&mut self, a: usize, b: usize) {
        self.check(a);
        self.check(b);
        if a == b {
            return;
        }
        let (ba, bb) = (1usize << a, 1usize << b);
        let perm: Vec<usize> = (0..self.dim())
            .map(|i| {
                let mut p = i;
                if (i & ba == 0) != (i & bb == 0) {
                    p ^= ba | bb;
                }
                p
            })
            .collect();
        self.apply_permutation(&perm);
    }

    /// CZ: sign flip of coherences/populations where both qubits
    /// are 1 (diagonal unitary conjugation).
    pub fn cz(&mut self, a: usize, b: usize) {
        self.check(a);
        self.check(b);
        assert_ne!(a, b);
        let mask = (1usize << a) | (1usize << b);
        let dim = self.dim();
        for i in 0..dim {
            for j in 0..dim {
                if (i & mask == mask) != (j & mask == mask) {
                    let idx = i * dim + j;
                    self.rho[idx] = -self.rho[idx];
                }
            }
        }
    }

    // ---- Noise channels (all exact Kraus maps; p/gamma in [0,1],
    // ---- 0 = identity, so a zero-noise model changes nothing) ----

    /// Depolarizing channel on qubit `q` with strength `p`:
    /// `rho -> (1-p) rho + p * (I/2 on q, rest traced-and-kept)`,
    /// i.e. with probability `p` the qubit is replaced by the
    /// maximally mixed state. Kraus form: `sqrt(1-3p/4) I`,
    /// `sqrt(p/4) X/Y/Z`. `p = 1` on every qubit gives the uniform
    /// distribution. (Other conventions fold the 3/4 differently;
    /// this one makes `p` literally the replacement probability.)
    pub fn depolarizing(&mut self, q: usize, p: f64) {
        check_prob("depolarizing p", p);
        if p == 0.0 {
            self.check(q);
            return;
        }
        let a = (1.0 - 3.0 * p / 4.0).sqrt();
        let b = (p / 4.0).sqrt();
        let scale = |g: Gate1, s: f64| -> Gate1 {
            [[g[0][0] * s, g[0][1] * s], [g[1][0] * s, g[1][1] * s]]
        };
        let identity: Gate1 = [[Complex::ONE, Complex::ZERO], [Complex::ZERO, Complex::ONE]];
        self.apply_kraus_1q(
            q,
            &[
                scale(identity, a),
                scale(crate::gate_x(), b),
                scale(crate::gate_y(), b),
                scale(crate::gate_z(), b),
            ],
        );
    }

    /// Amplitude damping on qubit `q` with decay probability
    /// `gamma` (energy relaxation, T1): |1> decays to |0> with
    /// probability `gamma`; coherences shrink by `sqrt(1-gamma)`.
    /// Kraus: `K0 = diag(1, sqrt(1-gamma))`,
    /// `K1 = [[0, sqrt(gamma)], [0, 0]]`. `gamma = 1` puts the
    /// qubit in |0> (and disentangles it).
    pub fn amplitude_damping(&mut self, q: usize, gamma: f64) {
        check_prob("amplitude damping gamma", gamma);
        if gamma == 0.0 {
            self.check(q);
            return;
        }
        let k0: Gate1 = [
            [Complex::ONE, Complex::ZERO],
            [Complex::ZERO, Complex::new((1.0 - gamma).sqrt(), 0.0)],
        ];
        let k1: Gate1 = [
            [Complex::ZERO, Complex::new(gamma.sqrt(), 0.0)],
            [Complex::ZERO, Complex::ZERO],
        ];
        self.apply_kraus_1q(q, &[k0, k1]);
    }

    /// Phase damping on qubit `q` with strength `gamma` (pure
    /// dephasing, T2 without energy loss): populations unchanged,
    /// coherences involving q shrink by `sqrt(1-gamma)`.
    /// Kraus: `K0 = diag(1, sqrt(1-gamma))`, `K1 = diag(0, sqrt(gamma))`.
    /// `gamma = 1` destroys all coherence across q.
    pub fn phase_damping(&mut self, q: usize, gamma: f64) {
        check_prob("phase damping gamma", gamma);
        if gamma == 0.0 {
            self.check(q);
            return;
        }
        let k0: Gate1 = [
            [Complex::ONE, Complex::ZERO],
            [Complex::ZERO, Complex::new((1.0 - gamma).sqrt(), 0.0)],
        ];
        let k1: Gate1 = [
            [Complex::ZERO, Complex::ZERO],
            [Complex::ZERO, Complex::new(gamma.sqrt(), 0.0)],
        ];
        self.apply_kraus_1q(q, &[k0, k1]);
    }

    /// Dephasing as a random phase flip: with probability `p` a Z
    /// is applied to qubit `q`, i.e. `rho -> (1-p) rho + p Z rho Z`;
    /// coherences across q shrink by `(1 - 2p)`. Same physics as
    /// [`DensityMatrix::phase_damping`] with
    /// `sqrt(1-gamma) = |1-2p|`; `p = 0.5` is full dephasing.
    /// Both parametrisations are provided because the literature
    /// uses both.
    pub fn dephasing(&mut self, q: usize, p: f64) {
        check_prob("dephasing p", p);
        if p == 0.0 {
            self.check(q);
            return;
        }
        let scale = |g: Gate1, s: f64| -> Gate1 {
            [[g[0][0] * s, g[0][1] * s], [g[1][0] * s, g[1][1] * s]]
        };
        let identity: Gate1 = [[Complex::ONE, Complex::ZERO], [Complex::ZERO, Complex::ONE]];
        self.apply_kraus_1q(q, &[scale(identity, (1.0 - p).sqrt()), scale(crate::gate_z(), p.sqrt())]);
    }
}

/// A simple uniform noise model: the same channel strengths on
/// every qubit, plus symmetric-or-asymmetric readout error.
/// All-zero (the `Default`) is exactly noiseless.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoiseModel {
    /// Depolarizing replacement probability per qubit, in [0, 1].
    pub depolarizing: f64,
    /// Amplitude-damping gamma per qubit, in [0, 1].
    pub amplitude_damping: f64,
    /// Phase-damping gamma per qubit, in [0, 1].
    pub phase_damping: f64,
    /// Readout `p01 = P(report 1 | true 0)`, in [0, 1].
    pub readout_p01: f64,
    /// Readout `p10 = P(report 0 | true 1)`, in [0, 1].
    pub readout_p10: f64,
}

impl NoiseModel {
    /// The noiseless model (all strengths 0).
    pub fn none() -> Self {
        Self::default()
    }

    /// Symmetric readout error `p` on top of otherwise noiseless.
    pub fn readout_only(p: f64) -> Self {
        check_prob("readout p", p);
        Self { readout_p01: p, readout_p10: p, ..Self::default() }
    }

    pub fn is_noiseless(&self) -> bool {
        *self == Self::default()
    }

    fn validate(&self) {
        check_prob("depolarizing", self.depolarizing);
        check_prob("amplitude_damping", self.amplitude_damping);
        check_prob("phase_damping", self.phase_damping);
        check_prob("readout_p01", self.readout_p01);
        check_prob("readout_p10", self.readout_p10);
    }

    /// Noise scaled by `factor` for ZNE: channel strengths are
    /// multiplied by `factor` and clamped to 1. Readout rates are
    /// deliberately *not* scaled — ZNE targets gate noise; readout
    /// error is handled by [`readout_correction`] instead (so a ZNE
    /// intercept still contains readout bias unless corrected).
    pub fn scaled(&self, factor: f64) -> Self {
        assert!(factor >= 0.0 && factor.is_finite(), "noise scale must be finite and >= 0, got {factor}");
        self.validate();
        Self {
            depolarizing: (self.depolarizing * factor).min(1.0),
            amplitude_damping: (self.amplitude_damping * factor).min(1.0),
            phase_damping: (self.phase_damping * factor).min(1.0),
            readout_p01: self.readout_p01,
            readout_p10: self.readout_p10,
        }
    }

    /// Apply one round of the gate-noise channels to every qubit of
    /// `dm` (depolarizing, then amplitude damping, then phase
    /// damping, per qubit). For noise *between* gates, call the
    /// [`DensityMatrix`] channel methods directly in circuit order.
    pub fn apply_gate_noise(&self, dm: &mut DensityMatrix) {
        self.validate();
        for q in 0..dm.num_qubits() {
            dm.depolarizing(q, self.depolarizing);
            dm.amplitude_damping(q, self.amplitude_damping);
            dm.phase_damping(q, self.phase_damping);
        }
    }

    /// Apply this model's readout error to a probability vector
    /// over `n` qubits (same rate on every qubit).
    pub fn apply_readout(&self, probs: &[f64], n: usize) -> Vec<f64> {
        self.validate();
        let rates = vec![(self.readout_p01, self.readout_p10); n];
        apply_readout_error(probs, n, &rates)
    }

    /// End-to-end shortcut: ideal register -> density matrix ->
    /// one round of gate noise on all qubits -> readout error ->
    /// observed sampling probabilities.
    pub fn noisy_probabilities(&self, reg: &Register) -> Vec<f64> {
        let mut dm = DensityMatrix::from_register(reg);
        self.apply_gate_noise(&mut dm);
        self.apply_readout(&dm.probabilities(), reg.num_qubits())
    }
}

/// Apply independent per-qubit readout confusion to probabilities
/// over `n` qubits. `rates[q] = (p01, p10)` for qubit q. The
/// confusion matrices form a tensor product, so each qubit's pair
/// mixing can be applied in turn. Zero rates return the input
/// unchanged. Panics on shape mismatch or rates outside [0, 1].
pub fn apply_readout_error(probs: &[f64], n: usize, rates: &[(f64, f64)]) -> Vec<f64> {
    assert_eq!(probs.len(), 1usize << n, "probs length must be 2^n");
    assert_eq!(rates.len(), n, "need one (p01, p10) pair per qubit");
    let mut out = probs.to_vec();
    for (q, &(p01, p10)) in rates.iter().enumerate() {
        check_prob("readout p01", p01);
        check_prob("readout p10", p10);
        if p01 == 0.0 && p10 == 0.0 {
            continue;
        }
        let bit = 1usize << q;
        for i in 0..out.len() {
            if i & bit == 0 {
                let (a, b) = (out[i], out[i | bit]);
                out[i] = a * (1.0 - p01) + b * p10;
                out[i | bit] = a * p01 + b * (1.0 - p10);
            }
        }
    }
    out
}

/// Draw `shots` samples from a probability distribution with a
/// seeded RNG; returns counts per basis index. This is where
/// finite-shot noise enters — mitigation on counts (via
/// [`counts_to_probabilities`]) inherits it.
pub fn sample_counts(probs: &[f64], shots: usize, rng: &mut Rng) -> Vec<usize> {
    assert!(!probs.is_empty(), "probs must not be empty");
    let total: f64 = probs.iter().sum();
    assert!(total > 0.0, "probs must sum to a positive value");
    let mut counts = vec![0usize; probs.len()];
    for _ in 0..shots {
        let r = rng.next_f64() * total;
        let mut acc = 0.0;
        let mut idx = probs.len() - 1;
        for (i, &p) in probs.iter().enumerate() {
            acc += p;
            if r < acc {
                idx = i;
                break;
            }
        }
        counts[idx] += 1;
    }
    counts
}

/// Counts -> empirical probabilities (all-zero counts give zeros).
pub fn counts_to_probabilities(counts: &[usize]) -> Vec<f64> {
    let total: usize = counts.iter().sum();
    if total == 0 {
        return vec![0.0; counts.len()];
    }
    counts.iter().map(|&c| c as f64 / total as f64).collect()
}

/// Readout-error mitigation by confusion-matrix inversion: given
/// observed probabilities over `n` qubits and the per-qubit rates
/// `rates[q] = (p01, p10)`, recover an estimate of the true
/// probabilities. Small negative entries (from shot noise) are
/// clipped to 0 and the result renormalised — documented bias, in
/// exchange for always returning a valid distribution. Returns
/// `Err(SingularReadout)` if any qubit has `p01 + p10 = 1`.
pub fn readout_correction(
    observed: &[f64],
    n: usize,
    rates: &[(f64, f64)],
) -> Result<Vec<f64>, MitigationError> {
    if observed.len() != 1usize << n || rates.len() != n {
        return Err(MitigationError::InvalidInput("observed length must be 2^n and rates length n"));
    }
    let mut out = observed.to_vec();
    for (q, &(p01, p10)) in rates.iter().enumerate() {
        check_prob("readout p01", p01);
        check_prob("readout p10", p10);
        let det = 1.0 - p01 - p10;
        if det.abs() < 1e-12 {
            return Err(MitigationError::SingularReadout { qubit: q });
        }
        let bit = 1usize << q;
        for i in 0..out.len() {
            if i & bit == 0 {
                let (a, b) = (out[i], out[i | bit]);
                out[i] = ((1.0 - p10) * a - p10 * b) / det;
                out[i | bit] = (-p01 * a + (1.0 - p01) * b) / det;
            }
        }
    }
    for p in out.iter_mut() {
        if *p < 0.0 {
            *p = 0.0;
        }
    }
    let total: f64 = out.iter().sum();
    if !(total > 0.0) {
        return Err(MitigationError::InvalidInput("corrected probabilities sum to <= 0"));
    }
    for p in out.iter_mut() {
        *p /= total;
    }
    Ok(out)
}

/// How [`zne_extrapolate`] fits the noise-scale dependence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZneMethod {
    /// Least-squares line `value = a + b * scale`; estimate is `a`.
    /// Robust with noisy points, biased if the true dependence is
    /// curved (it usually is, mildly).
    Linear,
    /// Richardson extrapolation: the unique polynomial through all
    /// points, evaluated at scale 0 (Lagrange form). Exact if the
    /// dependence really is a polynomial of degree < #points;
    /// amplifies shot noise more than Linear as points are added.
    Richardson,
}

/// Zero-noise extrapolation from `(noise_scale, observable_value)`
/// points to scale 0. Scales must be distinct and >= 0; at least
/// 2 points (Linear) — Richardson works with 1 point (returns it)
/// but that is not extrapolation, so 2+ is required for both.
pub fn zne_extrapolate(points: &[(f64, f64)], method: ZneMethod) -> Result<f64, MitigationError> {
    if points.len() < 2 {
        return Err(MitigationError::InvalidInput("ZNE needs at least 2 (scale, value) points"));
    }
    for (i, &(s, v)) in points.iter().enumerate() {
        if !(s >= 0.0 && s.is_finite() && v.is_finite()) {
            return Err(MitigationError::InvalidInput("ZNE scales/values must be finite, scales >= 0"));
        }
        if points[..i].iter().any(|&(s2, _)| (s - s2).abs() < 1e-12) {
            return Err(MitigationError::InvalidInput("ZNE noise scales must be distinct"));
        }
    }
    match method {
        ZneMethod::Linear => {
            let m = points.len() as f64;
            let (sx, sy) = points.iter().fold((0.0, 0.0), |(x, y), &(s, v)| (x + s, y + v));
            let (sxx, sxy) = points.iter().fold((0.0, 0.0), |(xx, xy), &(s, v)| (xx + s * s, xy + s * v));
            let denom = m * sxx - sx * sx;
            if denom.abs() < 1e-15 {
                return Err(MitigationError::InvalidInput("ZNE scales are degenerate"));
            }
            // Intercept a = (sy*sxx - sx*sxy) / (m*sxx - sx^2).
            Ok((sy * sxx - sx * sxy) / denom)
        }
        ZneMethod::Richardson => {
            // Lagrange basis at x = 0: sum_i v_i * prod_{j != i} (-s_j)/(s_i - s_j).
            let mut total = 0.0;
            for (i, &(si, vi)) in points.iter().enumerate() {
                let mut coeff = 1.0;
                for (j, &(sj, _)) in points.iter().enumerate() {
                    if i != j {
                        coeff *= -sj / (si - sj);
                    }
                }
                total += coeff * vi;
            }
            Ok(total)
        }
    }
}

/// ZNE driver: evaluate `eval(scale)` at each noise scale (the
/// closure typically runs the circuit under
/// `model.scaled(scale)` and returns an observable such as a
/// success probability or `<Z>`), then extrapolate to scale 0.
pub fn zne_estimate<F: FnMut(f64) -> f64>(
    scales: &[f64],
    mut eval: F,
    method: ZneMethod,
) -> Result<f64, MitigationError> {
    let points: Vec<(f64, f64)> = scales.iter().map(|&s| (s, eval(s))).collect();
    zne_extrapolate(&points, method)
}

/// ZNE on whole probability vectors: extrapolate each basis-state
/// probability from `(scale, probs)` points, then clip negatives
/// and renormalise (extrapolated "probabilities" need not be a
/// valid distribution before this step — that is normal for ZNE).
pub fn zne_probabilities(
    points: &[(f64, Vec<f64>)],
    method: ZneMethod,
) -> Result<Vec<f64>, MitigationError> {
    if points.len() < 2 {
        return Err(MitigationError::InvalidInput("ZNE needs at least 2 (scale, probs) points"));
    }
    let dim = points[0].1.len();
    if dim == 0 || points.iter().any(|(_, p)| p.len() != dim) {
        return Err(MitigationError::InvalidInput("all ZNE probability vectors must have the same nonzero length"));
    }
    let mut out = vec![0.0; dim];
    for (idx, slot) in out.iter_mut().enumerate() {
        let scalar_points: Vec<(f64, f64)> =
            points.iter().map(|&(s, ref p)| (s, p[idx])).collect();
        *slot = zne_extrapolate(&scalar_points, method)?.max(0.0);
    }
    let total: f64 = out.iter().sum();
    if !(total > 0.0) {
        return Err(MitigationError::InvalidInput("extrapolated probabilities sum to <= 0"));
    }
    for p in out.iter_mut() {
        *p /= total;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bell_pair, grover_search};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }
    fn l1(a: &[f64], b: &[f64]) -> f64 {
        a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum()
    }
    /// Bell correlation P(00) + P(11); ideal 1, uniform 0.5.
    fn bell_correlation(p: &[f64]) -> f64 {
        p[0b00] + p[0b11]
    }

    #[test]
    fn no_noise_leaves_state_unchanged() {
        let ideal = bell_pair().probabilities();
        let model = NoiseModel::none();
        assert!(model.is_noiseless());
        assert!(l1(&model.noisy_probabilities(&bell_pair()), &ideal) < 1e-12);
        // Every channel at strength 0 is the identity, coherences too.
        let mut dm = DensityMatrix::from_register(&bell_pair());
        let before: Vec<Complex> = (0..4).flat_map(|i| (0..4).map(move |j| (i, j))).map(|(i, j)| dm.element(i, j)).collect();
        for q in 0..2 {
            dm.depolarizing(q, 0.0);
            dm.amplitude_damping(q, 0.0);
            dm.phase_damping(q, 0.0);
            dm.dephasing(q, 0.0);
        }
        let after: Vec<Complex> = (0..4).flat_map(|i| (0..4).map(move |j| (i, j))).map(|(i, j)| dm.element(i, j)).collect();
        assert_eq!(before, after);
        assert!(close(dm.trace(), 1.0));
        assert!(close(dm.purity(), 1.0), "pure Bell state purity {}", dm.purity());
        // Zero readout error / zero-rate correction are identities.
        assert_eq!(apply_readout_error(&ideal, 2, &[(0.0, 0.0); 2]), ideal);
        let corrected = readout_correction(&ideal, 2, &[(0.0, 0.0); 2]).unwrap();
        assert!(l1(&corrected, &ideal) < 1e-12);
        // Scaling a noiseless model stays noiseless.
        assert!(NoiseModel::none().scaled(3.0).is_noiseless());
    }

    #[test]
    fn density_matrix_gates_match_register() {
        // Bell built gate-by-gate on rho equals the state-vector one.
        let mut dm = DensityMatrix::new(2);
        dm.h(0);
        dm.cnot(0, 1);
        assert!(l1(&dm.probabilities(), &bell_pair().probabilities()) < 1e-12);
        assert!(close(dm.element(0, 3).re, 0.5), "Bell coherence rho[00][11]");
        // CZ / SWAP / X sanity.
        let mut dm = DensityMatrix::new(2);
        dm.x(0);
        dm.swap(0, 1);
        assert!(close(dm.prob_one(1), 1.0) && close(dm.prob_one(0), 0.0));
        dm.x(0);
        dm.cz(0, 1);
        assert!(close(dm.probabilities()[0b11], 1.0));
        assert!(close(dm.expectation_z(0), -1.0));
    }

    #[test]
    fn depolarizing_degrades_bell_toward_uniform() {
        let ideal = bell_pair().probabilities();
        let mut prev_corr = 1.0;
        for p in [0.05, 0.2, 0.5] {
            let model = NoiseModel { depolarizing: p, ..NoiseModel::none() };
            let noisy = model.noisy_probabilities(&bell_pair());
            assert!(close(noisy.iter().sum(), 1.0));
            // Forbidden outcomes appear; correlation drops monotonically.
            assert!(noisy[0b01] > 0.0 && noisy[0b10] > 0.0, "p={p} noisy={noisy:?}");
            let corr = bell_correlation(&noisy);
            assert!(corr < prev_corr && corr > 0.5, "p={p} corr={corr}");
            prev_corr = corr;
            // Closer to uniform than ideal is.
            let uniform = [0.25; 4];
            assert!(l1(&noisy, &uniform) < l1(&ideal, &uniform));
        }
        // Full depolarizing on both qubits is exactly uniform, purity 1/4.
        let mut dm = DensityMatrix::from_register(&bell_pair());
        dm.depolarizing(0, 1.0);
        dm.depolarizing(1, 1.0);
        assert!(dm.probabilities().iter().all(|&p| close(p, 0.25)), "{:?}", dm.probabilities());
        assert!(close(dm.purity(), 0.25));
        assert!(close(dm.trace(), 1.0));
    }

    #[test]
    fn amplitude_damping_decays_excited_state() {
        let mut dm = DensityMatrix::new(1);
        dm.x(0);
        dm.amplitude_damping(0, 0.5);
        assert!(close(dm.prob_one(0), 0.5));
        dm.amplitude_damping(0, 1.0);
        assert!(close(dm.prob_one(0), 0.0), "gamma=1 relaxes fully to |0>");
        // On a Bell pair it biases toward |00> and kills correlation.
        let mut dm = DensityMatrix::from_register(&bell_pair());
        dm.amplitude_damping(0, 0.5);
        dm.amplitude_damping(1, 0.5);
        let p = dm.probabilities();
        assert!(close(p[0b00], 0.625) && close(p[0b11], 0.125), "{p:?}");
        assert!(bell_correlation(&p) < 1.0);
        assert!(close(dm.trace(), 1.0) && dm.purity() < 1.0);
    }

    #[test]
    fn phase_damping_and_dephasing_kill_coherence_not_populations() {
        // |+>: populations 50/50 either way; coherence is the witness.
        let mut dm = DensityMatrix::new(1);
        dm.h(0);
        assert!(close(dm.element(0, 1).re, 0.5));
        dm.phase_damping(0, 0.75); // coherence *= sqrt(1-0.75) = 0.5
        assert!(close(dm.element(0, 1).re, 0.25), "coherence {}", dm.element(0, 1).re);
        assert!(close(dm.prob_one(0), 0.5), "populations unchanged");
        // Full dephasing (p=0.5 phase flip) then H: uniform, whereas
        // ideal H|+> = |0>. Purity drops to 1/2 (maximally mixed).
        let mut dm = DensityMatrix::new(1);
        dm.h(0);
        dm.dephasing(0, 0.5);
        assert!(close(dm.element(0, 1).re, 0.0));
        assert!(close(dm.purity(), 0.5));
        dm.h(0);
        assert!(close(dm.prob_one(0), 0.5));
        // Phase damping gamma=1 is the same full-dephasing limit.
        let mut dm = DensityMatrix::new(1);
        dm.h(0);
        dm.phase_damping(0, 1.0);
        assert!(close(dm.element(0, 1).re, 0.0) && close(dm.purity(), 0.5));
    }

    #[test]
    fn noise_between_gates_degrades_bell() {
        // Interleaved depolarizing on the target qubit after H,
        // before CNOT: forbidden outcomes appear, correlation drops.
        // (Noise on the *control* before CNOT would not show here:
        // CNOT faithfully copies even a classical mixture, so
        // 00/11 correlation survives — see dephasing case below.)
        let mut dm = DensityMatrix::new(2);
        dm.h(0);
        dm.depolarizing(1, 0.4);
        dm.cnot(0, 1);
        let p = dm.probabilities();
        assert!(bell_correlation(&p) < 0.99, "interleaved noise must hurt: {p:?}");
        assert!(p[0b01] + p[0b10] > 0.0);
        assert!(close(dm.trace(), 1.0));
        // Interleaved full dephasing is subtler: it destroys the
        // |00><11| coherence (purity 1 -> 1/2, a classical mixture)
        // while leaving Bell populations/correlation untouched —
        // populations alone cannot witness entanglement loss.
        let mut dm = DensityMatrix::new(2);
        dm.h(0);
        dm.dephasing(0, 0.5);
        dm.cnot(0, 1);
        assert!(close(bell_correlation(&dm.probabilities()), 1.0));
        assert!(close(dm.element(0, 3).re, 0.0), "coherence must be gone");
        assert!(close(dm.purity(), 0.5));
    }

    #[test]
    fn combined_channels_preserve_trace_and_lower_purity() {
        let model = NoiseModel {
            depolarizing: 0.05,
            amplitude_damping: 0.1,
            phase_damping: 0.1,
            readout_p01: 0.02,
            readout_p10: 0.03,
        };
        let mut dm = DensityMatrix::from_register(&grover_search(3, 5));
        model.apply_gate_noise(&mut dm);
        assert!(close(dm.trace(), 1.0));
        assert!(dm.purity() < 1.0 && dm.purity() > 1.0 / 8.0, "purity {}", dm.purity());
        let observed = model.apply_readout(&dm.probabilities(), 3);
        assert!(close(observed.iter().sum(), 1.0));
    }

    #[test]
    fn readout_error_and_correction_exact() {
        // |00> with 10% symmetric readout flip per qubit.
        let ideal = vec![1.0, 0.0, 0.0, 0.0];
        let observed = apply_readout_error(&ideal, 2, &[(0.1, 0.1); 2]);
        for (got, want) in observed.iter().zip([0.81, 0.09, 0.09, 0.01]) {
            assert!(close(*got, want), "observed {observed:?}");
        }
        let corrected = readout_correction(&observed, 2, &[(0.1, 0.1); 2]).unwrap();
        assert!(l1(&corrected, &ideal) < 1e-9, "corrected {corrected:?}");
        assert!(l1(&corrected, &ideal) < l1(&observed, &ideal));
        // Asymmetric rates on a Bell distribution also invert exactly.
        let ideal = bell_pair().probabilities();
        let rates = [(0.02, 0.08), (0.05, 0.01)];
        let observed = apply_readout_error(&ideal, 2, &rates);
        let corrected = readout_correction(&observed, 2, &rates).unwrap();
        assert!(l1(&corrected, &ideal) < 1e-9);
        assert!(l1(&corrected, &ideal) < l1(&observed, &ideal));
        // Singular confusion (p01 + p10 = 1) is an honest Err.
        assert_eq!(
            readout_correction(&observed, 2, &[(0.4, 0.6), (0.0, 0.0)]),
            Err(MitigationError::SingularReadout { qubit: 0 })
        );
    }

    #[test]
    fn grover_degrades_toward_uniform_under_noise() {
        let ideal = grover_search(3, 5).probabilities();
        assert!(ideal[5] > 0.94, "ideal Grover P(marked) {}", ideal[5]);
        let uniform = vec![1.0 / 8.0; 8];
        let mut prev = ideal[5];
        for p in [0.05, 0.15, 0.4] {
            let model = NoiseModel { depolarizing: p, ..NoiseModel::none() };
            let noisy = model.noisy_probabilities(&grover_search(3, 5));
            assert!(noisy[5] < prev && noisy[5] > 1.0 / 8.0, "p={p} P(marked)={}", noisy[5]);
            assert!(l1(&noisy, &uniform) < l1(&ideal, &uniform), "p={p} must move toward uniform");
            prev = noisy[5];
        }
        // Readout error alone also degrades the marked probability,
        // and correction recovers it (closer to ideal than observed).
        let model = NoiseModel::readout_only(0.05);
        let observed = model.noisy_probabilities(&grover_search(3, 5));
        assert!(observed[5] < ideal[5]);
        let corrected = readout_correction(&observed, 3, &[(0.05, 0.05); 3]).unwrap();
        assert!(l1(&corrected, &ideal) < 1e-9);
        assert!(l1(&corrected, &ideal) < l1(&observed, &ideal));
    }

    #[test]
    fn zne_recovers_bell_correlation() {
        // Observable: Bell correlation under depolarizing p=0.05/qubit,
        // evaluated at noise scales 1x/2x/3x. Both extrapolations must
        // land closer to the ideal 1.0 than the raw 1x value.
        let base = NoiseModel { depolarizing: 0.05, ..NoiseModel::none() };
        let eval = |scale: f64| {
            bell_correlation(&base.scaled(scale).noisy_probabilities(&bell_pair()))
        };
        let raw = eval(1.0);
        assert!(raw < 0.99, "raw noisy correlation {raw}");
        for method in [ZneMethod::Linear, ZneMethod::Richardson] {
            let est = zne_estimate(&[1.0, 2.0, 3.0], eval, method).unwrap();
            assert!(
                (est - 1.0).abs() < (raw - 1.0).abs(),
                "{method:?} estimate {est} must beat raw {raw} (ideal 1.0)"
            );
            assert!((est - 1.0).abs() < 0.02, "{method:?} estimate {est}");
        }
    }

    #[test]
    fn zne_probabilities_recovers_grover() {
        // Whole-distribution ZNE: extrapolated Grover probabilities
        // are much closer to ideal than the raw noisy ones.
        let ideal = grover_search(3, 5).probabilities();
        let base = NoiseModel { depolarizing: 0.03, ..NoiseModel::none() };
        let points: Vec<(f64, Vec<f64>)> = [1.0, 2.0, 3.0, 4.0]
            .iter()
            .map(|&s| (s, base.scaled(s).noisy_probabilities(&grover_search(3, 5))))
            .collect();
        let raw = &points[0].1;
        assert!(raw[5] < ideal[5] - 0.02, "noise must visibly hurt first: {}", raw[5]);
        for method in [ZneMethod::Linear, ZneMethod::Richardson] {
            let est = zne_probabilities(&points, method).unwrap();
            assert!(close(est.iter().sum(), 1.0));
            assert!(
                l1(&est, &ideal) < l1(raw, &ideal),
                "{method:?} L1 {} must beat raw L1 {}",
                l1(&est, &ideal),
                l1(raw, &ideal)
            );
            assert!((est[5] - ideal[5]).abs() < (raw[5] - ideal[5]).abs());
        }
    }

    #[test]
    fn zne_exact_on_synthetic_polynomials_and_validates_input() {
        // Linear dependence: both methods recover the intercept.
        let linear = [(1.0, 0.9), (2.0, 0.8), (3.0, 0.7)];
        assert!(close(zne_extrapolate(&linear, ZneMethod::Linear).unwrap(), 1.0));
        assert!(close(zne_extrapolate(&linear, ZneMethod::Richardson).unwrap(), 1.0));
        // Quadratic dependence: Richardson is exact, Linear is not
        // (but still closer than the raw scale-1 value).
        let quad: Vec<(f64, f64)> = [1.0, 2.0, 3.0].iter().map(|&s| (s, 1.0 - 0.1 * s + 0.01 * s * s)).collect();
        assert!(close(zne_extrapolate(&quad, ZneMethod::Richardson).unwrap(), 1.0));
        let lin = zne_extrapolate(&quad, ZneMethod::Linear).unwrap();
        assert!((lin - 1.0).abs() < (quad[0].1 - 1.0).abs());
        // Bad inputs are Err, not panics or silent garbage.
        assert!(zne_extrapolate(&[(1.0, 0.9)], ZneMethod::Linear).is_err());
        assert!(zne_extrapolate(&[(1.0, 0.9), (1.0, 0.8)], ZneMethod::Richardson).is_err());
        assert!(zne_extrapolate(&[(-1.0, 0.9), (1.0, 0.8)], ZneMethod::Linear).is_err());
    }

    #[test]
    fn sampling_counts_follow_noisy_probabilities() {
        // Seeded shots from a readout-corrupted |00>: counts sum to
        // shots and |00> still dominates; empirical probs then
        // readout-correct closer to ideal than the raw empirical ones.
        let observed = apply_readout_error(&[1.0, 0.0, 0.0, 0.0], 2, &[(0.1, 0.1); 2]);
        let mut rng = Rng::new(42);
        let counts = sample_counts(&observed, 20_000, &mut rng);
        assert_eq!(counts.iter().sum::<usize>(), 20_000);
        assert!(counts[0] > counts[1] && counts[0] > counts[3]);
        let empirical = counts_to_probabilities(&counts);
        let corrected = readout_correction(&empirical, 2, &[(0.1, 0.1); 2]).unwrap();
        let ideal = [1.0, 0.0, 0.0, 0.0];
        assert!(l1(&corrected, &ideal) < l1(&empirical, &ideal));
    }

    #[test]
    #[should_panic(expected = "must be in [0, 1]")]
    fn invalid_channel_strength_panics() {
        let mut dm = DensityMatrix::new(1);
        dm.depolarizing(0, 1.5);
    }

    #[test]
    #[should_panic(expected = "capped at 10 qubits")]
    fn density_matrix_qubit_cap() {
        let reg = Register::new(11);
        let _ = DensityMatrix::from_register(&reg);
    }
}
