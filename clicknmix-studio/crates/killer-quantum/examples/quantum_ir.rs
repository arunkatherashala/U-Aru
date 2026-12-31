//! Killer Quantum IR demo: syntax -> IR -> optimizer -> OpenQASM 3,
//! plus Grover. Usage:
//!   cargo run -p killer-quantum --example quantum_ir

use killer_quantum::{grover_search, parse};

fn main() {
    // Deliberately wasteful circuit: H-H and CNOT-CNOT cancel,
    // RY(0.3)+RY(0.4) merges. Optimizer should shrink 8 gates to 3.
    let src = "quantum circuit Demo {
        qubit q0 qubit q1
        H(q0) H(q0) RY(q0, 0.3) RY(q0, 0.4)
        CNOT(q0, q1) CNOT(q0, q1) H(q0) CNOT(q0, q1)
        measure q0 -> r0 measure q1 -> r1
    }";
    let ir = parse(src).unwrap().to_ir();
    let (opt, stats) = ir.optimize_with_stats();
    println!(
        "optimizer: {} -> {} gates ({} cancelled pairs, {} merged pairs), depth {} -> {}",
        stats.gates_before,
        stats.gates_after,
        stats.cancelled_pairs,
        stats.merged_pairs,
        ir.depth(),
        opt.depth()
    );
    let r = opt.run(42).unwrap();
    for (idx, p) in r.probabilities.iter().enumerate() {
        if *p > 1e-9 {
            println!("  P{} = {:.3}", r.label(idx), p);
        }
    }
    println!("\nOpenQASM 3 export of optimized circuit:\n{}", opt.to_openqasm3());

    println!("Grover search (simulator):");
    for (qubits, marked) in [(2, 3), (3, 5), (4, 9), (6, 42)] {
        let p = grover_search(qubits, marked).probabilities()[marked];
        println!(
            "  {} items, marked {}: P(found) = {:.3}",
            1usize << qubits,
            marked,
            p
        );
    }
}
