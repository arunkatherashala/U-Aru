//! Quantum provider / hardware interface — honest by construction.
//!
//! Two backends implement [`QuantumProvider`]:
//!
//! - [`SimulatorProvider`] — Killer's own state-vector simulator. It is
//!   labelled `simulator` in every capability, doctor report and result.
//!   It is **not** quantum hardware and never claims to be.
//! - [`ExternalCommandProvider`] — a bridge to a user-configured external
//!   command (e.g. a small script the user writes against IBM Quantum,
//!   Braket, IonQ, ...). Killer ships no provider SDK, no account and no
//!   credentials. The command is configured by environment variables, is
//!   invoked without a shell, and inherits the process environment so the
//!   *command itself* can read its own credential env vars. Killer never
//!   reads, stores or prints those credentials.
//!
//! If no external provider is configured, submit/poll/result return
//! [`ProviderError::NotConfigured`] — there is no silent fallback to the
//! simulator dressed up as hardware, and no fabricated counts.
//!
//! External command protocol (JSON on stdout, job JSON on stdin):
//! ```text
//! <cmd> [args...] doctor          -> {"ready":true,"detail":"..."}
//! <cmd> [args...] submit          <- job JSON on stdin (see JobRequest::payload_json)
//!                                 -> {"job_id":"...","status":"queued"}
//! <cmd> [args...] poll <job_id>   -> {"status":"queued|running|completed|failed|cancelled"}
//! <cmd> [args...] result <job_id> -> {"status":"completed","shots":1024,
//!                                     "counts":{"00":512,"11":512}}
//! ```
//! Counts keys are measurement bitstrings in result-slot order
//! (first measured result leftmost), matching the simulator backend.
//! Counts are validated: keys must be `0`/`1` strings and must sum to the
//! reported shot count, otherwise the response is a protocol error.

use crate::ir::IrCircuit;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const ENV_PROVIDER: &str = "KILLER_QUANTUM_PROVIDER";
pub const ENV_PROVIDER_CMD: &str = "KILLER_QUANTUM_PROVIDER_CMD";
pub const ENV_PROVIDER_ARGS: &str = "KILLER_QUANTUM_PROVIDER_ARGS";
pub const ENV_PROVIDER_NAME: &str = "KILLER_QUANTUM_PROVIDER_NAME";
pub const ENV_MAX_QUBITS: &str = "KILLER_QUANTUM_MAX_QUBITS";
pub const ENV_MAX_SHOTS: &str = "KILLER_QUANTUM_MAX_SHOTS";
pub const ENV_TIMEOUT_SECS: &str = "KILLER_QUANTUM_TIMEOUT_SECS";

/// Default simulator cap: 20 qubits = 2^20 amplitudes = 16 MiB of state.
/// Exact state-vector memory doubles per qubit; the cap is a memory
/// guard, not a hardware limit.
pub const SIMULATOR_DEFAULT_MAX_QUBITS: usize = 20;
/// Hard simulator ceiling even if configured higher (24q = 256 MiB).
pub const SIMULATOR_HARD_MAX_QUBITS: usize = 24;
pub const SIMULATOR_DEFAULT_MAX_SHOTS: u32 = 100_000;
pub const EXTERNAL_DEFAULT_MAX_QUBITS: usize = 127;
pub const EXTERNAL_DEFAULT_MAX_SHOTS: u32 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendKind {
    Simulator,
    ExternalCommand,
}

