# Killer Quantum Blueprint

Goal: Killer as a universal computing language — classical CPU, GPU,
quantum QPU, hybrid — with its **own** quantum type system, IR,
optimizer, and simulator. Not a wrapper around Qiskit/Cirq. Standards
(OpenQASM, QIR) are interoperability bridges, not the core.

Honest position: Killer cannot make a classical computer quantum. It
provides the programming, compilation, optimization, simulation, and
orchestration layer for quantum computers. No performance claims are
made until benchmarked against Qiskit, Cirq, and CUDA Quantum.

## Current state (Phase 1, done)

Existing workspace audited: `killer-core` (scene/math/animation),
`killer-render`, `killer-vm` (Killer language VM + Studio API),
`killer-cli`. New crate added without touching their code:

- `crates/killer-quantum` — Rust, **zero external dependencies**
  - `Complex` (f64), seeded xorshift RNG (deterministic measurement)
  - `Register`: exact state-vector simulator, qubit 0 = LSB
  - Gates: H, X, Y, Z, S, T, RX, RY, RZ, CNOT, CZ, SWAP
  - Measurement: single-qubit collapse + measure-all
  - `bell_pair()`, `ghz(n)` helpers; example `examples/bell_ghz.rs`
  - 14 unit tests: gate truth tables, phases, Bell correlation
    (200/200), GHZ probabilities, seeded 50/50 statistics, norm
    preservation over random circuits

Run: `cargo test -p killer-quantum`,
`cargo run -p killer-quantum --example bell_ghz`

### Simple Killer syntax (Phase 2 start, done)

`crates/killer-quantum/src/syntax.rs` — parser + runner, example
`examples/quantum_bell.killer`, runner
`cargo run -p killer-quantum --example quantum_syntax`:

```killer
quantum circuit BellPair {
    qubit q0
    qubit q1
    H(q0)
    CNOT(q0, q1)
    measure q0 -> r0
    measure q1 -> r1
}
```

Gates H X Y Z S T, `RX(q, angle)`/RY/RZ (`pi`/`tau` expressions),
CNOT CZ SWAP; `//` `/* */` `#` comments; semicolons optional;
line:column errors that name the fix (e.g. unknown qubit, duplicate,
wrong arity). Run returns pre-measurement probabilities + seeded
measurement results + shot counts.

**Simple-syntax advantage (honest):** the same Bell pair in Qiskit
needs imports, `QuantumCircuit(2, 2)`, index-based qubits
(`qc.h(0)`, `qc.cx(0, 1)`, `qc.measure([0,1],[0,1])`), then a
backend/transpile/run call; Cirq needs `cirq.LineQubit.range(2)`,
`cirq.Circuit(...)`, a `Simulator()` object. Killer: named qubits,
the circuit is the program, measurement results are named in place,
one command runs it. That is a developer-experience edge only —
Qiskit/Cirq are far ahead on hardware backends, transpiler depth,
noise models, and ecosystem; Killer syntax is not yet wired into
the main Killer VM/type system. (OpenQASM 3 export was added in the
next phase, below; QIR export is still pending.)

### Quantum IR + OpenQASM 3 + optimizer + Grover (Phase 2/3 start, done)

- `crates/killer-quantum/src/ir.rs` — own IR: typed `IrOp`
  (H X Y Z S T RX RY RZ CNOT CZ SWAP Measure), `IrCircuit` with
  builder, `validate()`, `gate_count()`, `depth()`, simulator
  execution, and lowering from Killer syntax (`Circuit::to_ir()`).
- **OpenQASM 3 export** (`IrCircuit::to_openqasm3()`): `OPENQASM 3.0;`,
  `stdgates.inc`, `qubit[n] q;`, `bit[m] c;`, index-mapped gates
  (`cx q[0], q[1];`), `c[r] = measure q[i];`. One-way export only —
  no QIR yet, never submitted to real hardware. (OpenQASM import
  added later — see below.)
