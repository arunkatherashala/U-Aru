//! QFT + Shor demo: factor 15 by quantum period finding.
//! Usage: cargo run --release -p killer-quantum --example quantum_qft_shor
//!
//! Honest scope: H layer, inverse QFT and measurement are real gates;
//! controlled modular exponentiation is a simulator basis permutation,
//! not a decomposed reversible-arithmetic circuit (see
//! `killer_quantum::shor_factor` docs). Toy numbers only.

use killer_quantum::{qft, shor_factor, shor_factor_15, Register};

fn main() {
    // QFT of |1> on 2 qubits: amplitudes (1, i, -1, -i)/2.
    let mut reg = Register::new(2);
    reg.x(0);
    qft(&mut reg, &[0, 1]);
    println!("QFT|01> amplitudes (expect 0.5, 0.5i, -0.5, -0.5i):");
    for (i, a) in reg.amplitudes().iter().enumerate() {
        println!("  |{i:02b}>  {:+.3} {:+.3}i", a.re, a.im);
    }

    println!("\nShor factor 15 (a=7, 8 counting + 4 work qubits):");
    for seed in [1u64, 7, 42] {
        let r = shor_factor_15(seed);
        println!(
            "  seed {seed:>3}: measured y={} (of 256), period r={}, attempts={}, 15 = {} x {}",
            r.measured, r.period, r.attempts, r.factors.0, r.factors.1
        );
    }
    // a=14 is -1 mod 15: period finding works, factoring cannot.
    println!(
        "  a=14 (=-1 mod 15): {:?} (honest failure, retry with another a)",
        shor_factor(15, 14, 8, 42)
    );
}