impl BackendKind {
    pub fn label(self) -> &'static str {
        match self {
            BackendKind::Simulator => "simulator (classical state-vector, NOT quantum hardware)",
            BackendKind::ExternalCommand => {
                "external-command (user-configured; Killer cannot verify whether it is hardware or a simulator)"
            }
        }
    }
    /// `Some(false)` only for the simulator. For an external command the
    /// honest answer is unknown — the user's command decides.
    pub fn is_hardware(self) -> Option<bool> {
        match self {
            BackendKind::Simulator => Some(false),
            BackendKind::ExternalCommand => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderCapabilities {
    pub name: String,
    pub kind: BackendKind,
    pub max_qubits: usize,
    pub max_shots: u32,
    /// Job payload format accepted by `submit`.
    pub payload_format: &'static str,
}

impl ProviderCapabilities {
    pub fn backend_label(&self) -> &'static str {
        self.kind.label()
    }
}

#[derive(Clone, Debug)]
pub struct JobRequest {
    pub circuit: IrCircuit,
    pub shots: u32,
    /// Simulator seed (deterministic counts). Ignored by external
    /// providers unless their command uses the payload field.
    pub seed: Option<u64>,
}

impl JobRequest {
    pub fn new(circuit: IrCircuit, shots: u32) -> Self {
        Self { circuit, shots, seed: None }
    }
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// Validate against a provider's limits. Every provider calls this
    /// before doing any work.
    pub fn validate(&self, caps: &ProviderCapabilities) -> Result<()> {
        self.circuit
            .validate()
            .map_err(|e| ProviderError::Validation(e.to_string()))?;
        let n = self.circuit.num_qubits();
        if n == 0 || n > caps.max_qubits {
            return Err(ProviderError::Validation(format!(
                "circuit uses {n} qubits; provider '{}' allows 1..={}",
                caps.name, caps.max_qubits
            )));
        }
        if self.shots == 0 || self.shots > caps.max_shots {
            return Err(ProviderError::Validation(format!(
                "shots must be 1..={} for provider '{}', got {}",
                caps.max_shots, caps.name, self.shots
            )));
        }
        if self.circuit.result_names.is_empty() {
            return Err(ProviderError::Validation(
                "circuit has no measurements; a provider job must measure at least one qubit \
                 (counts would otherwise be meaningless)"
                    .into(),
            ));
        }
        let mut names = self.circuit.result_names.clone();
        names.sort();
        if names.windows(2).any(|w| w[0] == w[1]) {
            return Err(ProviderError::Validation(
                "duplicate measurement result names".into(),
            ));
        }
        if self.circuit.name.trim().is_empty() {
            return Err(ProviderError::Validation("circuit name is empty".into()));
        }
        Ok(())
    }

    /// OpenQASM 3 payload for this job (validated first).
    pub fn openqasm_payload(&self, caps: &ProviderCapabilities) -> Result<String> {
        self.validate(caps)?;
        Ok(self.circuit.to_openqasm3())
    }

    /// JSON job payload sent to an external provider command on stdin.
    pub fn payload_json(&self, caps: &ProviderCapabilities) -> Result<String> {
        let qasm = self.openqasm_payload(caps)?;
        Ok(format!(
            "{{\"format\":\"openqasm3\",\"name\":{},\"num_qubits\":{},\"shots\":{},\"seed\":{},\"result_names\":[{}],\"openqasm\":{}}}",
            json_string(&self.circuit.name),
            self.circuit.num_qubits(),
            self.shots,
            self.seed.map_or("null".into(), |s| s.to_string()),
            self.circuit
                .result_names
                .iter()
                .map(|n| json_string(n))
                .collect::<Vec<_>>()
                .join(","),
            json_string(&qasm),
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JobId(pub String);
impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running,
    Completed,
    Failed(String),
    Cancelled,
    /// Provider returned a status string Killer does not recognise;
    /// kept verbatim instead of guessed.
    Unknown(String),
}

impl JobStatus {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "queued" | "pending" | "submitted" => JobStatus::Queued,
            "running" | "in_progress" | "executing" => JobStatus::Running,
            "completed" | "complete" | "done" | "succeeded" | "success" => JobStatus::Completed,
            "failed" | "error" => JobStatus::Failed(s.to_string()),
            "cancelled" | "canceled" => JobStatus::Cancelled,
            other => JobStatus::Unknown(other.to_string()),
        }
    }
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            JobStatus::Completed | JobStatus::Failed(_) | JobStatus::Cancelled
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobSubmission {
    pub job_id: JobId,
    pub provider_name: String,
    pub backend_label: &'static str,
    pub status: JobStatus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JobResult {
    pub job_id: JobId,
    pub provider_name: String,
    pub backend_label: &'static str,
    /// True only for the simulator backend.
    pub is_simulator: bool,
    pub shots: u32,
    /// Bitstring (result-slot order) -> count. Sums to `shots`.
    pub counts: BTreeMap<String, u64>,
    /// Exact pre-measurement probabilities; simulator only, `None` for
    /// external providers (hardware cannot provide these).
    pub probabilities: Option<Vec<f64>>,
}

impl JobResult {
    fn validate_counts(&self) -> Result<()> {
        if self.counts.is_empty() {
            return Err(ProviderError::Protocol(
                "provider result has empty counts".into(),
            ));
        }
        let mut total: u64 = 0;
        let mut width: Option<usize> = None;
        for (k, v) in &self.counts {
            if k.is_empty() || !k.bytes().all(|b| b == b'0' || b == b'1') {
                return Err(ProviderError::Protocol(format!(
                    "counts key {k:?} is not a 0/1 bitstring"
                )));
            }
            match width {
                None => width = Some(k.len()),
                Some(w) if w != k.len() => {
                    return Err(ProviderError::Protocol(
                        "counts keys have inconsistent widths".into(),
                    ))
                }
                _ => {}
            }
            total = total.checked_add(*v).ok_or_else(|| {
                ProviderError::Protocol("counts overflow".into())
            })?;
        }
        if total != self.shots as u64 {
            return Err(ProviderError::Protocol(format!(
                "counts sum to {total} but shots = {}",
                self.shots
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoctorCheck {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoctorReport {
    pub provider_name: String,
    pub backend_label: &'static str,
    pub ready: bool,
    pub checks: Vec<DoctorCheck>,
}

impl DoctorReport {
    pub fn render(&self) -> String {
        let mut s = format!(
            "quantum provider doctor: {} [{}]\nready: {}\n",
            self.provider_name,
            self.backend_label,
            if self.ready { "yes" } else { "NO" }
        );
        for c in &self.checks {
            s.push_str(&format!(
                "  [{}] {}: {}\n",
                if c.ok { "ok" } else { "FAIL" },
                c.name,
                c.detail
            ));
        }
        s
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderError {
    /// No external provider configured. Never silently substituted.
    NotConfigured(String),
    Validation(String),
    JobNotFound(JobId),
    /// Result requested before the job completed.
    NotReady(JobStatus),
    /// External command could not be spawned / timed out.
    Command(String),
    /// External command exited non-zero.
    CommandFailed { status: String, stderr: String },
    /// External command output did not match the documented protocol.
    Protocol(String),
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProviderError::NotConfigured(h) => write!(f, "no quantum provider configured: {h}"),
            ProviderError::Validation(m) => write!(f, "job validation failed: {m}"),
            ProviderError::JobNotFound(id) => write!(f, "unknown job id: {id}"),
            ProviderError::NotReady(s) => write!(f, "job not finished yet (status: {s:?})"),
            ProviderError::Command(m) => write!(f, "provider command error: {m}"),
            ProviderError::CommandFailed { status, stderr } => {
                write!(f, "provider command failed ({status}): {stderr}")
            }
            ProviderError::Protocol(m) => write!(f, "provider protocol error: {m}"),
        }
    }
}
impl std::error::Error for ProviderError {}

type Result<T> = std::result::Result<T, ProviderError>;

/// A quantum execution backend: simulator or external provider.
pub trait QuantumProvider {
    fn capabilities(&self) -> ProviderCapabilities;
    /// Readiness checks; must not fabricate readiness.
    fn doctor(&mut self) -> DoctorReport;
    fn submit(&mut self, request: &JobRequest) -> Result<JobSubmission>;
    fn poll(&mut self, job_id: &JobId) -> Result<JobStatus>;
    fn result(&mut self, job_id: &JobId) -> Result<JobResult>;
}

// ---------------------------------------------------------------- simulator

/// Killer's classical state-vector simulator as a provider. Labelled
/// simulator everywhere; results carry exact probabilities, which real
/// hardware cannot provide — one more reason the label matters.
pub struct SimulatorProvider {
    max_qubits: usize,
    max_shots: u32,
    next_id: u64,
    jobs: HashMap<String, JobResult>,
}

impl Default for SimulatorProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatorProvider {
    pub fn new() -> Self {
        Self::with_limits(SIMULATOR_DEFAULT_MAX_QUBITS, SIMULATOR_DEFAULT_MAX_SHOTS)
    }
    pub fn with_limits(max_qubits: usize, max_shots: u32) -> Self {
        Self {
            max_qubits: max_qubits.clamp(1, SIMULATOR_HARD_MAX_QUBITS),
            max_shots: max_shots.max(1),
            next_id: 1,
            jobs: HashMap::new(),
        }
    }
}

impl QuantumProvider for SimulatorProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            name: "killer-simulator".into(),
            kind: BackendKind::Simulator,
            max_qubits: self.max_qubits,
            max_shots: self.max_shots,
            payload_format: "killer-ir (OpenQASM 3 export available)",
        }
    }

    fn doctor(&mut self) -> DoctorReport {
        let caps = self.capabilities();
        DoctorReport {
            provider_name: caps.name.clone(),
            backend_label: caps.backend_label(),
            ready: true,
            checks: vec![
                DoctorCheck {
                    name: "backend kind".into(),
                    ok: true,
                    detail: "classical state-vector simulator — NOT quantum hardware".into(),
                },
                DoctorCheck {
                    name: "limits".into(),
                    ok: true,
                    detail: format!(
                        "max {} qubits ({} MiB state), max {} shots",
                        caps.max_qubits,
                        (1usize << caps.max_qubits) * 16 / (1024 * 1024),
                        caps.max_shots
                    ),
                },
            ],
        }
    }

    fn submit(&mut self, request: &JobRequest) -> Result<JobSubmission> {
        let caps = self.capabilities();
        request.validate(&caps)?;
        // Deterministic default seed so simulator counts are reproducible;
        // documented, not hidden randomness.
        let base_seed = request.seed.unwrap_or(42);
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        let mut probabilities = None;
        for shot in 0..request.shots as u64 {
            let run = request
                .circuit
                .run(base_seed.wrapping_add(shot))
                .map_err(|e| ProviderError::Validation(e.to_string()))?;
            if probabilities.is_none() {
                probabilities = Some(run.probabilities.clone());
            }
            // Measurements come back in op order; emit in result-slot
            // order to match the external protocol.
            let mut bits = vec![b'0'; request.circuit.result_names.len()];
            for (name, value) in &run.measurements {
                if let Some(slot) = request.circuit.result_names.iter().position(|n| n == name) {
                    bits[slot] = if *value == 0 { b'0' } else { b'1' };
                }
            }
            *counts
                .entry(String::from_utf8(bits).expect("bits are ascii"))
                .or_insert(0) += 1;
        }
        let job_id = JobId(format!("sim-{}", self.next_id));
        self.next_id += 1;
        let result = JobResult {
            job_id: job_id.clone(),
            provider_name: caps.name.clone(),
            backend_label: caps.backend_label(),
            is_simulator: true,
            shots: request.shots,
            counts,
            probabilities,
        };
        result.validate_counts()?;
        self.jobs.insert(job_id.0.clone(), result);
        Ok(JobSubmission {
            job_id,
            backend_label: caps.backend_label(),
            provider_name: caps.name,
            status: JobStatus::Completed,
        })
    }

    fn poll(&mut self, job_id: &JobId) -> Result<JobStatus> {
        if self.jobs.contains_key(&job_id.0) {
            Ok(JobStatus::Completed)
        } else {
            Err(ProviderError::JobNotFound(job_id.clone()))
        }
    }

    fn result(&mut self, job_id: &JobId) -> Result<JobResult> {
        self.jobs
            .get(&job_id.0)
            .cloned()
            .ok_or_else(|| ProviderError::JobNotFound(job_id.clone()))
    }
}

// ---------------------------------------------------------- external command

#[derive(Clone, Debug)]
pub struct ExternalConfig {
    pub name: String,
    /// Program to execute (no shell). Looked up in PATH by the OS.
    pub program: String,
    pub args: Vec<String>,
    pub max_qubits: usize,
    pub max_shots: u32,
    pub timeout: Duration,
}

/// Bridge to a user-configured external provider command. With no
/// configuration every operation fails with `NotConfigured`.
pub struct ExternalCommandProvider {
    config: Option<ExternalConfig>,
}

impl ExternalCommandProvider {
    pub fn unconfigured() -> Self {
        Self { config: None }
    }
    pub fn with_config(config: ExternalConfig) -> Self {
        Self { config: Some(config) }
    }
    pub fn is_configured(&self) -> bool {
        self.config.is_some()
    }

    /// Read configuration from the environment. Only non-secret settings
    /// are read here; credentials stay in whatever env vars the user's
    /// command itself expects (the child inherits the environment).
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let Some(program) = get(ENV_PROVIDER_CMD).filter(|v| !v.trim().is_empty()) else {
            return Ok(Self::unconfigured());
        };
        let parse_num = |key: &str| -> Result<Option<u64>> {
            match get(key).filter(|v| !v.trim().is_empty()) {
                None => Ok(None),
                Some(v) => v
                    .trim()
                    .parse::<u64>()
                    .map(Some)
                    .map_err(|_| {
                        ProviderError::Validation(format!("{key}={v:?} is not a positive integer"))
                    }),
            }
        };
        let max_qubits = parse_num(ENV_MAX_QUBITS)?
            .map(|v| v as usize)
            .unwrap_or(EXTERNAL_DEFAULT_MAX_QUBITS);
        let max_shots = parse_num(ENV_MAX_SHOTS)?
            .map(|v| v.min(u32::MAX as u64) as u32)
            .unwrap_or(EXTERNAL_DEFAULT_MAX_SHOTS);
        let timeout_secs = parse_num(ENV_TIMEOUT_SECS)?.unwrap_or(120);
        if max_qubits == 0 || max_shots == 0 || timeout_secs == 0 {
            return Err(ProviderError::Validation(
                "quantum provider limits/timeout must be >= 1".into(),
            ));
        }
        Ok(Self::with_config(ExternalConfig {
            name: get(ENV_PROVIDER_NAME)
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| "external-command".into()),
            program: program.trim().to_string(),
            // Whitespace-split, no quoting — documented limitation.
            args: get(ENV_PROVIDER_ARGS)
                .map(|v| v.split_whitespace().map(str::to_string).collect())
                .unwrap_or_default(),
            max_qubits,
            max_shots,
            timeout: Duration::from_secs(timeout_secs),
        }))
    }

    fn not_configured() -> ProviderError {
        ProviderError::NotConfigured(format!(
            "set {ENV_PROVIDER_CMD} to your provider command (it reads its own credentials \
             from the environment), or explicitly use the simulator backend — Killer will \
             not pretend the simulator is hardware"
        ))
    }

    fn config(&self) -> Result<&ExternalConfig> {
        self.config.as_ref().ok_or_else(Self::not_configured)
    }

    /// Run `<program> [args...] <verb> [job_id]`, feeding `stdin_payload`.
    fn invoke(&self, verb: &str, job_id: Option<&JobId>, stdin_payload: &str) -> Result<String> {
        let cfg = self.config()?;
        let mut cmd = Command::new(&cfg.program);
        cmd.args(&cfg.args).arg(verb);
        if let Some(id) = job_id {
            cmd.arg(&id.0);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                ProviderError::Command(format!("cannot run {:?}: {e}", cfg.program))
            })?;
        if let Some(mut stdin) = child.stdin.take() {
            let payload = stdin_payload.to_string();
            std::thread::spawn(move || {
                let _ = stdin.write_all(payload.as_bytes());
            });
        }
        let mut out_pipe = child.stdout.take();
        let out_thread = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(p) = out_pipe.as_mut() {
                let _ = p.read_to_string(&mut s);
            }
            s
        });
        let mut err_pipe = child.stderr.take();
        let err_thread = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(p) = err_pipe.as_mut() {
                let _ = p.read_to_string(&mut s);
            }
            s
        });
        let deadline = Instant::now() + cfg.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(ProviderError::Command(format!(
                            "provider command timed out after {:?} on '{verb}'",
                            cfg.timeout
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => return Err(ProviderError::Command(e.to_string())),
            }
        };
        let stdout = out_thread.join().unwrap_or_default();
        let stderr = err_thread.join().unwrap_or_default();
        if !status.success() {
            return Err(ProviderError::CommandFailed {
                status: status.to_string(),
                stderr: stderr.trim().chars().take(500).collect(),
            });
        }
        Ok(stdout)
    }
}

impl QuantumProvider for ExternalCommandProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        match &self.config {
            Some(cfg) => ProviderCapabilities {
                name: cfg.name.clone(),
                kind: BackendKind::ExternalCommand,
                max_qubits: cfg.max_qubits,
                max_shots: cfg.max_shots,
                payload_format: "openqasm3 (JSON envelope on stdin)",
            },
            None => ProviderCapabilities {
                name: "external-command (not configured)".into(),
                kind: BackendKind::ExternalCommand,
                max_qubits: 0,
                max_shots: 0,
                payload_format: "openqasm3 (JSON envelope on stdin)",
            },
        }
    }

    fn doctor(&mut self) -> DoctorReport {
        let caps = self.capabilities();
        let Some(cfg) = &self.config else {
            return DoctorReport {
                provider_name: caps.name.clone(),
                backend_label: caps.backend_label(),
                ready: false,
                checks: vec![DoctorCheck {
                    name: "configuration".into(),
                    ok: false,
                    detail: Self::not_configured().to_string(),
                }],
            };
        };
        let mut checks = vec![DoctorCheck {
            name: "configuration".into(),
            ok: true,
            detail: format!(
                "command {:?} ({} extra args), max {} qubits, max {} shots, timeout {:?}; \
                 credentials are the command's own env vars — Killer does not read them",
                cfg.program,
                cfg.args.len(),
                cfg.max_qubits,
                cfg.max_shots,
                cfg.timeout
            ),
        }];
        let ready = match self.invoke("doctor", None, "") {
            Ok(out) => match json_bool_field(&out, "ready") {
                Some(ready) => {
                    checks.push(DoctorCheck {
                        name: "provider doctor".into(),
                        ok: ready,
                        detail: json_string_field(&out, "detail")
                            .unwrap_or_else(|| out.trim().chars().take(300).collect()),
                    });
                    ready
                }
                None => {
                    checks.push(DoctorCheck {
                        name: "provider doctor".into(),
                        ok: false,
                        detail: format!(
                            "command answered but without a boolean \"ready\" field: {}",
                            out.trim().chars().take(300).collect::<String>()
                        ),
                    });
                    false
                }
            },
            Err(e) => {
                checks.push(DoctorCheck {
                    name: "provider doctor".into(),
                    ok: false,
                    detail: e.to_string(),
                });
                false
            }
        };
        DoctorReport {
            provider_name: caps.name.clone(),
            backend_label: caps.backend_label(),
            ready,
            checks,
        }
    }

    fn submit(&mut self, request: &JobRequest) -> Result<JobSubmission> {
        let caps = self.capabilities();
        // Fail on missing configuration before validation so the error
        // names the real problem.
        self.config()?;
        let payload = request.payload_json(&caps)?;
        let out = self.invoke("submit", None, &payload)?;
        let job_id = json_string_field(&out, "job_id")
            .filter(|s| !s.is_empty())
            .map(JobId)
            .ok_or_else(|| {
                ProviderError::Protocol(format!(
                    "submit response has no \"job_id\": {}",
                    out.trim().chars().take(300).collect::<String>()
                ))
            })?;
        let status = json_string_field(&out, "status")
            .map(|s| JobStatus::parse(&s))
            .unwrap_or(JobStatus::Queued);
        Ok(JobSubmission {
            job_id,
            backend_label: caps.backend_label(),
            provider_name: caps.name,
            status,
        })
    }

    fn poll(&mut self, job_id: &JobId) -> Result<JobStatus> {
        self.config()?;
        let out = self.invoke("poll", Some(job_id), "")?;
        json_string_field(&out, "status")
            .map(|s| JobStatus::parse(&s))
            .ok_or_else(|| {
                ProviderError::Protocol(format!(
                    "poll response has no \"status\": {}",
                    out.trim().chars().take(300).collect::<String>()
                ))
            })
    }

    fn result(&mut self, job_id: &JobId) -> Result<JobResult> {
        let caps = self.capabilities();
        self.config()?;
        let out = self.invoke("result", Some(job_id), "")?;
        if let Some(status) = json_string_field(&out, "status").map(|s| JobStatus::parse(&s)) {
            if status != JobStatus::Completed {
                return Err(ProviderError::NotReady(status));
            }
        }
        let shots = json_u64_field(&out, "shots")
            .filter(|v| *v > 0 && *v <= u32::MAX as u64)
            .map(|v| v as u32)
            .ok_or_else(|| {
                ProviderError::Protocol("result response has no valid \"shots\"".into())
            })?;
        let counts = json_counts_field(&out).ok_or_else(|| {
            ProviderError::Protocol("result response has no valid \"counts\" object".into())
        })?;
        let result = JobResult {
            job_id: job_id.clone(),
            backend_label: caps.backend_label(),
            provider_name: caps.name,
            is_simulator: false,
            shots,
            counts,
            probabilities: None,
        };
        result.validate_counts()?;
        Ok(result)
    }
}

