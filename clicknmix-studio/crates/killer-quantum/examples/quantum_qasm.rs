//! OpenQASM import demo: parse a QASM 3 Bell circuit (as Qiskit
//! would emit), run it on Killer's simulator, re-export it.
//! Run: cargo run -p killer-quantum --example quantum_qasm
use killer_quantum::IrCircuit;

fn main() {
    let qasm = "OPENQASM 3.0;\ninclude \"stdgates.inc\";\n\
                qubit[2] q;\nbit[2] c;\n\
                h q[0];\ncx q[0], q[1];\n\
                c[0] = measure q[0];\nc[1] = measure q[1];\n";
    let ir = IrCircuit::from_openqasm(qasm).expect("import bell qasm");
    let r = ir.run(42).expect("run imported circuit");
    println!("imported {} qubits, {} gates", ir.num_qubits(), ir.gate_count());
    println!("P|00>={:.3} P|11>={:.3}", r.probabilities[0], r.probabilities[3]);
    println!("measured (seed 42): {:?}", r.measurements);
    println!("--- re-export ---\n{}", ir.to_openqasm3());
}