- **Optimizer** (peephole, exact rewrites, to fixpoint): self-inverse
  cancellation H·H / X·X / Y·Y / Z·Z / CNOT·CNOT / CZ·CZ / SWAP·SWAP,
  including pairs separated only by disjoint-qubit ops, never across
  a measurement; rotation merging RX/RY/RZ(a)+RX/RY/RZ(b) → (a+b),
  dropping multiples of 2π; S·S→Z, T·T→S. `OptStats` reports
  before/after/cancelled/merged. No commutation analysis beyond
  disjoint qubits, no unitary fusion, no routing/layout yet.
  Demo (`--example quantum_ir`): 8 gates → 3, depth 9 → 4.
- **Grover** (`src/algorithms.rs`): general n-qubit `grover_search`
  (simulator phase-flip oracle + diffusion; optimal iterations
  round(π/(4θ)−½), θ=asin(1/√N)) and 2-qubit pure-IR form
  (`grover_ir_2qubit`, X+CZ oracle, OpenQASM-exportable), plus Killer
  syntax example `examples/quantum_grover.killer`. Verified:
  4 items P=1.000 (1000/1000 shots), 8 items P=0.945,
  16 items P=0.961, 64 items P=0.997 — matching theory.
  The n-qubit oracle is a simulator primitive, not a hardware gate
  decomposition.
- Tests at that point: **33 passed, 0 failed**
  (14 simulator + 6 syntax + 7 IR/optimizer/QASM + 6 Grover).

### Parallel simulator + QFT + Shor-15 (Phase 4/6 start, done)

- **CPU threads, zero deps, no `unsafe`** (`src/lib.rs`): gate
  application splits across `std::thread` scoped threads.
  `Register::with_threads(n, t)`, `set_threads(t)`, `threads()`;
  `Register::new` defaults to available parallelism (cap 16).
  Every gate acts on disjoint amplitude pairs (single-qubit, CNOT),
  single amplitudes (CZ, controlled-phase), or SWAP pairs; the
  halving split gives each thread pairs no other thread touches, so
  results are **bit-identical** to single-threaded (tested: random
  15-qubit circuit incl. CNOT/CZ/CP/SWAP at 1/3/4/8 threads).
  Threads engage only above 8192 amplitudes (spawn cost); reductions
  (probabilities/measurement) stay serial so summation order is
  thread-count independent. New gates: `p(θ)`, `controlled_phase`
  (`cp`). No thread pool yet — scoped spawn per gate; a pool is the
  obvious next step if spawn overhead matters on bigger machines.
- **QFT / inverse QFT** (`src/algorithms.rs`): `qft(reg, qubits)`,
  `inverse_qft`/`iqft` on any subregister (qubits[0] = LSB of the
  subregister value, matching `Register`), H + controlled-phase +
  reversal SWAPs, O(n²) real gates. Verified against the DFT matrix
  definition (2/3-qubit basis inputs), spectator-qubit subregister,
  and QFT→inverse-QFT roundtrip on random states.
- **Shor factor 15** (`shor_factor(n, a, counting_qubits, seed)`,
  `shor_factor_15(seed)`, example `--example quantum_qft_shor`):
  counting register + H + inverse QFT + measurement + continued
  fractions + gcd(a^{r/2}±1, n) are the real algorithm; a=7 gives
  period 4, 15 = 3×5 (also a=2, a=11; a=14≡−1 honestly returns
  `None`). **Honest limit:** controlled modular exponentiation is a
  simulator basis permutation (`apply_basis_permutation`), NOT a
  decomposed reversible-arithmetic gate circuit — on hardware that
  decomposition is most of Shor's cost. Toy numbers only.
- Tests: `cargo test -p killer-quantum` — **43 passed, 0 failed**
  (previous 33 + 4 parallel/CP/permutation + 6 QFT/Shor).

### Benchmark (honest, local only)