// ------------------------------------------------------------- env selection

/// Select a provider from the environment:
/// `KILLER_QUANTUM_PROVIDER=simulator|external`. Unset is an error —
/// the caller must choose explicitly, so simulator results are never
/// mistaken for hardware results.
pub fn provider_from_env() -> Result<Box<dyn QuantumProvider>> {
    provider_from_lookup(|k| std::env::var(k).ok())
}

pub fn provider_from_lookup(
    get: impl Fn(&str) -> Option<String> + Clone,
) -> Result<Box<dyn QuantumProvider>> {
    match get(ENV_PROVIDER).map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("simulator") => Ok(Box::new(SimulatorProvider::new())),
        Some("external") => Ok(Box::new(ExternalCommandProvider::from_lookup(get)?)),
        Some(other) => Err(ProviderError::Validation(format!(
            "{ENV_PROVIDER}={other:?}: expected \"simulator\" or \"external\""
        ))),
        None => Err(ProviderError::NotConfigured(format!(
            "set {ENV_PROVIDER}=simulator for Killer's simulator, or \
             {ENV_PROVIDER}=external with {ENV_PROVIDER_CMD} for a real provider command"
        ))),
    }
}

/// Doctor report for whatever the environment selects; never panics and
/// never reports ready when nothing is configured.
pub fn doctor_from_lookup(get: impl Fn(&str) -> Option<String> + Clone) -> DoctorReport {
    match provider_from_lookup(get) {
        Ok(mut p) => p.doctor(),
        Err(e) => DoctorReport {
            provider_name: "none".into(),
            backend_label: BackendKind::ExternalCommand.label(),
            ready: false,
            checks: vec![DoctorCheck {
                name: "provider selection".into(),
                ok: false,
                detail: e.to_string(),
            }],
        },
    }
}

