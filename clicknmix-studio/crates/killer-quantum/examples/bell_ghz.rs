//! Killer Quantum examples: Bell pair + GHZ, measured with seeded RNG.
use killer_quantum::{bell_pair, ghz, Rng};

fn main() {
    let bell = bell_pair();
    println!("Bell pair probabilities: {:?}", bell.probabilities());

    let mut rng = Rng::new(42);
    let mut same = 0;
    for _ in 0..1000 {
        let mut r = bell_pair();
        if r.measure(0, &mut rng) == r.measure(1, &mut rng) {
            same += 1;
        }
    }
    println!("Bell correlated outcomes: {same}/1000");

    let g = ghz(5);
    let p = g.probabilities();
    println!("GHZ(5) P(00000)={:.3} P(11111)={:.3}", p[0], p[31]);
}
