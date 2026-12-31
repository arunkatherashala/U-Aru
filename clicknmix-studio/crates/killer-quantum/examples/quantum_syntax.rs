//! Run a Killer quantum circuit file on the simulator.
//! Usage: cargo run -p killer-quantum --example quantum_syntax [-- file.killer] [--seed N] [--shots N]
//! Default: examples/quantum_bell.killer, seed 42, 1000 shots.

use killer_quantum::syntax::parse_program;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path: Option<String> = None;
    let (mut seed, mut shots) = (42u64, 1000usize);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                seed = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(seed);
                i += 2;
            }
            "--shots" => {
                shots = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(shots);
                i += 2;
            }
            other => {
                path = Some(other.to_string());
                i += 1;
            }
        }
    }
    let src = match &path {
        Some(p) => std::fs::read_to_string(p).unwrap_or_else(|e| {
            eprintln!("cannot read {p}: {e}");
            std::process::exit(1);
        }),
        None => include_str!("../../../examples/quantum_bell.killer").to_string(),
    };
    let circuits = parse_program(&src).unwrap_or_else(|e| {
        eprintln!("parse error: {e}");
        std::process::exit(1);
    });
    for circuit in &circuits {
        let r = circuit.run(seed);
        println!("quantum circuit {} ({} qubits)", r.name, r.qubits.len());
        for (idx, p) in r.probabilities.iter().enumerate() {
            if *p > 1e-9 {
                println!("  P{} = {:.3}", r.label(idx), p);
            }
        }
        let measured: Vec<String> =
            r.measurements.iter().map(|(n, v)| format!("{n}={v}")).collect();
        println!("  measured (seed {seed}): {}", measured.join(", "));
        if shots > 0 && !r.measurements.is_empty() {
            let counts: Vec<String> = circuit
                .run_shots(seed, shots)
                .iter()
                .map(|(k, n)| format!("{k}: {n}"))
                .collect();
            println!("  {shots} shots: {}", counts.join(", "));
        }
    }
}
