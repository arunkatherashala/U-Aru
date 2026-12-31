//! Killer Quantum simulator benchmark — honest numbers, this machine.
//! Usage: cargo run --release -p killer-quantum --example quantum_bench
//!
//! Workload per size: layers of (H, RY, RZ on every qubit + CNOT chain),
//! repeated so total amplitude-updates are comparable across sizes.
//! Gate application only (allocation excluded, one warmup layer
//! untimed). The 20-qubit comparison runs the *identical* workload
//! with 1 thread and with N threads (available parallelism), 5 reps
//! each interleaved (alternating order) so shared-VM contention hits
//! both configs; the table reports the median rep, and final
//! amplitudes are checked bit-identical between thread counts.
//! These are local measurements on a shared VM, not claims vs
//! Qiskit/Cirq/CUDA Quantum.

use killer_quantum::{default_threads, Complex, Register};
use std::hint::black_box;
use std::time::Instant;

fn run_layer(reg: &mut Register, n: usize, angle: f64) -> usize {
    let mut gates = 0;
    for q in 0..n {
        reg.h(q);
        reg.ry(q, angle);
        reg.rz(q, angle * 0.5);
        gates += 3;
    }
    for q in 0..n - 1 {
        reg.cnot(q, q + 1);
        gates += 1;
    }
    gates
}

/// One timed run of the standard workload. Returns (gates, seconds,
/// final amplitudes).
fn run_workload(n: usize, threads: usize) -> (usize, f64, Vec<Complex>) {
    let amps = 1usize << n;
    // ~2^28 amplitude-updates total per size (each gate touches all amps).
    let target_gates = ((1usize << 28) / amps).max(64);
    let gates_per_layer = 3 * n + (n - 1);
    let layers = (target_gates / gates_per_layer).max(1);

    let mut reg = Register::with_threads(n, threads);
    run_layer(&mut reg, n, 0.01); // warmup, untimed
    let start = Instant::now();
    let mut gates = 0usize;
    for layer in 0..layers {
        gates += run_layer(&mut reg, n, 0.01 + layer as f64 * 0.001);
    }
    let secs = start.elapsed().as_secs_f64();
    let checksum: f64 = reg.probabilities().iter().sum();
    black_box(checksum);
    assert!((checksum - 1.0).abs() < 1e-6, "norm drift: {checksum}");
    (gates, secs, reg.amplitudes().to_vec())
}

fn main() {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let n_threads = default_threads();
    println!("Killer Quantum state-vector benchmark (release build)");
    println!("machine: {cores} cores available to this process; parallel config uses {n_threads} threads");
    println!("workload: layers of H+RY+RZ per qubit + CNOT chain\n");
    println!(
        "{:>7} {:>8} {:>10} {:>9} {:>10} {:>10} {:>12}",
        "qubits", "threads", "amps", "state", "gates", "time", "gates/sec"
    );
    for n in [10usize, 15] {
        let (gates, secs, _) = run_workload(n, 1);
        println!(
            "{:>7} {:>8} {:>10} {:>7.2}MB {:>10} {:>9.3}s {:>12.0}",
            n,
            1,
            1usize << n,
            (1usize << n) as f64 * 16.0 / 1e6,
            gates,
            secs,
            gates as f64 / secs
        );
    }
    // Headline comparison: 20 qubits, identical workload, 1 vs N
    // threads. Reps are interleaved with alternating order and the
    // median is reported: on this shared VM single runs vary several
    // fold depending on what neighbours are doing.
    let n = 20usize;
    let reps = 5;
    let mut times: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    let mut gates_seen = [0usize; 2];
    let mut final_amps: [Option<Vec<Complex>>; 2] = [None, None];
    for rep in 0..reps {
        let order: [usize; 2] = if rep % 2 == 0 { [0, 1] } else { [1, 0] };
        for cfg in order {
            let threads = if cfg == 0 { 1 } else { n_threads };
            let (gates, secs, amps) = run_workload(n, threads);
            gates_seen[cfg] = gates;
            times[cfg].push(secs);
            final_amps[cfg] = Some(amps);
        }
    }
    let mut medians = [0.0f64; 2];
    for cfg in 0..2 {
        let threads = if cfg == 0 { 1 } else { n_threads };
        let mut sorted = times[cfg].clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = sorted[sorted.len() / 2];
        medians[cfg] = median;
        println!(
            "{:>7} {:>8} {:>10} {:>7.2}MB {:>10} {:>9.3}s {:>12.0}  (median of {reps}; reps {}s)",
            n,
            threads,
            1usize << n,
            (1usize << n) as f64 * 16.0 / 1e6,
            gates_seen[cfg],
            median,
            gates_seen[cfg] as f64 / median,
            times[cfg]
                .iter()
                .map(|t| format!("{t:.2}"))
                .collect::<Vec<_>>()
                .join("/")
        );
    }
    assert_eq!(gates_seen[0], gates_seen[1], "workloads must have identical gate counts");
    assert_eq!(
        final_amps[0], final_amps[1],
        "parallel amplitudes must be bit-identical to serial"
    );
    println!(
        "\n20 qubits: {n_threads} threads vs 1 thread = {:.2}x speedup (median of {reps} interleaved reps),",
        medians[0] / medians[1]
    );
    println!("final amplitudes bit-identical between thread counts.");
    println!("\nNote: exact state-vector memory doubles per qubit (16 B/amp);");
    println!("25 qubits = 512 MB, 30 qubits = 16 GB. CPU threads only, no GPU.");
    println!("Gates are memory-bandwidth bound, so speedup < thread count is normal,");
    println!("and a shared VM makes absolute numbers vary run to run.");
}
