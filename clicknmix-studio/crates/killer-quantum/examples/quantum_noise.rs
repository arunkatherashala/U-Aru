//! Noise + mitigation demo: Bell correlation and Grover success
//! probability, ideal vs noisy vs mitigated (ZNE / readout
//! correction). Run:
//!   cargo run -p killer-quantum --example quantum_noise

use killer_quantum::noise::{
    readout_correction, zne_estimate, NoiseModel, ZneMethod,
};
use killer_quantum::{bell_pair, grover_search};

fn main() {
    // Bell pair under depolarizing noise; ZNE back to zero noise.
    let base = NoiseModel { depolarizing: 0.05, ..NoiseModel::none() };
    let corr = |scale: f64| {
        let p = base.scaled(scale).noisy_probabilities(&bell_pair());
        p[0b00] + p[0b11]
    };
    println!("Bell correlation P(00)+P(11): ideal 1.0000");
    for s in [1.0, 2.0, 3.0] {
        println!("  noise x{s:.0}: {:.4}", corr(s));
    }
    for method in [ZneMethod::Linear, ZneMethod::Richardson] {
        let est = zne_estimate(&[1.0, 2.0, 3.0], corr, method).unwrap();
        println!("  ZNE {method:?}: {est:.4}");
    }

    // Grover (8 items, marked 5): gate noise + readout error,
    // then readout correction on the observed distribution.
    let ideal = grover_search(3, 5).probabilities();
    let model = NoiseModel {
        depolarizing: 0.03,
        amplitude_damping: 0.02,
        phase_damping: 0.02,
        readout_p01: 0.04,
        readout_p10: 0.06,
    };
    let observed = model.noisy_probabilities(&grover_search(3, 5));
    let corrected =
        readout_correction(&observed, 3, &[(model.readout_p01, model.readout_p10); 3]).unwrap();
    println!("\nGrover P(marked=5): ideal {:.4}", ideal[5]);
    println!("  noisy + readout error: {:.4}", observed[5]);
    println!("  readout-corrected:     {:.4} (gate noise remains)", corrected[5]);
}