`cargo run --release -p killer-quantum --example quantum_bench` —
layers of H+RY+RZ per qubit + CNOT chain. Shared VM: 4 vCPUs
visible but heavily contended (load ~1.5–2.8, CPU pressure ~47%
during runs; effective share ≈1.5 cores), so absolute numbers vary
several-fold run to run. 20-qubit comparison is the identical
237-gate workload at 1 vs 4 threads, 5 interleaved reps, median
reported, final amplitudes verified bit-identical. Runs
2026-12-31 (medians):

| Qubits | Threads | Gates | Gates/sec (range over runs) |
|---|---|---|---|
| 10 | 1 | 262,119 | ~195k–428k |
| 15 | 1 | 8,142 | ~6.6k–10.3k |
| 20 | 1 | 237 | ~184–378 |
| 20 | 4 | 237 | ~213–438 |

20-qubit speedup (4 vs 1 thread, median-of-5): **~1.0–1.18×** under
contention; best individual reps in the quietest run were 0.61s
serial vs 0.42s parallel (~1.45×), consistent with the ~1.5-core
effective share — this VM cannot show what 4 dedicated cores would.
A 2-thread probe was often fastest here (less oversubscription).
No comparison claim vs Qiskit/Cirq/CUDA Quantum until benchmarked
head-to-head on the same machine/workload. No GPU yet.

### Noise model + error mitigation basics (done)

- `crates/killer-quantum/src/noise.rs`, example
  `--example quantum_noise`. Mixed states cannot live in a state
  vector, so gate noise acts on an exact **density matrix**
  (`DensityMatrix`, Kraus channels, capped at 10 qubits =
  16 MB; gates H/X/Y/Z/CNOT/CZ/SWAP on rho so noise can be
  interleaved between gates). Channels per qubit: depolarizing
  (replacement probability p), amplitude damping (T1, gamma),
  phase damping (coherence x sqrt(1-gamma)) and dephasing
  (random-Z, coherence x (1-2p)). Readout error is separate:
  independent per-qubit confusion (p01/p10) on sampling
  probabilities/counts. `NoiseModel` bundles uniform strengths;
  all-zero is exactly noiseless; `scaled(f)` amplifies gate noise
  for ZNE (readout deliberately not scaled).
- **Mitigation basics:** readout correction by confusion-matrix
  inversion (clip + renormalise; `Err` when p01+p10=1), and
  zero-noise extrapolation (`zne_extrapolate`/`zne_estimate`/
  `zne_probabilities`, Linear least-squares or Richardson
  polynomial). Demo: Bell correlation 0.9513 at 1x depolarizing
  p=0.05/qubit -> ZNE Linear 0.9958, Richardson 1.0000 (ideal 1);
  Grover-8 P(marked) 0.9453 ideal -> 0.7405 noisy+readout ->
  0.8684 readout-corrected (gate noise remains, as expected).
- Tests: `cargo test -p killer-quantum` — **58 passed, 0 failed**
  (previous 43 + 15 noise/mitigation: no-noise identity incl.
  coherences, Bell/Grover degrade monotonically toward uniform,
  damping/dephasing witnesses, readout + ZNE recover closer to
  ideal, singular/invalid inputs error honestly).
- **Honest limits:** Markovian single-qubit uncorrelated channels
  only — no crosstalk, leakage, coherent or correlated errors,
  no two-qubit-gate channels, parameters are user constants not
  calibrated device data, no automatic noise-after-every-gate
  runner yet. ZNE/readout correction assume known rates/scales;
  simulator noise scaling is exact, so Richardson can look
  unrealistically exact here vs hardware gate-folding. No PEC /
  CDR / symmetry verification yet.

### Honest limits of Phase 1

- Exact state-vector is exponential: 16 bytes/amplitude.
  20 qubits = 16 MB, 25 = 512 MB, 30 = 16 GB (guard at 30).
