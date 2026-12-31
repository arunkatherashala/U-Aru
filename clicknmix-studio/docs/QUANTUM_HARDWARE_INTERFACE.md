# Killer Quantum — Provider / Hardware Interface

Status: interface implemented and tested. **No job has been submitted to
real quantum hardware by Killer.** There is no bundled provider SDK, no
account, and no credential anywhere in this code. What exists is an
honest seam where a real provider can be attached, plus the simulator
behind the same trait, labelled as a simulator everywhere.

Code: `crates/killer-quantum/src/provider.rs`
Demo: `cargo run -p killer-quantum --example quantum_provider`

## Backends

| Backend | Kind label | `is_hardware` |
|---|---|---|
| `SimulatorProvider` | `simulator (classical state-vector, NOT quantum hardware)` | `Some(false)` |
| `ExternalCommandProvider` | `external-command (user-configured; Killer cannot verify whether it is hardware or a simulator)` | `None` (unknown) |

The label is carried in capabilities, doctor reports, submissions and
results, so a simulator result can never be quietly presented as a
hardware result. Simulator results also include exact pre-measurement
probabilities; external results never do (hardware cannot provide them).

## Trait

```rust
pub trait QuantumProvider {
    fn capabilities(&self) -> ProviderCapabilities; // name, kind, max_qubits, max_shots
    fn doctor(&mut self) -> DoctorReport;           // readiness, never fabricated
    fn submit(&mut self, request: &JobRequest) -> Result<JobSubmission, ProviderError>;
    fn poll(&mut self, job_id: &JobId) -> Result<JobStatus, ProviderError>;
    fn result(&mut self, job_id: &JobId) -> Result<JobResult, ProviderError>;
}
```

Types: `JobRequest { circuit: IrCircuit, shots, seed }`,
`JobSubmission { job_id, provider_name, backend_label, status }`,
`JobStatus::{Queued, Running, Completed, Failed, Cancelled, Unknown}`,
`JobResult { job_id, provider_name, backend_label, is_simulator, shots,
counts, probabilities }`. Counts keys are measurement bitstrings in
result-slot order (first measured result leftmost).

## Validation (before any backend work)

- Circuit must pass `IrCircuit::validate()`.
- Qubits: `1..=max_qubits` (simulator default 20 = 16 MiB state, hard
  ceiling 24; external default 127, configurable).
- Shots: `1..=max_shots` (default 100,000).
- At least one measurement, no duplicate result names, non-empty name.

## External provider command

Killer invokes a user-supplied program **without a shell**. The child
inherits the process environment, so the command reads its own
credentials (e.g. an IBM/Braket token env var) itself — Killer never
reads, stores or prints them, and no credential belongs in code or in
these settings.

Configuration (environment only):

| Variable | Meaning |
|---|---|
| `KILLER_QUANTUM_PROVIDER` | `simulator` or `external` (unset = error, no silent default) |
| `KILLER_QUANTUM_PROVIDER_CMD` | program to execute for the external backend |
| `KILLER_QUANTUM_PROVIDER_ARGS` | extra args, whitespace-split (no quoting) |
| `KILLER_QUANTUM_PROVIDER_NAME` | display name (default `external-command`) |
| `KILLER_QUANTUM_MAX_QUBITS` / `KILLER_QUANTUM_MAX_SHOTS` | job limits |
| `KILLER_QUANTUM_TIMEOUT_SECS` | per-invocation timeout (default 120) |

Protocol (JSON on stdout; job JSON on stdin for `submit`):

```text
<cmd> [args...] doctor          -> {"ready":true,"detail":"..."}
<cmd> [args...] submit          <- {"format":"openqasm3","name":"bell","num_qubits":2,
                                    "shots":1024,"seed":null,"result_names":["r0","r1"],
                                    "openqasm":"OPENQASM 3.0;\n..."}
                                -> {"job_id":"...","status":"queued"}
<cmd> [args...] poll <job_id>   -> {"status":"queued|running|completed|failed|cancelled"}
<cmd> [args...] result <job_id> -> {"status":"completed","shots":1024,
                                    "counts":{"00":512,"11":512}}
```

A typical provider command is a small script the user writes against
their provider's SDK (Qiskit Runtime, Braket, IonQ, ...) that translates
this protocol. That script — and its credentials — live outside Killer.

## Doctor / readiness

`doctor_from_env()` / `provider.doctor()` report each check with
pass/fail and detail. With nothing configured the report is
`ready: NO` and submit/poll/result return
`ProviderError::NotConfigured` naming the env vars to set. There is no
fallback that runs the simulator and calls it hardware.

## Errors, never fake results

- `NotConfigured` — no external command configured / no provider chosen.
- `Validation` — qubit/shot/measurement limits, bad env values.
- `JobNotFound`, `NotReady(status)` — result before completion returns
  the status, not invented counts.
- `Command` / `CommandFailed { status, stderr }` — spawn failure,
  timeout (child is killed), non-zero exit.
- `Protocol` — malformed JSON, missing fields, counts keys that are not
  0/1 bitstrings, inconsistent widths, or counts that do not sum to
  the reported shots.

## Honest limits / next steps

- No transpilation to a hardware gate set, qubit mapping or routing yet;
  the OpenQASM 3 payload uses Killer IR gates (`h x y z s t rx ry rz cx
  cz swap`, measure) and a real provider command may need to transpile.
- No async runtime: `poll` is caller-driven; each external call is one
  subprocess invocation with a timeout.
- The external backend cannot verify the command really talks to
  hardware — that trust is the user's, and the label says so.
- Next: a reference provider-command script against one real provider
  (user's account), transpiler pass, then hybrid scheduling.