pub fn doctor_from_env() -> DoctorReport {
    doctor_from_lookup(|k| std::env::var(k).ok())
}

// ------------------------------------------------------- minimal JSON helpers
// Zero-dependency crate: just enough JSON to emit the job payload and to
// read the flat fields of the provider protocol. Not a general parser.

fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Byte offset just past `"field":` in a flat JSON object, if present.
fn field_value_start(json: &str, field: &str) -> Option<usize> {
    let needle = format!("\"{field}\"");
    let mut from = 0;
    while let Some(pos) = json[from..].find(&needle) {
        let after = from + pos + needle.len();
        let rest = json[after..].trim_start();
        if let Some(rest) = rest.strip_prefix(':') {
            return Some(json.len() - rest.trim_start().len());
        }
        from = after;
    }
    None
}

fn parse_json_string_at(json: &str, start: usize) -> Option<(String, usize)> {
    let bytes = json.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((out, i + 1)),
            b'\\' => {
                let esc = *bytes.get(i + 1)?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'u' => {
                        let hex = json.get(i + 2..i + 6)?;
                        let code = u32::from_str_radix(hex, 16).ok()?;
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        i += 4;
                    }
                    _ => return None,
                }
                i += 2;
            }
            _ => {
                // Copy one UTF-8 char.
                let ch_len = json[i..].chars().next()?.len_utf8();
                out.push_str(&json[i..i + ch_len]);
                i += ch_len;
            }
        }
    }
    None
}