- CPU threads only (scoped spawn per gate, no pool, no GPU).
  Noise/density-matrix support exists but is capped at 10 qubits
  (section above). Shor's modular exponentiation
  is a simulator permutation, not a gate decomposition (above).
- Killer syntax is a front-end parser in the quantum crate, not yet
  integrated into the main Killer VM/type system (no no-cloning
  type checks, no classical control flow/feedback yet).
- One pre-existing workspace test failure unrelated to quantum:
  `killer-vm tests::advanced_fruit_heroes_team` expects `GrapesHero`,
  script now yields `Grape2` (from the earlier Grape 2.0 switch).

## Architecture (target)

```
Killer source (.killer)
  quantum types: qubit, gate, circuit, measurement (linear/ownership:
  no-cloning enforced by type system — qubit cannot be copied)
        |
Killer Quantum IR (own IR: ops, control flow, classical feedback)
        |
Optimizer: gate fusion/cancellation, commutation, depth reduction,
           qubit mapping/routing, noise-aware layout
        |
   +----+-----------+--------------+
   |                |              |
Simulator        OpenQASM 3     QIR
(state-vector,   export/import  export
 tensor-network,                (LLVM/MLIR bridge)
 density-matrix)
   |
CPU threads / GPU kernels        QPU providers (hardware backends)
```

## Roadmap

1. **Quantum Core** ✅ — qubit register, gates, measurement, simulator.
2. **Quantum IR + compiler** — ✅ circuit IR in Rust, validation,
   Killer syntax, OpenQASM 3 export + 2.0/3.0 import (subset). Remaining:
   QIR export, wiring into main Killer VM/type system.
3. **Optimizer** — ✅ cancellation + rotation/phase merging (above).
   Remaining: gate fusion, commutation, depth reduction, qubit
   allocation/routing; benchmark vs Qiskit transpiler.
4. **High-performance simulator** — ✅ CPU parallelism (scoped
   std threads, zero-dep, bit-identical results). Remaining: own
   thread pool, GPU kernels, tensor-network engine;
   density-matrix noise engine ✅ (<=10 qubits, above).
5. **Hardware** — QIR/OpenQASM submission to real QPUs via provider
   interfaces; error mitigation (readout correction, ZNE).
6. **Hybrid** — CPU+GPU+QPU scheduling in Killer runtime, KORE data
   integration, variational algorithms (VQE/QAOA), ✅ Grover,
   ✅ QFT + Shor-15 demo (modular exponentiation still a simulator
   permutation, not decomposed).

## Design decisions

- Build core in **Rust first**, expose through **Killer itself** —
  realistic foundation before syntax.
- Own IR; bridge to LLVM IR / MLIR / QIR / OpenQASM 3.1 for interop.
- Benchmarks before claims: simulator speed/memory vs established
  simulators, circuit depth/gate count vs Qiskit/Cirq optimizers.


### OpenQASM import (done)

- `crates/killer-quantum/src/qasm.rs`: `IrCircuit::from_openqasm(src)`
  / `parse_openqasm` — own zero-dependency parser for the OpenQASM
  2.0/3.0 subset that maps onto Killer IR: qubit/bit registers
  (`qubit[n]`, `qreg`, multiple registers concatenate), gates
  h/x/y/z/s/t/sdg/tdg/id, rx/ry/rz with angle expressions
  (`pi/2`, `-0.5`, `2*pi/3`), cx/cz/swap, whole-register broadcast,
  both measure spellings, comments, barrier dropped.
- Unsupported constructs (custom `gate`, classical control, `reset`,
  gates outside the IR set like `ccx`/`u3`) fail with clear
  line:col errors — never silent wrong results.
- Export now prints full round-trip float precision, and
  export → import reproduces identical ops/probabilities (tested).
- Demo: `cargo run -p killer-quantum --example quantum_qasm`.
- Still not done: QIR, custom gate definitions, classical control,
  hardware submission.
