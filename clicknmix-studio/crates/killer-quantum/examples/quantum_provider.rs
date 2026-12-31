//! Provider interface demo: doctor + a Bell job on the simulator
//! backend (labelled simulator — not hardware), and the honest error
//! when no external provider is configured.
//! Run: cargo run -p killer-quantum --example quantum_provider
//! Real provider: KILLER_QUANTUM_PROVIDER=external \
//!   KILLER_QUANTUM_PROVIDER_CMD=/path/to/your/provider-command
use killer_quantum::{
    doctor_from_env, provider_from_env, ExternalCommandProvider, IrCircuit, IrOp, JobRequest,
    QuantumProvider, SimulatorProvider,
};

fn bell() -> IrCircuit {
    IrCircuit::new("bell", 2)
        .push(IrOp::H(0))
        .push(IrOp::Cnot(0, 1))
        .measure(0, "r0")
        .measure(1, "r1")
}

fn main() {
    // What does the environment select? (Error is expected if unset.)
    println!("{}", doctor_from_env().render());
    match provider_from_env() {
        Ok(p) => println!("env-selected provider: {:?}", p.capabilities()),
        Err(e) => println!("env-selected provider: none ({e})"),
    }

    // Simulator backend, explicitly chosen and labelled.
    let mut sim = SimulatorProvider::new();
    print!("{}", sim.doctor().render());
    let sub = sim
        .submit(&JobRequest::new(bell(), 1024).with_seed(42))
        .expect("simulator submit");
    println!("submitted {} [{}] status {:?}", sub.job_id, sub.backend_label, sub.status);
    let result = sim.result(&sub.job_id).expect("simulator result");
    println!(
        "is_simulator={} shots={} counts={:?}",
        result.is_simulator, result.shots, result.counts
    );

    // External provider with nothing configured: clear error, no fake job.
    let mut external = ExternalCommandProvider::from_env().expect("env config parse");
    print!("{}", external.doctor().render());
    match external.submit(&JobRequest::new(bell(), 1024)) {
        Ok(sub) => println!("external job {} status {:?}", sub.job_id, sub.status),
        Err(e) => println!("external submit not done: {e}"),
    }
}