fn json_string_field(json: &str, field: &str) -> Option<String> {
    let start = field_value_start(json, field)?;
    parse_json_string_at(json, start).map(|(s, _)| s)
}

fn json_bool_field(json: &str, field: &str) -> Option<bool> {
    let start = field_value_start(json, field)?;
    let rest = &json[start..];
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn json_u64_field(json: &str, field: &str) -> Option<u64> {
    let start = field_value_start(json, field)?;
    let digits: String = json[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn json_counts_field(json: &str) -> Option<BTreeMap<String, u64>> {
    let start = field_value_start(json, "counts")?;
    let bytes = json.as_bytes();
    if bytes.get(start) != Some(&b'{') {
        return None;
    }
    let mut i = start + 1;
    let mut counts = BTreeMap::new();
    loop {
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        match bytes.get(i) {
            Some(b'}') => return Some(counts),
            Some(b',') => i += 1,
            Some(b'"') => {
                let (key, next) = parse_json_string_at(json, i)?;
                i = next;
                while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                    i += 1;
                }
                if bytes.get(i) != Some(&b':') {
                    return None;
                }
                i += 1;
                while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                    i += 1;
                }
                let num_start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let value: u64 = json[num_start..i].parse().ok()?;
                counts.insert(key, value);
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::IrOp;

    fn bell() -> IrCircuit {
        IrCircuit::new("bell", 2)
            .push(IrOp::H(0))
            .push(IrOp::Cnot(0, 1))
            .measure(0, "r0")
            .measure(1, "r1")
    }

    #[test]
    fn simulator_bell_counts_are_labelled_simulator() {
        let mut p = SimulatorProvider::new();
        let caps = p.capabilities();
        assert_eq!(caps.kind, BackendKind::Simulator);
        assert_eq!(caps.kind.is_hardware(), Some(false));
        assert!(caps.backend_label().contains("NOT quantum hardware"));
        let sub = p.submit(&JobRequest::new(bell(), 200).with_seed(7)).unwrap();
        assert_eq!(sub.status, JobStatus::Completed);
        assert!(sub.backend_label.contains("simulator"));
        assert_eq!(p.poll(&sub.job_id).unwrap(), JobStatus::Completed);
        let r = p.result(&sub.job_id).unwrap();
        assert!(r.is_simulator);
        assert_eq!(r.counts.values().sum::<u64>(), 200);
        assert!(r.counts.keys().all(|k| k == "00" || k == "11"), "{:?}", r.counts);
        let probs = r.probabilities.expect("simulator probabilities");
        assert!((probs[0] - 0.5).abs() < 1e-9 && (probs[3] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn simulator_is_deterministic_with_seed() {
        let run = || {
            let mut p = SimulatorProvider::new();
            let sub = p.submit(&JobRequest::new(bell(), 50).with_seed(3)).unwrap();
            p.result(&sub.job_id).unwrap().counts
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn simulator_doctor_says_not_hardware() {
        let mut p = SimulatorProvider::new();
        let d = p.doctor();
        assert!(d.ready);
        assert!(d.render().contains("NOT quantum hardware"));
    }

    #[test]
    fn validation_rejects_bad_shots_qubits_and_no_measurement() {
        let mut p = SimulatorProvider::with_limits(2, 10);
        let caps = p.capabilities();
        assert!(matches!(
            JobRequest::new(bell(), 0).validate(&caps),
            Err(ProviderError::Validation(_))
        ));
        assert!(matches!(
            p.submit(&JobRequest::new(bell(), 11)),
            Err(ProviderError::Validation(_))
        ));
        let wide = IrCircuit::new("wide", 3).measure(0, "r0");
        assert!(matches!(
            p.submit(&JobRequest::new(wide, 1)),
            Err(ProviderError::Validation(_))
        ));
        let no_measure = IrCircuit::new("nm", 1).push(IrOp::H(0));
        assert!(matches!(
            p.submit(&JobRequest::new(no_measure, 1)),
            Err(ProviderError::Validation(_))
        ));
    }

    #[test]
    fn simulator_unknown_job_errors() {
        let mut p = SimulatorProvider::new();
        let id = JobId("sim-999".into());
        assert!(matches!(p.poll(&id), Err(ProviderError::JobNotFound(_))));
        assert!(matches!(p.result(&id), Err(ProviderError::JobNotFound(_))));
    }

    #[test]
    fn openqasm_payload_is_real_qasm3() {
        let p = SimulatorProvider::new();
        let req = JobRequest::new(bell(), 16);
        let qasm = req.openqasm_payload(&p.capabilities()).unwrap();
        assert!(qasm.starts_with("OPENQASM 3.0;"));
        assert!(qasm.contains("h q[0];") && qasm.contains("cx q[0], q[1];"));
        let json = req.payload_json(&p.capabilities()).unwrap();
        assert!(json.contains("\"format\":\"openqasm3\""));
        assert!(json.contains("\"shots\":16"));
        // QASM newlines are escaped inside the JSON string.
        assert!(json.contains("OPENQASM 3.0;\\n"));
    }

    #[test]
    fn external_unconfigured_errors_everywhere_no_fake_fallback() {
        let mut p = ExternalCommandProvider::unconfigured();
        assert!(!p.is_configured());
        assert_eq!(p.capabilities().kind.is_hardware(), None);
        let d = p.doctor();
        assert!(!d.ready);
        assert!(d.render().contains("ready: NO"));
        assert!(matches!(
            p.submit(&JobRequest::new(bell(), 10)),
            Err(ProviderError::NotConfigured(_))
        ));
        let id = JobId("x".into());
        assert!(matches!(p.poll(&id), Err(ProviderError::NotConfigured(_))));
        assert!(matches!(p.result(&id), Err(ProviderError::NotConfigured(_))));
    }

    #[test]
    fn env_selection_requires_explicit_choice() {
        let none = |_: &str| None;
        assert!(matches!(
            provider_from_lookup(none),
            Err(ProviderError::NotConfigured(_))
        ));
        let d = doctor_from_lookup(none);
        assert!(!d.ready);
        let sim = |k: &str| (k == ENV_PROVIDER).then(|| "simulator".to_string());
        let mut p = provider_from_lookup(sim).unwrap();
        assert_eq!(p.capabilities().kind, BackendKind::Simulator);
        assert!(p.doctor().ready);
        let bad = |k: &str| (k == ENV_PROVIDER).then(|| "ibm".to_string());
        assert!(matches!(
            provider_from_lookup(bad),
            Err(ProviderError::Validation(_))
        ));
        // external selected but no command configured: doctor not ready,
        // submit is NotConfigured (not a simulator in disguise).
        let ext = |k: &str| (k == ENV_PROVIDER).then(|| "external".to_string());
        let mut p = provider_from_lookup(ext).unwrap();
        assert!(!p.doctor().ready);
        assert!(matches!(
            p.submit(&JobRequest::new(bell(), 1)),
            Err(ProviderError::NotConfigured(_))
        ));
    }

    #[test]
    fn external_config_from_env_values() {
        let get = |k: &str| match k {
            ENV_PROVIDER_CMD => Some("/opt/provider/run".into()),
            ENV_PROVIDER_NAME => Some("my-qpu".into()),
            ENV_MAX_QUBITS => Some("5".into()),
            ENV_MAX_SHOTS => Some("100".into()),
            _ => None,
        };
        let p = ExternalCommandProvider::from_lookup(get).unwrap();
        let caps = p.capabilities();
        assert_eq!(caps.name, "my-qpu");
        assert_eq!(caps.max_qubits, 5);
        assert_eq!(caps.max_shots, 100);
        let bad = |k: &str| match k {
            ENV_PROVIDER_CMD => Some("/opt/provider/run".into()),
            ENV_MAX_SHOTS => Some("lots".into()),
            _ => None,
        };
        assert!(matches!(
            ExternalCommandProvider::from_lookup(bad),
            Err(ProviderError::Validation(_))
        ));
    }

    #[test]
    fn job_status_parsing_keeps_unknown_verbatim() {
        assert_eq!(JobStatus::parse("Queued"), JobStatus::Queued);
        assert_eq!(JobStatus::parse("completed"), JobStatus::Completed);
        assert!(JobStatus::Completed.is_terminal());
        assert_eq!(
            JobStatus::parse("calibrating"),
            JobStatus::Unknown("calibrating".into())
        );
    }

    #[cfg(unix)]
    fn write_script(name: &str, body: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "killer-quantum-provider-test-{}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("provider.sh");
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[cfg(unix)]
    fn script_provider(name: &str, body: &str) -> ExternalCommandProvider {
        ExternalCommandProvider::with_config(ExternalConfig {
            name: "test-external".into(),
            program: write_script(name, body),
            args: vec![],
            max_qubits: 5,
            max_shots: 1000,
            timeout: Duration::from_secs(10),
        })
    }

    #[cfg(unix)]
    #[test]
    fn external_command_full_job_lifecycle() {
        // A stand-in provider command written by the test (not shipped
        // code pretending to be hardware): echoes fixed counts and
        // checks the stdin payload really contains OpenQASM.
        let mut p = script_provider(
            "lifecycle",
            "#!/bin/sh\n\
             case \"$1\" in\n\
               doctor) echo '{\"ready\":true,\"detail\":\"test double\"}' ;;\n\
               submit) payload=$(cat); case \"$payload\" in *OPENQASM*) \
                 echo '{\"job_id\":\"job-1\",\"status\":\"queued\"}' ;; \
                 *) echo 'no qasm' >&2; exit 3 ;; esac ;;\n\
               poll) echo '{\"status\":\"completed\"}' ;;\n\
               result) echo '{\"status\":\"completed\",\"shots\":4,\"counts\":{\"00\":2,\"11\":2}}' ;;\n\
             esac\n",
        );
        let d = p.doctor();
        assert!(d.ready, "{}", d.render());
        assert!(d.backend_label.contains("cannot verify"));
        let sub = p.submit(&JobRequest::new(bell(), 4)).unwrap();
        assert_eq!(sub.job_id.0, "job-1");
        assert_eq!(sub.status, JobStatus::Queued);
        assert_eq!(p.poll(&sub.job_id).unwrap(), JobStatus::Completed);
        let r = p.result(&sub.job_id).unwrap();
        assert!(!r.is_simulator);
        assert!(r.probabilities.is_none());
        assert_eq!(r.counts["00"], 2);
        assert_eq!(r.counts.values().sum::<u64>(), 4);
    }

    #[cfg(unix)]
    #[test]
    fn external_command_bad_counts_and_failures_are_errors() {
        // Counts that do not sum to shots: protocol error, never accepted.
        let mut p = script_provider(
            "badcounts",
            "#!/bin/sh\necho '{\"status\":\"completed\",\"shots\":4,\"counts\":{\"00\":1}}'\n",
        );
        assert!(matches!(
            p.result(&JobId("j".into())),
            Err(ProviderError::Protocol(_))
        ));
        // Non-zero exit: command failure with stderr.
        let mut p = script_provider("fails", "#!/bin/sh\necho boom >&2\nexit 2\n");
        assert!(matches!(
            p.poll(&JobId("j".into())),
            Err(ProviderError::CommandFailed { .. })
        ));
        assert!(!p.doctor().ready);
        // Garbage output: protocol error.
        let mut p = script_provider("garbage", "#!/bin/sh\necho hello\n");
        assert!(matches!(
            p.poll(&JobId("j".into())),
            Err(ProviderError::Protocol(_))
        ));
        // Result before completion: NotReady, no invented counts.
        let mut p = script_provider(
            "running",
            "#!/bin/sh\necho '{\"status\":\"running\"}'\n",
        );
        assert!(matches!(
            p.result(&JobId("j".into())),
            Err(ProviderError::NotReady(JobStatus::Running))
        ));
        // Missing program: command error.
        let mut p = ExternalCommandProvider::with_config(ExternalConfig {
            name: "missing".into(),
            program: "/nonexistent/killer-provider-xyz".into(),
            args: vec![],
            max_qubits: 5,
            max_shots: 10,
            timeout: Duration::from_secs(5),
        });
        assert!(matches!(
            p.poll(&JobId("j".into())),
            Err(ProviderError::Command(_))
        ));
        assert!(!p.doctor().ready);
    }

    #[cfg(unix)]
    #[test]
    fn external_validation_happens_before_invoking_command() {
        // Script would succeed; oversized job must still be rejected
        // locally (qubit limit 5, shots limit 1000 in script_provider).
        let mut p = script_provider(
            "validate",
            "#!/bin/sh\necho '{\"job_id\":\"j\",\"status\":\"queued\"}'\n",
        );
        assert!(matches!(
            p.submit(&JobRequest::new(bell(), 1001)),
            Err(ProviderError::Validation(_))
        ));
        let wide = IrCircuit::new("wide", 6).measure(0, "r0");
        assert!(matches!(
            p.submit(&JobRequest::new(wide, 1)),
            Err(ProviderError::Validation(_))
        ));
    }
}
